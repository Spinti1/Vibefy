use crate::{
    app::App,
    backend::Command,
    model::Page,
    personal_library::{self as library, Action as Edit, Output, Pending, Task},
};

impl App {
    pub(crate) fn liked_playlist_source(&self) -> String {
        let scope = self.personal.scope.as_deref().unwrap_or("guest");
        library::liked_source(scope)
    }

    pub(crate) fn set_personal_like(&mut self, uri: &str, saved: bool) -> bool {
        let Some(track) = self.find_track_metadata(uri).filter(library::valid_track) else {
            return false;
        };
        let source = self.liked_playlist_source();
        if !saved {
            self.personal.recommendations.signal(&track, "like", false);
            self.apply_personal(Edit::Remove {
                source,
                uri: uri.into(),
                local_only: false,
            });
            return true;
        }
        let mut collection =
            self.source_collection(&source)
                .cloned()
                .unwrap_or_else(|| crate::addons::Collection {
                    source: source.clone(),
                    title: "Vibefy liked songs".into(),
                    tracks: Vec::new(),
                    image: None,
                    owner: None,
                });
        library::append(&mut collection, vec![track.clone()]);
        if self.save_source_collection(collection) {
            if let Some(scope) = self.personal.scope.clone() {
                self.settings.playlist_backups.insert(source, scope);
                self.personal.checked_revision = None;
                self.settings_dirty = true;
            }
            self.personal.recommendations.signal(&track, "like", true);
            self.toast("Saved to Liked Songs");
        }
        true
    }

    pub(crate) fn stats_profile_ready(&self) -> bool {
        self.music_accounts[0].connected
            && self.personal.observed == Some(self.music_accounts_serial[0])
            && self.personal.stats.as_ref().is_some_and(|(scope, stats)| {
                self.personal.scope.as_ref() == Some(scope) && stats.is_ok()
            })
    }

    pub(crate) fn stats_request_pending(&self) -> bool {
        self.personal
            .tasks
            .values()
            .any(|pending| pending.fingerprint.starts_with("stats-"))
    }

    pub(crate) fn tick_listening_sync(&mut self, focused: bool) {
        let now = std::time::Instant::now();
        if !self.stats_profile_ready()
            || self.stats_request_pending()
            || self.personal.stats_sync_due.is_none_or(|due| due > now)
        {
            return;
        }
        let Some((scope, Ok(snapshot))) = &self.personal.stats else {
            return;
        };
        let changed = self.personal.stats_uploaded_ms != Some(snapshot.milliseconds);
        let viewing = focused && (self.personal.stats_open || matches!(self.page(), Page::Home));
        if !changed
            && !viewing
            && self.personal.stats_cloud.is_some()
            && self
                .personal
                .stats_refreshed
                .is_some_and(|last| now.duration_since(last).as_secs() < 300)
        {
            self.personal.stats_sync_due = Some(now + std::time::Duration::from_secs(60));
            return;
        }
        let task = Task::StatsCloud {
            scope: scope.clone(),
            snapshot: changed.then(|| snapshot.clone()),
            linked: self.personal.stats_cloud.is_some(),
            google_ready: self.personal.stats_google_ready,
        };
        self.personal.stats_sync_due = None;
        self.personal_request(
            task,
            None,
            true,
            "stats-sync".into(),
            "Syncing listening stats…",
        );
    }

    fn receive_stats(&mut self, result: Result<Output, String>) {
        if !self.stats_profile_ready() {
            return;
        }
        let now = std::time::Instant::now();
        let seconds = std::time::Duration::from_secs;
        match result {
            Ok(Output::StatsCloud {
                totals: Some(totals),
                uploaded_ms,
            }) => {
                self.personal.stats_refreshed = Some(now);
                self.personal.stats_cloud = Some(totals);
                if uploaded_ms.is_some() {
                    self.personal.stats_uploaded_ms = uploaded_ms;
                }
                self.personal.stats_sync_due = Some(now + seconds(60));
                self.personal.stats_status = None;
            }
            Ok(Output::StatsCloud { totals: None, .. }) => {
                // A missing binding must go through device pairing on the next attempt.
                self.personal.stats_cloud = None;
                self.personal.stats_status = Some(
                    if self.personal.stats_google_ready {
                        "Reconnecting to listening stats…"
                    } else {
                        "Connect Google to sync listening stats."
                    }
                    .into(),
                );
                self.personal.stats_uploaded_ms = None;
                self.personal.stats_sync_due =
                    self.personal.stats_google_ready.then(|| now + seconds(60));
            }
            Err(_) => {
                self.personal.stats_status = Some("Stats sync is temporarily unavailable.".into());
                self.personal.stats_sync_due = Some(now + seconds(60));
            }
            _ => {}
        }
    }

    pub fn source_collection(&self, source: &str) -> Option<&crate::addons::Collection> {
        self.addons.collections.iter().find(|c| c.source == source)
    }
    pub fn library_access(&self) -> bool {
        self.settings.welcome_completed
            || (self.is_connected() && self.user.is_some())
            || self.music_accounts[0].connected
    }
    fn personal_request(
        &mut self,
        task: Task,
        source: Option<String>,
        backup: bool,
        fingerprint: String,
        message: &str,
    ) {
        self.personal.next = self.personal.next.wrapping_add(1);
        let request = self.personal.next;
        self.personal.tasks.insert(
            request,
            Pending {
                source,
                backup,
                fingerprint,
                epoch: self.music_accounts_serial[0],
                message: message.into(),
            },
        );
        self.backend.send(Command::Personal { request, task });
    }
    fn sync_library_covers(&mut self) {
        let Some(scope) = self.personal.scope.clone() else {
            return;
        };
        if !self.personal.stats_google_ready || self.addons.collections.is_empty() {
            return;
        }
        let now = std::time::Instant::now();
        if self.personal.cover_due.is_none_or(|due| now >= due)
            && !self
                .personal
                .tasks
                .values()
                .any(|task| task.fingerprint == "covers")
        {
            self.personal.cover_due = Some(now + std::time::Duration::from_secs(90));
            self.personal_request(
                Task::Covers(scope.clone(), None),
                None,
                true,
                "covers".into(),
                "",
            );
        }
        let Some(index) = &self.personal.cover_index else {
            return;
        };
        if self.personal.cover_revision == Some(self.addons.collections_revision) {
            return;
        }
        let mut binding = None;
        let mut changed = false;
        for list in &mut self.addons.collections {
            let remote = self
                .personal
                .backups
                .get(&list.source)
                .map(|r| r.remote.as_str());
            let key = crate::library_covers::key(&list.source, &scope, remote);
            let local = crate::library_covers::key(&list.source, &scope, None);
            if let Some(id) = remote.filter(|id| !id.is_empty())
                && index.contains_key(&local)
                && !index.contains_key(&format!("youtube:{id}"))
            {
                binding = Some((local.clone(), format!("youtube:{id}")));
            }
            let url = self
                .personal
                .share_keys
                .get(&list.source)
                .and_then(|k| index.get(k))
                .or_else(|| index.get(&local))
                .or_else(|| index.get(&key))
                .or_else(|| remote.and_then(|id| index.get(&format!("youtube:{id}"))));
            if url != list.image.as_ref()
                && (url.is_some()
                    || list
                        .image
                        .as_deref()
                        .is_some_and(crate::library_covers::valid))
            {
                list.image = url.cloned();
                if let Some(library::Dialog::Rename { source, cover, .. }) =
                    &mut self.personal.dialog
                    && *source == list.source
                {
                    *cover = list.image.clone().unwrap_or_default();
                }
                changed = true;
            }
        }
        if let Some((local, remote)) = binding
            && !self
                .personal
                .tasks
                .values()
                .any(|task| task.fingerprint == "covers")
        {
            self.personal_request(
                Task::BindCover(scope, local, remote),
                None,
                true,
                "covers".into(),
                "",
            );
        }
        if changed {
            self.personal_changed();
        }
        self.personal.cover_revision = Some(self.addons.collections_revision);
    }
    pub(super) fn tick_personal_library(&mut self) {
        if self.personal.observed == Some(self.music_accounts_serial[0])
            && self.music_accounts[0].connected
        {
            self.sync_library_covers();
        }

        let revision = self.addons.collections_revision;
        if self.settings.phone_playlist_sharing && self.personal.phone_revision != Some(revision) {
            self.personal.phone_revision = Some(revision);
            self.personal.phone_due =
                Some(std::time::Instant::now() + std::time::Duration::from_secs(3));
        }
        if self
            .personal
            .phone_due
            .is_some_and(|t| t <= std::time::Instant::now())
            && !self
                .personal
                .tasks
                .values()
                .any(|p| p.fingerprint.starts_with("phone-"))
        {
            self.personal.phone_due = None;
            self.personal_request(
                Task::PhoneSync(self.addons.collections.clone()),
                None,
                false,
                "phone-sync".into(),
                "Updating shared playlists…",
            );
        }

        if self.personal.checked_revision != Some(self.addons.collections_revision) {
            self.personal.current = self
                .addons
                .collections
                .iter()
                .filter(|c| {
                    self.settings.playlist_backups.contains_key(&c.source)
                        || self.personal.backups.contains_key(&c.source)
                })
                .map(|c| (c.source.clone(), library::fingerprint(c)))
                .collect();
            self.personal.checked_revision = Some(self.addons.collections_revision);
        }
        if self.library_access() && !self.personal.started {
            self.personal.started = true;
            self.settings.welcome_completed = true;
            self.settings_dirty = true;
            self.backend.send(Command::GuestPlayback(true));
            // Retired snapshots must not silently repopulate a user's Home.
            self.settings.playlist_snapshot_recovery_v1 = true;
            if !self.settings.legacy_recovery_hidden_v1 {
                for collection in &self.addons.collections {
                    if library::legacy_recovered(collection) {
                        self.actions.push(crate::model::Action::SetPlaylistHidden {
                            source: collection.source.clone(),
                            hidden: true,
                        });
                    }
                }
                self.settings.legacy_recovery_hidden_v1 = true;
            }
        }
        let observed = self.music_accounts[0]
            .connected
            .then_some(self.music_accounts_serial[0]);
        if self.personal.observed != observed {
            self.save_account_stats();
            self.personal.stats_sample = None;
            self.personal.stats_cloud = None;
            self.personal.stats_google_ready = false;
            self.personal.cover_due = None;
            self.personal.cover_index = None;
            self.personal.cover_revision = None;
            self.personal.stats_sync_due = None;
            self.personal.stats_uploaded_ms = None;
            self.personal.stats_refreshed = None;
            self.personal.stats_status = None;
            if observed.is_none() {
                self.personal.stats = None;
            }
            self.personal.observed = observed;
            self.personal.scope = None;
            self.personal.backups.clear();
            self.personal.checked_revision = None;
            self.personal.tasks.retain(|_, p| !p.backup);
            if observed.is_some() && !self.music_accounts[0].busy {
                self.personal_request(
                    Task::Account,
                    None,
                    true,
                    String::new(),
                    "Checking YouTube backups…",
                );
            } else if observed.is_some() {
                self.personal.observed = None;
            }
        }
        if self.personal.spotify_importing
            || self.music_accounts[0].busy
            || self
                .personal
                .tasks
                .values()
                .any(|p| p.backup || p.fingerprint == "song-remove")
        {
            return;
        }
        let Some(scope) = self.personal.scope.clone() else {
            return;
        };
        let next = self
            .addons
            .collections
            .iter()
            .find(|c| {
                self.settings.playlist_backups.get(&c.source) == Some(&scope)
                    && self.personal.backups.get(&c.source).is_none_or(|r| {
                        (r.message.is_none()
                            || (r.retry_at > 0 && crate::playlist_tools::now() >= r.retry_at))
                            && self.personal.current.get(&c.source) != Some(&r.fingerprint)
                    })
            })
            .map(|c| c.source.clone());
        if let Some(source) = next {
            self.apply_personal(Edit::Backup(source));
        }
    }
    pub(super) fn apply_personal(&mut self, action: Edit) {
        let recreate_missing = matches!(&action, Edit::SaveBackup(_));
        match action {
            Edit::Cover(source, remove) => {
                let Some(scope) = self
                    .personal
                    .scope
                    .clone()
                    .filter(|_| self.personal.stats_google_ready)
                else {
                    self.toast("Connect Google to sync playlist covers.");
                    return;
                };
                if self
                    .personal
                    .tasks
                    .values()
                    .any(|task| task.fingerprint == "covers")
                {
                    self.toast("Syncing covers. Try again in a moment.");
                    return;
                }
                let remote = self
                    .personal
                    .backups
                    .get(&source)
                    .map(|r| r.remote.as_str());
                let local = crate::library_covers::key(&source, &scope, None);
                let alias = remote
                    .map(|id| format!("youtube:{id}"))
                    .unwrap_or_else(|| local.clone());
                let key =
                    if let Some(shared) = self.personal.share_keys.get(&source).filter(|k| {
                        self.personal
                            .cover_index
                            .as_ref()
                            .is_some_and(|idx| idx.contains_key(*k))
                    }) {
                        shared.clone()
                    } else if self.personal.cover_index.as_ref().is_some_and(|index| {
                        !index.contains_key(&local) && index.contains_key(&alias)
                    }) {
                        alias
                    } else {
                        local
                    };
                self.personal_request(
                    Task::Covers(scope, Some((key, remove))),
                    Some(source),
                    true,
                    "covers".into(),
                    "Updating playlist cover…",
                );
            }
            Edit::StopBackup(source) => {
                if self
                    .personal
                    .scope
                    .as_ref()
                    .is_some_and(|scope| self.settings.playlist_backups.get(&source) == Some(scope))
                {
                    self.settings.playlist_backups.remove(&source);
                    self.settings_dirty = true;
                }
            }
            Edit::ShowStats => {
                self.personal.stats_open = true;
                if !self.stats_request_pending() {
                    self.personal.stats_sync_due = Some(std::time::Instant::now());
                }
            }
            Edit::CloseStats => self.personal.stats_open = false,
            Edit::OfflineEstimate(source) => {
                if self
                    .personal
                    .tasks
                    .values()
                    .any(|p| p.fingerprint.starts_with("offline-"))
                {
                    return;
                }
                if let Some(collection) = self.source_collection(&source).cloned() {
                    self.personal.offline_plan = None;
                    self.personal.message = None;
                    self.personal_request(
                        Task::OfflineEstimate(collection),
                        Some(source),
                        false,
                        "offline-estimate".into(),
                        "Checking offline availability…",
                    );
                }
            }
            Edit::OfflineSave(source) => {
                if self
                    .personal
                    .tasks
                    .values()
                    .any(|p| p.fingerprint.starts_with("offline-"))
                    || self
                        .personal
                        .offline_plan
                        .as_ref()
                        .is_none_or(|plan| plan.source != source)
                {
                    return;
                }
                if let Some(plan) = self.personal.offline_plan.take() {
                    let root = crate::offline_audio::directory(&self.dirs.state);
                    self.personal_request(
                        Task::OfflineSave { root, plan },
                        Some(source),
                        false,
                        "offline-save".into(),
                        "Saving offline…",
                    );
                }
            }
            Edit::OfflineRemove(source) => {
                if self
                    .personal
                    .tasks
                    .values()
                    .any(|p| p.fingerprint.starts_with("offline-"))
                {
                    return;
                }
                let root = crate::offline_audio::directory(&self.dirs.state);
                self.personal_request(
                    Task::OfflineRemove {
                        root,
                        source: source.clone(),
                    },
                    Some(source),
                    false,
                    "offline-remove".into(),
                    "Removing offline download…",
                );
            }
            Edit::OfflineCancel => self.personal.offline_plan = None,
            Edit::PhoneClose => {
                self.personal.phone_dialog = false;
            }
            Edit::PhoneShare { source, revoke } => {
                if self
                    .personal
                    .tasks
                    .values()
                    .any(|p| p.fingerprint.starts_with("phone-"))
                {
                    return;
                }
                self.settings.phone_playlist_sharing = true;
                self.settings_dirty = true;
                self.personal.phone_dialog = true;
                self.personal.phone_panel = None;
                self.personal.phone_status = if revoke {
                    "Disabling sharing…"
                } else {
                    "Preparing your playlist link…"
                }
                .into();
                if let Some(collection) = self.source_collection(&source).cloned() {
                    self.personal_request(
                        Task::PhoneShare { collection, revoke },
                        Some(source),
                        false,
                        "phone-open".into(),
                        "Preparing phone share…",
                    );
                } else {
                    self.personal.phone_status =
                        "Open this playlist once to load its songs, then choose Share to phone."
                            .into();
                }
            }

            Edit::SpotifyOpen => {
                self.personal.message = None;
                self.personal.dialog = Some(library::Dialog::Spotify {
                    backup: false,
                    selected: Default::default(),
                    follow: false,
                });
                if self
                    .personal
                    .spotify
                    .as_ref()
                    .is_none_or(|c| c.entries.is_empty())
                {
                    self.apply_personal(Edit::SpotifyLoad { connect: false });
                }
            }
            Edit::SpotifyLoad { connect } => {
                if self.personal.spotify_busy || self.personal.spotify_importing {
                    return;
                }
                self.personal.spotify_busy = true;
                self.personal.message = None;
                self.personal_request(
                    Task::SpotifyLoad { connect },
                    Some("spotify-account".into()),
                    false,
                    "spotify-account".into(),
                    if connect {
                        "Finish signing in in the Spotify window…"
                    } else {
                        "Checking your Spotify connection…"
                    },
                );
            }
            Edit::SpotifyDisconnect => {
                if self.personal.spotify_busy || self.personal.spotify_importing {
                    return;
                }
                self.backend.send(Command::CancelSpotifyImports);
                self.personal
                    .tasks
                    .retain(|_, p| !p.fingerprint.starts_with("spotify-"));
                self.personal.spotify_probe_tried = true;
                self.personal.spotify_resume_account = None;
                self.personal.spotify_busy = true;
                self.personal_request(
                    Task::SpotifyDisconnect,
                    Some("spotify-account".into()),
                    false,
                    "spotify-account".into(),
                    "Disconnecting Spotify…",
                );
            }
            Edit::SpotifyImport {
                selected,
                backup,
                follow,
            } => {
                if self.personal.spotify_busy || self.personal.spotify_importing {
                    return;
                }
                let Some(catalog) = &self.personal.spotify else {
                    return;
                };
                self.personal.spotify_queue = catalog
                    .entries
                    .iter()
                    .filter(|entry| selected.contains(&entry.id))
                    .cloned()
                    .collect();
                if self.personal.spotify_queue.is_empty() {
                    return;
                }
                let new_count = self
                    .personal
                    .spotify_queue
                    .iter()
                    .filter(|entry| {
                        self.source_collection(&entry.source(&catalog.account))
                            .is_none()
                    })
                    .count();
                if self.addons.collections.len() + new_count > library::MAX_LISTS {
                    self.personal.message = Some(format!(
                        "Choose fewer playlists. Vibefy can store {} local playlists; your existing copies are kept.",
                        library::MAX_LISTS
                    ));
                    self.personal.spotify_queue.clear();
                    return;
                }
                self.personal.spotify_importing = true;
                self.personal.spotify_backup = backup;
                self.personal.spotify_follow = follow;
                self.personal.spotify_backup_epoch = self.music_accounts_serial[0];
                self.personal.spotify_completed = 0;
                self.personal.spotify_total = self.personal.spotify_queue.len();
                self.personal.dialog = None;
                self.open(Page::Home);
                self.next_spotify_import();
            }
            Edit::SpotifyRefresh(source) => {
                if self.personal.spotify_busy
                    || self.personal.spotify_importing
                    || self.personal.tasks.values().any(|p| {
                        p.source.as_deref() == Some(&source)
                            && (p.fingerprint.starts_with("spotify-watch")
                                || p.fingerprint == "song-remove")
                    })
                {
                    return;
                }
                let wait = crate::spotify_library::retry_remaining();
                if wait > 0 {
                    self.personal.message = Some(format!(
                        "Spotify is limiting requests. Try again in {wait} seconds. Your local playlist is unchanged."
                    ));
                    return;
                }
                let Some(catalog) = &self.personal.spotify else {
                    self.personal.message = Some("Connect Spotify to sync this playlist.".into());
                    return;
                };
                let account = crate::spotify_sync::account_key(&catalog.account);
                let binding = if let Some(b) = self.settings.spotify_playlists.get(&source) {
                    if b.account != account {
                        self.personal.message = Some(
                            "Connect the Spotify account associated with this playlist.".into(),
                        );
                        return;
                    }
                    b.clone()
                } else if let Some(id) = library::spotify_id(&source) {
                    crate::spotify_sync::Binding {
                        account,
                        id,
                        writes: false,
                        snapshot: String::new(),
                    }
                } else {
                    return;
                };
                if self.source_collection(&source).is_none() {
                    return;
                }
                self.settings
                    .spotify_playlists
                    .insert(source.clone(), binding.clone());
                self.settings_dirty = true;
                let now = std::time::Instant::now();
                self.personal.spotify_checked.insert(source.clone(), now);
                self.personal.spotify_poll_due = Some(now + std::time::Duration::from_secs(20));
                self.personal_request(
                    Task::SpotifyWatch {
                        source: source.clone(),
                        binding,
                    },
                    Some(source),
                    false,
                    "spotify-watch-manual".into(),
                    "Reading Spotify playlist additions…",
                );
            }
            Edit::SpotifyToggleSync { source, enabled } => {
                if let Some(binding) = self.settings.spotify_playlists.get_mut(&source) {
                    binding.writes = enabled;
                    self.settings_dirty = true;
                }
            }
            Edit::SpotifySong {
                source,
                local_source,
            } => {
                self.personal.spotify_search_serial =
                    self.personal.spotify_search_serial.wrapping_add(1);
                let selected = crate::spotify_match::valid_uri(&source.uri).then(|| source.clone());
                let destination = local_source
                    .as_ref()
                    .and_then(|s| self.settings.spotify_playlists.get(s))
                    .map(|b| b.id.clone());
                self.personal.dialog = Some(library::Dialog::SpotifyAdd {
                    query: format!("{} {}", source.name, source.artist_names()),
                    source,
                    results: crate::model::Loadable::NotLoaded,
                    selected,
                    destination,
                    local_source,
                    local: true,
                    backup: false,
                });
                if self
                    .personal
                    .spotify
                    .as_ref()
                    .is_none_or(|c| c.entries.is_empty())
                {
                    self.apply_personal(Edit::SpotifyLoad { connect: false });
                }
            }
            Edit::SpotifyFind { source, query } => {
                let Some(account) = self
                    .personal
                    .spotify
                    .as_ref()
                    .map(|c| crate::spotify_sync::account_key(&c.account))
                else {
                    return;
                };
                let query = query.trim().chars().take(200).collect::<String>();
                if query.is_empty() {
                    return;
                }
                self.personal.spotify_search_serial =
                    self.personal.spotify_search_serial.wrapping_add(1);
                let serial = self.personal.spotify_search_serial;
                if let Some(library::Dialog::SpotifyAdd {
                    results, selected, ..
                }) = &mut self.personal.dialog
                {
                    *results = crate::model::Loadable::Loading;
                    *selected = None;
                }
                self.personal_request(
                    Task::SpotifySearch {
                        serial,
                        source,
                        query,
                        account,
                    },
                    None,
                    false,
                    format!("spotify-search:{serial}"),
                    "Searching Spotify recordings…",
                );
            }
            Edit::SpotifyChoose(uri) => {
                if let Some(library::Dialog::SpotifyAdd {
                    results: crate::model::Loadable::Loaded(tracks),
                    selected,
                    ..
                }) = &mut self.personal.dialog
                {
                    if let Some(track) = tracks.iter().find(|t| t.uri == uri) {
                        *selected = Some(track.clone());
                    }
                }
            }
            Edit::SpotifySend => self.send_spotify_song(),
            Edit::SpotifyLocalOnly => {
                if let Some(library::Dialog::SpotifyAdd {
                    source,
                    local_source: Some(target),
                    ..
                }) = self.personal.dialog.clone()
                {
                    if let Some(mut list) = self.source_collection(&target).cloned() {
                        library::append(
                            &mut list,
                            vec![crate::playlist_tools::local_track(&source)],
                        );
                        if self.save_source_collection(list) {
                            self.personal.dialog = None;
                        }
                    }
                }
            }
            Edit::Show(dialog) => {
                self.personal.seed_tracks.clear();
                self.personal.message = None;
                self.personal.dialog = Some(dialog);
            }
            Edit::CreateFrom(tracks) => {
                self.personal.seed_tracks = tracks;
                self.personal.message = None;
                self.personal.dialog = Some(library::Dialog::New {
                    name: String::new(),
                    backup: self.music_accounts[0].connected,
                });
            }
            Edit::Close => self.personal.dialog = None,
            Edit::Continue => {
                self.settings.welcome_completed = true;
                self.settings_dirty = true;
                self.backend.send(Command::GuestPlayback(true));
                self.open(Page::Home);
            }
            Edit::Create { name, backup } => {
                if !crate::playlist_tools::valid_title(&name) {
                    self.personal.message = Some("Enter a playlist name (1–100 characters)".into());
                    return;
                }
                let source = library::new_source();
                let mut collection = crate::addons::Collection {
                    title: name.trim().into(),
                    source: source.clone(),
                    owner: Some("Your Vibefy playlist".into()),
                    ..Default::default()
                };
                library::append(
                    &mut collection,
                    std::mem::take(&mut self.personal.seed_tracks),
                );
                if self.save_source_collection(collection) {
                    self.personal.dialog = None;
                    self.open(Page::LocalCollection(source.clone()));
                    if backup {
                        self.apply_personal(Edit::Backup(source));
                    }
                }
            }
            Edit::Rename {
                source,
                name,
                cover,
            } => {
                let cover = cover.trim();
                if !crate::playlist_tools::valid_title(&name)
                    || (!cover.is_empty() && !crate::addons::safe_art_url(cover))
                {
                    return;
                }
                if let Some(list) = self
                    .addons
                    .collections
                    .iter_mut()
                    .find(|c| c.source == source)
                {
                    list.title = name.trim().into();
                    list.image = (!cover.is_empty()).then(|| cover.to_owned());
                    self.personal_changed();
                    self.personal.dialog = None;
                }
            }
            Edit::Delete(source) => {
                self.addons.collections.retain(|c| c.source != source);
                self.settings.playlist_backups.remove(&source);
                self.settings.spotify_playlists.remove(&source);
                self.settings_dirty = true;
                self.personal_changed();
                self.personal.dialog = None;
                self.open(Page::Home);
            }
            Edit::Add { source, tracks } => {
                if let Some(mut list) = self
                    .addons
                    .collections
                    .iter()
                    .find(|c| {
                        c.source == source
                            && (library::owned(&source)
                                || library::spotify_id(&source).is_some()
                                || crate::addons::playlist_url(&source).is_ok())
                    })
                    .cloned()
                {
                    let before = list.tracks.len();
                    let mut seen: std::collections::HashSet<_> =
                        list.tracks.iter().map(|t| t.uri.clone()).collect();
                    let tracks: Vec<_> = tracks
                        .into_iter()
                        .filter(|t| library::valid_track(t) && seen.insert(t.uri.clone()))
                        .collect();
                    if tracks.is_empty() {
                        self.toast("No new songs to add");
                        return;
                    }
                    if before + tracks.len() > library::MAX_TRACKS {
                        self.toast("Not enough room in this playlist");
                        return;
                    }
                    library::append(&mut list, tracks.clone());
                    if self.save_source_collection(list) {
                        for track in &tracks {
                            self.personal.recommendations.signal(track, "add", true);
                        }
                        self.toast("Added to your Vibefy playlist");
                    }
                }
            }
            Edit::ReportMatch(source, uri) => {
                if !self.personal.stats_google_ready {
                    self.toast("Connect Google to report a match. Reload song works locally.");
                    return;
                }
                if let Some(scope) = self.personal.scope.clone()
                    && let Some(track) = self
                        .source_collection(&source)
                        .and_then(|list| list.tracks.iter().find(|t| t.uri == uri))
                        .cloned()
                    && !self
                        .personal
                        .tasks
                        .values()
                        .any(|p| p.source.as_ref() == Some(&source))
                {
                    self.personal_request(
                        Task::ReportMatch(Box::new(track), scope),
                        Some(source),
                        true,
                        "match-feedback".into(),
                        "Reporting match and checking alternatives…",
                    );
                }
            }
            Edit::ReloadSong(source, uri) => {
                if self
                    .personal
                    .tasks
                    .values()
                    .any(|p| p.source.as_ref() == Some(&source))
                {
                    self.toast("Playlist is updating. Try again shortly.");
                    return;
                }
                if let Some(track) = self
                    .source_collection(&source)
                    .and_then(|list| list.tracks.iter().find(|t| t.uri == uri))
                    .cloned()
                {
                    self.personal_request(
                        Task::ReloadSong(Box::new(track)),
                        Some(source),
                        false,
                        "song-reload".into(),
                        "Reloading song…",
                    );
                    self.toast("Reloading song…");
                }
            }
            Edit::MoveSong {
                source,
                uri,
                from,
                to,
            } => {
                if self
                    .personal
                    .tasks
                    .values()
                    .any(|task| task.source.as_deref() == Some(&source))
                {
                    self.toast("Wait for the current playlist update to finish.");
                    return;
                }
                let Some(list) = self.source_collection(&source) else {
                    return;
                };
                if from == to
                    || to >= list.tracks.len()
                    || !list.tracks.get(from).is_some_and(|t| t.uri == uri)
                {
                    return;
                }
                let anchor = list.tracks[to].uri.clone();
                let youtube = crate::addons::playlist_url(&source)
                    .ok()
                    .and_then(|url| url.split_once("?list=").map(|(_, id)| id.to_owned()));
                let managed = youtube.is_none();
                let remote = youtube.or_else(|| {
                    self.personal
                        .backups
                        .get(&source)
                        .map(|report| report.remote.clone())
                        .filter(|id| !id.is_empty())
                });
                if let Some(playlist) = remote {
                    let Some(scope) = self
                        .personal
                        .scope
                        .clone()
                        .filter(|_| self.music_accounts[0].connected)
                    else {
                        self.toast("Connect YouTube to move songs in this playlist.");
                        return;
                    };
                    self.personal_request(
                        Task::MoveSong {
                            source: source.clone(),
                            playlist,
                            scope,
                            managed,
                            from,
                            to,
                            song: uri,
                            anchor,
                        },
                        Some(source),
                        false,
                        "song-move".into(),
                        "Updating playlist order on YouTube…",
                    );
                } else if let Some(list) = self
                    .addons
                    .collections
                    .iter_mut()
                    .find(|c| c.source == source)
                {
                    let moved = list.tracks.remove(from);
                    list.tracks.insert(to, moved);
                    self.personal_changed();
                }
            }
            Edit::Remove {
                source,
                uri,
                local_only,
            } => {
                if self.source_collection(&source).is_none()
                    || self.personal.tasks.values().any(|task| {
                        task.source.as_deref() == Some(&source)
                            && (task.backup
                                || matches!(task.fingerprint.as_str(), "song-remove" | "song-move")
                                || task.fingerprint.starts_with("spotify-watch"))
                    })
                {
                    return;
                }
                if local_only {
                    if let Some(list) = self
                        .addons
                        .collections
                        .iter_mut()
                        .find(|c| c.source == source)
                    {
                        list.tracks.retain(|t| t.uri != uri);
                        self.personal_changed();
                    }
                    return;
                }
                let youtube_origin = crate::addons::playlist_url(&source)
                    .ok()
                    .and_then(|url| url.split_once("?list=").map(|(_, id)| id.to_owned()));
                let managed = youtube_origin.is_none();
                let youtube_id = youtube_origin.or_else(|| {
                    self.personal
                        .backups
                        .get(&source)
                        .map(|report| report.remote.clone())
                        .filter(|id| !id.is_empty())
                });
                let youtube = if let Some(id) = youtube_id {
                    match self
                        .personal
                        .scope
                        .as_ref()
                        .filter(|_| self.music_accounts[0].connected)
                    {
                        Some(scope) => Some((id, scope.clone(), managed)),
                        None => {
                            self.toast("Connect YouTube on Home to remove this song from the source playlist.");
                            return;
                        }
                    }
                } else {
                    None
                };
                if youtube.is_none() {
                    if let Some(list) = self
                        .addons
                        .collections
                        .iter_mut()
                        .find(|c| c.source == source)
                    {
                        list.tracks.retain(|t| t.uri != uri);
                        self.personal_changed();
                    }
                } else {
                    self.personal_request(
                        Task::RemoveSong {
                            source: source.clone(),
                            uri,
                            youtube,
                        },
                        Some(source),
                        false,
                        "song-remove".into(),
                        "Removing song from the playlist…",
                    );
                }
            }
            Edit::Import {
                youtube,
                url,
                backup,
            } => {
                if self.personal.tasks.values().any(|p| !p.backup) {
                    return;
                }
                if (youtube && crate::addons::playlist_url(&url).is_err())
                    || (!youtube && library::spotify_id(&url).is_none())
                {
                    self.personal.message =
                        Some("Paste a valid playlist link from the selected service".into());
                    return;
                }
                let source = if youtube {
                    crate::addons::playlist_url(&url).unwrap()
                } else {
                    format!(
                        "https://open.spotify.com/playlist/{}",
                        library::spotify_id(&url).unwrap()
                    )
                };
                // An existing import is refreshed in place, never duplicated.
                let fingerprint = if backup {
                    "backup".into()
                } else {
                    String::new()
                };
                self.personal_request(
                    Task::Import { youtube, url },
                    Some(source),
                    false,
                    fingerprint,
                    "Importing playlist…",
                );
            }
            Edit::Backup(source) | Edit::SaveBackup(source) => {
                let Some(scope) = self.personal.scope.clone() else {
                    self.personal.message = Some(
                        "Connect YouTube in Settings, then save this playlist to your account"
                            .into(),
                    );
                    return;
                };
                if self.personal.tasks.values().any(|p| {
                    (p.backup || p.fingerprint == "song-remove")
                        && p.source.as_deref() == Some(&source)
                }) {
                    return;
                }
                let Some(collection) = self.source_collection(&source).cloned() else {
                    return;
                };
                let fingerprint = library::fingerprint(&collection);
                self.settings
                    .playlist_backups
                    .insert(source.clone(), scope.clone());
                self.personal.checked_revision = None;
                self.settings_dirty = true;
                self.personal_request(
                    Task::Backup {
                        collection,
                        scope,
                        recreate_missing,
                    },
                    Some(source),
                    true,
                    fingerprint,
                    "Saving playlist to YouTube…",
                );
            }
            Edit::Export | Edit::Restore => {
                let export =
                    matches!(action, Edit::Export).then(|| self.addons.collections.clone());
                let dialog =
                    rfd::AsyncFileDialog::new().add_filter("Vibefy playlist backup", &["json"]);
                let selected = if export.is_some() {
                    Box::pin(dialog.set_file_name("vibefy-playlists.json").save_file())
                        as std::pin::Pin<
                            Box<dyn std::future::Future<Output = Option<rfd::FileHandle>> + Send>,
                        >
                } else {
                    Box::pin(dialog.pick_file())
                };
                self.personal.next = self.personal.next.wrapping_add(1);
                let request = self.personal.next;
                self.personal.tasks.insert(
                    request,
                    Pending {
                        source: None,
                        backup: false,
                        fingerprint: String::new(),
                        epoch: 0,
                        message: "Playlist backup…".into(),
                    },
                );
                self.backend.send(Command::PersonalFiles {
                    request,
                    export,
                    selected,
                });
            }
        }
    }
    fn personal_changed(&mut self) {
        self.addons.collections_revision = self.addons.collections_revision.wrapping_add(1);
        self.save_addon_collections();
    }
    pub(super) fn receive_personal(&mut self, request: u64, result: Result<Output, String>) {
        let Some(pending) = self.personal.tasks.remove(&request) else {
            return;
        };
        if pending.backup
            && (pending.epoch != self.music_accounts_serial[0] || !self.music_accounts[0].connected)
        {
            return;
        }
        if pending.fingerprint == "covers" {
            match result {
                Ok(Output::Covers(Some(index))) => {
                    self.personal.cover_index = Some(index);
                    self.personal.cover_revision = None;
                    self.sync_library_covers();
                    if pending.source.is_some() {
                        self.toast("Playlist cover updated");
                    }
                }
                Err(message) if pending.source.is_some() => self.toast(message),
                _ => {}
            }
            return;
        }
        if pending.fingerprint.starts_with("stats-") {
            self.receive_stats(result);
            return;
        }
        let spotify_import = pending.fingerprint.starts_with("spotify-import");
        if let Some(serial) = pending
            .fingerprint
            .strip_prefix("spotify-search:")
            .and_then(|s| s.parse::<u64>().ok())
        {
            if serial != self.personal.spotify_search_serial {
                return;
            }
        }
        if pending.fingerprint == "spotify-account" {
            self.personal.spotify_busy = false;
        }
        if pending.fingerprint.starts_with("phone-") {
            match result {
                Ok(Output::PhoneShared(panel)) => {
                    if let Some(p) = &panel {
                        if let Some((_, id)) = p.url.rsplit_once('/') {
                            self.personal
                                .share_keys
                                .insert(p.source.clone(), format!("shared:{id}"));
                        }
                    } else if let Some(source) = pending.source.as_ref() {
                        self.personal.share_keys.remove(source);
                    }
                    self.personal.cover_revision = None;
                    self.personal.phone_panel = panel;
                    self.personal.phone_status = if self.personal.phone_panel.is_some() {
                        "Scan with your phone camera. No account is required."
                    } else {
                        "Sharing disabled. Existing phone copies are kept."
                    }
                    .into();
                }
                Ok(Output::PhoneSynced(keys)) => {
                    self.personal.share_keys = keys;
                    self.personal.cover_revision = None;
                    self.personal.phone_due.get_or_insert(
                        std::time::Instant::now() + std::time::Duration::from_secs(86400),
                    );
                }
                Err(error) => {
                    self.personal.phone_status = error;
                    self.personal.phone_due =
                        Some(std::time::Instant::now() + std::time::Duration::from_secs(60));
                }
                _ => {}
            }
            return;
        }
        let mut report_status = None;
        let result = match result {
            Ok(Output::MatchFeedback(Some((track, id)), reported)) => {
                report_status = Some(reported);
                Ok(Output::Reloaded(track, id))
            }
            other => other,
        };
        let mut failed = result.is_err();
        let imported_editable = match &result {
            Ok(Output::SpotifyImported { editable, .. }) => Some(*editable),
            _ => None,
        };
        match result {
            Ok(Output::MatchFeedback(None,reported))=>{
                self.toast(if reported {"Reported. No verified alternative yet."} else {"Report not sent. No verified alternative found."});
            }
            Ok(Output::MatchFeedback(Some(_),_))=>unreachable!(),
            Ok(Output::Reloaded(track,video)) => {
                if pending.epoch!=self.music_accounts_serial[0] {return;}
                let Some(row)=self.addons.collections.iter_mut()
                    .find(|c|pending.source.as_ref()==Some(&c.source))
                    .and_then(|c|c.tracks.iter_mut().find(|t|t.uri==track.uri)) else {return};
                *row=(*track).clone();
                self.personal_changed();
                self.personal.reload_lyrics.insert(track.uri.clone());
                if self.now_playing().is_some_and(|t|t.uri==track.uri) {
                    self.request_spicy_lyrics(true);
                }
                self.backend.send(Command::ReloadSong(track,video));
                self.toast(match report_status {Some(true)=>"Reported · Alternative saved",Some(false)=>"Alternative saved · Report not sent",None=>"Song refreshed"});
            }
            Ok(Output::SongMoved { from,to,song,anchor }) => {
                if pending.epoch==self.music_accounts_serial[0]
                    && let Some(list)=self.addons.collections.iter_mut().find(|c|pending.source.as_deref()==Some(c.source.as_str()))
                    && list.tracks.get(from).is_some_and(|t|t.uri==song)
                    && list.tracks.get(to).is_some_and(|t|t.uri==anchor)
                {
                    let moved=list.tracks.remove(from);
                    list.tracks.insert(to,moved);
                    self.personal_changed();
                    self.toast("Playlist order updated on YouTube");
                } else if pending.epoch==self.music_accounts_serial[0] {
                    self.toast("YouTube updated. Refresh the playlist to see its new order.");
                }
            }
            Ok(Output::SongRemoved(uri)) => {
                if let Some(list)=self.addons.collections.iter_mut()
                    .find(|c| pending.source.as_deref()==Some(c.source.as_str())) {
                    list.tracks.retain(|t|t.uri!=uri);
                    self.personal_changed();
                    self.toast("Song removed from the playlist");
                }
            }
            Ok(Output::OfflineEstimate(plan)) => self.personal.offline_plan = Some(plan),
            Ok(Output::OfflineSaved(count)) => {
                let message = format!("{count} songs available offline");
                self.personal.message = Some(message.clone());
                self.toast(message);
            }
            Ok(Output::OfflineRemoved) => self.toast("Offline download removed"),
            Ok(Output::Covers(_) | Output::PhoneShared(_) | Output::PhoneSynced(_)) => {},
            Ok(Output::SpotifyMatches{serial,tracks}) => {
                if serial==self.personal.spotify_search_serial {
                    if let Some(library::Dialog::SpotifyAdd{results,..})=&mut self.personal.dialog {*results=crate::model::Loadable::Loaded(tracks);}
                }
            }
            Ok(Output::SpotifyChanged{source,account,snapshot,collection}) => {
                if self.personal.spotify.as_ref().is_none_or(|c|crate::spotify_sync::account_key(&c.account)!=account) {return;}
                if self.settings.spotify_playlists.get(&source).is_none_or(|b|b.account!=account) {return;}
                let mut added=0;
                if let Some(remote)=collection {
                    if let Some(mut local)=self.source_collection(&source).cloned() {
                        added=crate::spotify_sync::append_remote(&mut local,remote.tracks);
                        if added>0 && !self.save_source_collection(local) {return;}
                    }
                }
                if pending.fingerprint=="spotify-watch-manual" {self.personal.message=Some(if added==0 {"Spotify playlist is up to date.".into()}else{format!("Added {added} new songs from Spotify. Local songs were kept.")});}
                if let Some(binding)=self.settings.spotify_playlists.get_mut(&source) {binding.snapshot=snapshot;self.settings_dirty=true;}
            }
            Ok(Output::SpotifyCatalog(mut catalog)) => {
                if let (Some(next),Some(previous))=(&mut catalog,&self.personal.spotify) {
                    if next.account==previous.account && next.error.is_some() && (previous.loaded || !previous.entries.is_empty()) {
                        next.entries=previous.entries.clone();
                    }
                }
                if let Some(catalog)=&catalog {
                    self.personal.message=catalog.error.clone();
                }
                self.personal.spotify = catalog;
                if let Some(library::Dialog::Spotify { selected, .. }) = &mut self.personal.dialog { selected.clear(); }
                if let Some(account)=self.personal.spotify.as_ref().map(|c|c.account.clone()) {
                    if self.personal.spotify_resume_account.as_deref()!=Some(account.as_str()) {
                        self.backend.send(Command::ResumeSpotifyAdditions(account.clone()));
                        self.personal.spotify_resume_account=Some(account);
                    }
                    if self.personal.spotify.as_ref().is_some_and(|c|!c.loaded) {self.apply_personal(Edit::SpotifyLoad{connect:false});}
                }
            }
            Ok(Output::SpotifyDisconnected) => {
                self.personal.spotify = None;
                self.personal.message = Some("Spotify disconnected. Your imported playlists are kept.".into());
            }
            Ok(Output::LegacyRecovered(collections)) => {
                match crate::playlist_recovery::merge(&mut self.addons.collections, collections) {
                    Ok(count) => {
                        // Queue the library before its completion flag on the same file writer.
                        self.personal_changed();
                        self.settings.playlist_snapshot_recovery_v1 = true;
                        self.settings_dirty = true;
                        if count > 0 { self.personal.message = Some(format!("Recovered {count} saved playlists. Spotify and YouTube playlists are now independent.")); }
                    }
                    Err(error) => self.personal.message = Some(format!("Playlist recovery: {error}. Original files were kept; recovery can be retried after restarting.")),
                }
            }
            Ok(Output::Recovered{collection,scope,report})=>{
                if pending.epoch!=self.music_accounts_serial[0] || !self.music_accounts[0].connected {return;}
                let source=collection.source.clone();
                if self.source_collection(&source).is_none() {self.save_source_collection(collection);}
                self.settings.playlist_backups.insert(source.clone(),scope.clone());self.settings_dirty=true;
                self.personal.scope=Some(scope);self.personal.backups.insert(source.clone(),report);
                self.personal.dialog=None;self.open(Page::LocalCollection(source));
            }
            Ok(Output::PublicSpotifyImported(collection, skipped)) => {
                let source=collection.source.clone();
                let count=collection.tracks.len();
                if self.save_source_collection(collection) {
                    self.personal.dialog=None;
                    self.open(Page::LocalCollection(source.clone()));
                    self.toast(format!("{count} songs imported · {} skipped",skipped.len()));
                    self.personal.message=(!skipped.is_empty()).then(|| format!("Skipped songs: {}",skipped.join("; ")));
                    if pending.fingerprint=="backup" && pending.epoch==self.music_accounts_serial[0] { self.apply_personal(Edit::Backup(source)); }
                }
            }
            Ok(Output::Imported(collection) | Output::SpotifyImported{collection,..})=>{
                let source=collection.source.clone();
                let imported=collection.tracks.len();
                if let Some(editable)=imported_editable {
                    if let Some(catalog)=&mut self.personal.spotify {
                        if let Some(entry)=catalog.entries.iter_mut().find(|e|e.source(&catalog.account)==source) {entry.editable=editable;}
                    }
                }
                if self.save_source_collection(collection) {
                    if spotify_import {
                        if let Some(catalog)=&self.personal.spotify {
                            if self.personal.spotify_follow {
                                if let Some(entry)=catalog.entries.iter().find(|e|e.source(&catalog.account)==source) {
                                    self.settings.spotify_playlists.insert(source.clone(),crate::spotify_sync::Binding{account:crate::spotify_sync::account_key(&catalog.account),id:entry.id.clone(),writes:entry.editable,snapshot:String::new()});
                                    self.settings_dirty=true;
                                }
                            } else {self.settings.spotify_playlists.remove(&source);self.settings_dirty=true;}
                        }
                    }
                    self.personal.dialog=None;
                    if !spotify_import {
                        self.open(Page::LocalCollection(source.clone()));
                        self.toast(format!("{imported} songs imported"));
                    }
                    self.personal.message=Some(format!("{imported} songs imported on this device"));
                    if matches!(pending.fingerprint.as_str(),"backup"|"spotify-import-backup") && pending.epoch==self.music_accounts_serial[0] {
                        if spotify_import {
                            if let Some(scope)=self.personal.scope.clone() {
                                self.settings.playlist_backups.insert(source,scope);
                                self.personal.checked_revision=None;
                                self.settings_dirty=true;
                            }
                        } else {self.apply_personal(Edit::Backup(source));}
                    }
                } else { failed=true; }
            }
            Ok(Output::Restored(lists))=>{
                match crate::playlist_backup::merge(&mut self.addons.collections, lists) {
                    Ok(count) => { self.personal_changed(); self.personal.message=Some(format!("Restored {count} playlists. Existing playlists were kept; identical backups were skipped.")); self.open(Page::Home); }
                    Err(error) => self.personal.message=Some(error.to_string()),
                }
            }
            Ok(Output::Exported)=>self.personal.message=Some("Playlist backup exported. It contains metadata only, without music or account credentials.".into()),
            Ok(Output::Account{scope,reports,stats,google_ready,liked})=>{
                if let Some(mut collection) = liked {
                    if let Some(local) = self.source_collection(&collection.source) {
                        library::append(&mut collection, local.tracks.clone());
                    }
                    self.save_source_collection(collection);
                }
                if self.personal.stats.as_ref().is_none_or(|(owner, previous)| owner != &scope || previous.is_err()) {
                    self.personal.stats = Some((scope.clone(), stats));
                }
                self.personal.scope=Some(scope);
                self.personal.backups=reports;
                let source = self.liked_playlist_source();
                let guest_source = library::liked_source("guest");
                if let Some(guest) = self.source_collection(&guest_source).cloned().filter(|c| !c.tracks.is_empty()) {
                    let mut collection = self.source_collection(&source).cloned().unwrap_or(crate::addons::Collection {
                        source: source.clone(), title: "Vibefy liked songs".into(), tracks: Vec::new(), image: None, owner: None,
                    });
                    library::append(&mut collection, guest.tracks);
                    if self.save_source_collection(collection) {
                        self.addons.collections.retain(|c| c.source != guest_source);
                        self.personal_changed();
                    }
                }
                if self.source_collection(&source).is_some() {
                    self.settings.playlist_backups.insert(source, self.personal.scope.clone().unwrap());
                    self.settings_dirty = true;
                    self.personal.checked_revision = None;
                }
                self.personal.stats_google_ready = google_ready;
                self.personal.stats_sync_due = Some(std::time::Instant::now());
            }
            Ok(Output::StatsCloud { .. }) => {}
            Ok(Output::Backed{source,report})=>{
                self.personal.message=Some(if let Some(message)=&report.message {format!("Saved locally. YouTube backup: {message}")} else if report.missing>0 {format!("YouTube copy saved; {} songs could not be matched. Your complete local playlist is kept.",report.missing)} else {"Playlist saved to YouTube".into()});
                self.personal.backups.insert(source,report);
                self.personal.cover_revision = None;
            }
            Err(error)=>{
                if pending.fingerprint=="song-reload" || pending.fingerprint=="match-feedback" || pending.fingerprint.starts_with("offline-") || matches!(pending.fingerprint.as_str(),"song-remove"|"song-move") {
                    self.toast(error.clone());
                }
                if pending.fingerprint.starts_with("spotify-watch") {
                    let wait=crate::spotify_library::retry_remaining();
                    if wait>0 {self.personal.spotify_poll_due=Some(std::time::Instant::now()+std::time::Duration::from_secs(wait));}
                    else {self.personal.spotify_poll_due=Some(std::time::Instant::now()+std::time::Duration::from_secs(60));}
                }
                if pending.fingerprint.starts_with("spotify-search:") {
                    if let Some(library::Dialog::SpotifyAdd{results,..})=&mut self.personal.dialog {*results=crate::model::Loadable::Failed(error.clone());}
                }
                if pending.backup && let Some(source)=pending.source {self.personal.backups.entry(source).or_default().message=Some(error.clone());}
                if !error.contains("selection cancelled") {self.personal.message=Some(error);}
            }
        }
        if spotify_import {
            if failed {
                self.personal.spotify_queue.clear();
                self.personal.spotify_importing = false;
                if let Some(message) = &mut self.personal.message {
                    message.push_str(" Completed local imports were kept. Select the remaining playlists to retry.");
                }
            } else {
                self.personal.spotify_completed += 1;
                self.next_spotify_import();
            }
        }
    }
    fn next_spotify_import(&mut self) {
        if self.personal.spotify_backup_epoch != self.music_accounts_serial[0] {
            self.personal.spotify_backup = false;
        }
        let Some(entry) = self.personal.spotify_queue.pop_front() else {
            self.personal.spotify_importing = false;
            self.personal.message = Some(format!(
                "Imported {} Spotify collections. Saved locally{}.",
                self.personal.spotify_completed,
                if self.personal.spotify_backup {
                    "; selected YouTube copies are being saved separately"
                } else {
                    ""
                }
            ));
            return;
        };
        let Some(account) = self.personal.spotify.as_ref().map(|c| c.account.clone()) else {
            self.personal.spotify_importing = false;
            self.personal.spotify_queue.clear();
            return;
        };
        let source = entry.source(&account);
        let message = format!(
            "Importing Spotify · {}/{} · {}",
            self.personal.spotify_completed + 1,
            self.personal.spotify_total,
            entry.title
        );
        self.personal_request(
            Task::SpotifyImport { entry, account },
            Some(source),
            false,
            if self.personal.spotify_backup {
                "spotify-import-backup"
            } else {
                "spotify-import"
            }
            .into(),
            &message,
        );
    }
    fn send_spotify_song(&mut self) {
        let Some(library::Dialog::SpotifyAdd {
            selected: Some(track),
            destination: Some(id),
            local_source,
            local,
            backup,
            ..
        }) = self.personal.dialog.clone()
        else {
            return;
        };
        let Some(catalog) = self.personal.spotify.clone() else {
            return;
        };
        let Some(entry) = catalog
            .entries
            .iter()
            .find(|e| e.id == id && e.editable)
            .cloned()
        else {
            return;
        };
        if !crate::spotify_sync::valid_addition(&id, &[track.uri.clone()]) {
            return;
        }
        let key = crate::spotify_sync::account_key(&catalog.account);
        let source = local_source.unwrap_or_else(|| entry.source(&catalog.account));
        if self
            .settings
            .spotify_playlists
            .get(&source)
            .is_some_and(|b| b.account != key || b.id != id)
        {
            self.personal.message =
                Some("Reconnect the Spotify account associated with this copy.".into());
            return;
        }
        if local {
            let mut list = self.source_collection(&source).cloned().unwrap_or_else(|| {
                crate::addons::Collection {
                    source: source.clone(),
                    title: entry.title.clone(),
                    image: entry.image.clone(),
                    owner: Some("Spotify copy · Additions only".into()),
                    ..Default::default()
                }
            });
            let mut song = crate::playlist_tools::local_track(&track);
            if track.explicit {
                song.album.push_str(" [Explicit]");
            }
            library::append(&mut list, vec![song]);
            if !self.save_source_collection(list) {
                return;
            }
            self.settings
                .spotify_playlists
                .entry(source.clone())
                .or_insert(crate::spotify_sync::Binding {
                    account: key,
                    id: id.clone(),
                    writes: true,
                    snapshot: String::new(),
                });
            self.settings_dirty = true;
            if backup {
                self.apply_personal(Edit::Backup(source.clone()));
            }
        }
        self.personal
            .spotify_pending
            .insert((source.clone(), track.uri.clone()));
        self.backend
            .send(Command::SpotifyAddition(crate::playlist_outbox::Addition {
                account: catalog.account,
                playlist_id: id,
                playlist_name: entry.title,
                uris: vec![track.uri],
                position: None,
            }));
        self.personal.dialog = None;
        self.personal.message = Some(
            if local {
                "Saved in Vibefy. The Spotify addition is pending; you can keep listening."
            } else {
                "Spotify addition pending. You can keep listening."
            }
            .into(),
        );
    }
    pub(super) fn receive_spotify_addition(
        &mut self,
        account: String,
        playlist: String,
        uris: Vec<String>,
        result: Option<Result<(), String>>,
    ) {
        if self
            .personal
            .spotify
            .as_ref()
            .is_none_or(|c| c.account != account)
        {
            return;
        }
        let entry = crate::spotify_library::Entry {
            editable: true,
            id: playlist,
            title: String::new(),
            image: None,
            count: None,
        };
        let source = entry.source(&account);
        for uri in uris {
            if result.is_none() {
                self.personal.spotify_pending.insert((source.clone(), uri));
            } else {
                self.personal.spotify_pending.remove(&(source.clone(), uri));
            }
        }
        if let Some(result) = result {
            match result {
                Ok(()) => {
                    self.personal.spotify_checked.remove(&source);
                    self.personal.message = Some(
                        if self.source_collection(&source).is_some() {
                            "Song added to Spotify. Your Vibefy copy is saved."
                        } else {
                            "Song added to Spotify."
                        }
                        .into(),
                    );
                }
                Err(error) => {
                    self.personal.message = Some(format!(
                        "{}Spotify: {error}",
                        if self.source_collection(&source).is_some() {
                            "Saved in Vibefy. "
                        } else {
                            ""
                        }
                    ))
                }
            }
        }
    }
}
