use super::*;
use crate::addons::{Command as AddonCommand, Id};

impl App {
    pub(crate) fn connect_devices(&mut self) {
        if self.device_sync.is_none()
            && self.device_sync_account_ready
            && self.music_accounts[0].connected
            && self.network_reachable
            && self.addons.jam.is_none()
            && let Ok(proxy) = self.settings.proxy_config()
        {
            let id = self
                .settings
                .device_sync_id
                .get_or_insert_with(|| {
                    self.settings_dirty = true;
                    crate::device_sync::Session::new_id()
                })
                .clone();
            self.device_sync = Some(crate::device_sync::Session::connect(
                id,
                self.dirs.config.clone(),
                proxy,
                self.waker.clone(),
                &self.settings.device_name,
            ));
        }
    }

    pub(crate) fn close_device_sync(&mut self) {
        use crate::player::PlayerCommand;
        if let Some(session) = self.device_sync.take() {
            if session
                .applied
                .as_ref()
                .is_some_and(|state| state.output.as_deref() == Some(&session.id))
                || session.disconnecting.is_some()
            {
                self.backend.player(PlayerCommand::SetPlaying(false));
            }
        }
    }

    fn share_local_device_queue(&self, revision: u64) -> bool {
        let index = self.local.queue_index;
        let tracks = &self.local.queue_tracks;
        let (queue, index) = if index < tracks.len() {
            let from = index.saturating_sub(100);
            let queue = tracks
                .iter()
                .skip(from)
                .take(500)
                .map(crate::device_sync::track)
                .collect::<Option<Vec<_>>>();
            (queue, index - from)
        } else {
            (None, 0)
        };
        let queue = queue.map(|queue| (queue, index)).or_else(|| {
            self.local
                .track
                .as_ref()
                .and_then(crate::device_sync::track)
                .map(|track| (vec![track], 0))
        });
        queue
            .zip(self.device_sync.as_ref())
            .is_some_and(|((queue, index), session)| {
                session.send_at(
                    revision,
                    serde_json::json!({
                        "action":"start","queue":queue,"index":index,
                        "position":f64::from(self.local.position_now())/1000.0,
                        "shuffle":self.local.shuffle,
                        "playing":true
                    }),
                )
            })
    }

    fn share_device_tracks(
        &self,
        tracks: &[crate::player::LocalTrack],
        index: usize,
        shuffle: bool,
        revision: u64,
    ) -> bool {
        if index >= tracks.len() {
            return false;
        }
        let from = index.saturating_sub(100);
        let Some(queue) = tracks
            .iter()
            .skip(from)
            .take(500)
            .map(crate::device_sync::track)
            .collect::<Option<Vec<_>>>()
        else {
            return false;
        };
        self.device_sync.as_ref().is_some_and(|session| {
            session.send_at(
                revision,
                serde_json::json!({
                    "action":"start","queue":queue,"index":index-from,"shuffle":shuffle
                }),
            )
        })
    }

    /// A remote queue can be active even when it has no neighbour in this direction.
    pub fn connected_queue_neighbour(
        &self,
        next: bool,
    ) -> Option<Option<crate::player::LocalTrack>> {
        self.device_sync.as_ref()?.remote_neighbour(next)
    }

    pub(super) fn shared_device_now(&self) -> Option<NowPlaying> {
        let session = self.device_sync.as_ref()?;
        let snapshot = session.snapshot()?;
        let state = &snapshot.state;
        let output = state.output.as_deref()?;
        if output == session.id {
            return None;
        }
        let device = snapshot.devices.iter().find(|device| device.id == output);
        let track = state
            .queue
            .get(usize::try_from(state.index).ok()?)?
            .display();
        let cover = track
            .cover_url
            .clone()
            .or_else(|| self.local_art(&track.uri));
        let position_ms = session.displayed_position(&snapshot);
        Some(NowPlaying {
            local: false,
            device_name: Some(
                device.map_or_else(|| "Device offline".into(), |device| device.name.clone()),
            ),
            device_kind: None,
            uri: track.uri,
            id: None,
            title: track.title,
            subtitle: String::new(),
            artists: track.artists,
            album_name: track.album_name,
            album_id: None,
            show_id: None,
            art_url: cover.clone(),
            art_small: cover,
            duration_ms: track.duration_ms,
            position_ms,
            playing: device.is_some() && state.playing && snapshot.output_responsive(),
            loading: device.is_some() && (state.handoff.is_some() || !snapshot.output_responsive()),
            shuffle: state.shuffle,
            repeat: if state.repeat {
                crate::player::RepeatMode::Context
            } else {
                crate::player::RepeatMode::Off
            },
            volume_percent: session.displayed_volume(state),
            can_control: device.is_some(),
            can_set_volume: device.is_some(),
            is_episode: false,
            resuming: false,
        })
    }

    pub(super) fn handle_device_sync_action(&mut self, action: &Action) -> bool {
        use serde_json::json;
        let Some(session) = self.device_sync.as_ref() else {
            return false;
        };
        let Some(snapshot) = session.snapshot() else {
            // Keep a disconnected output stopped until the relay confirms ownership.
            return session.applied.as_ref().is_some_and(|state| {
                state.output.as_deref() == Some(&session.id)
                    && matches!(
                        action,
                        Action::TogglePlay
                            | Action::PlayUris { .. }
                            | Action::PlayFromRow { .. }
                            | Action::PlayContext { .. }
                            | Action::ShufflePlay(_)
                    )
            });
        };
        let position = session.displayed_position(&snapshot);
        let state = snapshot.state;
        let packet = match action {
            Action::TogglePlay if state.index >= 0 => {
                json!({"action":if state.playing {"pause"} else {"play"}})
            }
            Action::Next => json!({"action":"next"}),
            Action::Previous => json!({"action":"previous"}),
            Action::Seek(_) | Action::SeekBy(_) if state.index >= 0 => {
                let position = match action {
                    Action::Seek(target) => f64::from(*target) / 1000.0,
                    Action::SeekBy(delta) => (f64::from(position) + *delta as f64) / 1000.0,
                    _ => unreachable!(),
                };
                let track = &state.queue[state.index as usize];
                let duration = state.duration(state.index as usize);
                json!({"action":"seek","position":position.clamp(0.0, if duration > 0.0 {duration} else {86400.0}),
                    "track":&track.id,"index":state.index})
            }
            Action::SetVolume(volume) => json!({"action":"volume","volume":volume}),
            Action::VolumeBy(delta) => {
                json!({"action":"volume","volume":(i16::from(session.displayed_volume(&state))+i16::from(*delta)).clamp(0,100)})
            }
            Action::ToggleMute => {
                let current = session.displayed_volume(&state);
                let volume = if current == 0 {
                    self.volume_before_mute.take().unwrap_or(50).max(5)
                } else {
                    self.volume_before_mute = Some(current);
                    0
                };
                json!({"action":"volume","volume":volume})
            }
            Action::ToggleShuffle
            | Action::SetShuffle(_)
            | Action::CycleRepeat
            | Action::SetRepeat(_) => {
                let shuffle = match action {
                    Action::ToggleShuffle => !state.shuffle,
                    Action::SetShuffle(value) => *value,
                    _ => state.shuffle,
                };
                let repeat = match action {
                    Action::CycleRepeat => !state.repeat,
                    Action::SetRepeat(mode) => *mode != crate::player::RepeatMode::Off,
                    _ => state.repeat,
                };
                let mut order = state
                    .order
                    .unwrap_or_else(|| (0..state.queue.len()).collect());
                if shuffle && !state.shuffle {
                    use rand::seq::SliceRandom;
                    order.shuffle(&mut rand::rng());
                }
                json!({"action":"modes","shuffle":shuffle,"repeat":repeat,"order":order})
            }
            Action::AddToQueue { uri, .. } => {
                let track = self
                    .find_track_metadata(uri)
                    .unwrap_or_else(|| self.placeholder_track(uri));
                let Some(track) = crate::device_sync::track(&track) else {
                    self.toast("This recording cannot be shared.");
                    return true;
                };
                json!({"action":"add","track":track})
            }
            Action::QueueMany { songs } => {
                let tracks = songs
                    .iter()
                    .filter_map(|(uri, _)| {
                        let track = self
                            .find_track_metadata(uri)
                            .unwrap_or_else(|| self.placeholder_track(uri));
                        crate::device_sync::track(&track)
                    })
                    .take(500usize.saturating_sub(state.queue.len()))
                    .collect::<Vec<_>>();
                if tracks.is_empty() {
                    self.toast("No supported tracks can be added to this queue.");
                    return true;
                }
                json!({"action":"add-many","tracks":tracks})
            }
            Action::MoveContextQueueRow { from, to, uri } => {
                let Some(from_index) = state.upcoming_index(*from) else {
                    return true;
                };
                let Some(to_index) = state.upcoming_index(*to) else {
                    return true;
                };
                if !state
                    .queue
                    .get(from_index)
                    .and_then(|track| track.playback())
                    .is_some_and(|track| track.uri == *uri)
                {
                    return true;
                }
                json!({"action":"move-upcoming","from":from_index,"to":to_index})
            }
            Action::ClearQueue => json!({"action":"clear-upcoming"}),
            Action::RemoveFromQueue { rows } => {
                json!({"action":"remove-many","indices":rows.iter().filter_map(|(index, uri)| {
                let id = crate::device_sync::track(&self.find_track_metadata(uri).unwrap_or_else(||self.placeholder_track(uri)))?;
                let ordered = state.upcoming_index(*index)?;
                state.queue.get(ordered).filter(|track| id["id"].as_str()==Some(&track.id)).map(|_| ordered)
            }).collect::<Vec<_>>()})
            }
            Action::PlayFromRow {
                context,
                uri,
                index,
            } => {
                if let RowContext::View {
                    uris, context_uri, ..
                } = context
                    && let Some(source) = context_uri.strip_prefix("local-collection:")
                {
                    self.play_source_view(source, uris, *index, uri.is_empty());
                    return true;
                }
                let uris = match context {
                    RowContext::Queue => {
                        if let Some(physical) = state.upcoming_index(*index as usize) {
                            session.send_at(
                                state.revision,
                                json!({"action":"select","index":physical}),
                            );
                        }
                        return true;
                    }
                    RowContext::Uris(uris) | RowContext::View { uris, .. } => uris.to_vec(),
                    RowContext::Context { uri: context, .. } => self
                        .context_track_uris(context)
                        .unwrap_or_else(|| vec![uri.clone()]),
                };
                let start = uris
                    .get(*index as usize)
                    .filter(|item| *item == uri)
                    .map(|_| *index as usize)
                    .or_else(|| uris.iter().position(|item| item == uri))
                    .unwrap_or(0);
                let tracks: Vec<_> = uris
                    .iter()
                    .map(|uri| {
                        self.find_track_metadata(uri)
                            .unwrap_or_else(|| self.placeholder_track(uri))
                    })
                    .collect();
                if !self.share_device_tracks(&tracks, start, self.shuffle_wanted, state.revision) {
                    self.toast("This queue cannot be shared.");
                }
                return true;
            }
            Action::PlayContext {
                uri,
                offset_uri,
                offset_index,
            } => {
                let uris = self
                    .context_track_uris(uri)
                    .unwrap_or_else(|| vec![uri.clone()]);
                let index = offset_index
                    .map(|n| n as usize)
                    .or_else(|| {
                        offset_uri
                            .as_ref()
                            .and_then(|offset| uris.iter().position(|uri| uri == offset))
                    })
                    .unwrap_or(0);
                let tracks: Vec<_> = uris
                    .iter()
                    .map(|uri| {
                        self.find_track_metadata(uri)
                            .unwrap_or_else(|| self.placeholder_track(uri))
                    })
                    .collect();
                if !self.share_device_tracks(&tracks, index, self.shuffle_wanted, state.revision) {
                    self.toast("This queue cannot be shared.");
                }
                return true;
            }
            Action::ShufflePlay(uri) => {
                let uris = self
                    .context_track_uris(uri)
                    .unwrap_or_else(|| vec![uri.clone()]);
                let index = rand::random_range(0..uris.len());
                let tracks: Vec<_> = uris
                    .iter()
                    .map(|uri| {
                        self.find_track_metadata(uri)
                            .unwrap_or_else(|| self.placeholder_track(uri))
                    })
                    .collect();
                if !self.share_device_tracks(&tracks, index, true, state.revision) {
                    self.toast("This queue cannot be shared.");
                }
                return true;
            }
            Action::PlayUris { uris, index } => {
                let tracks: Vec<_> = uris
                    .iter()
                    .map(|uri| {
                        self.find_track_metadata(uri)
                            .unwrap_or_else(|| self.placeholder_track(uri))
                    })
                    .collect();
                if !self.share_device_tracks(
                    &tracks,
                    *index as usize,
                    self.shuffle_wanted,
                    state.revision,
                ) {
                    self.toast("This queue cannot be shared.");
                }
                return true;
            }
            _ => return false,
        };
        let seek_ms = packet["position"]
            .as_f64()
            .filter(|_| packet["action"] == "seek")
            .map(|sec| (sec * 1000.0) as u32);
        let volume = packet["volume"].as_u64().map(|value| value as u8);
        if !session.send_at(state.revision, packet) {
            self.toast("Device sync is reconnecting. Try again.");
            return true;
        }
        let output = state.output.as_deref() == Some(&session.id);
        let Some(session) = self.device_sync.as_mut() else {
            return true;
        };
        if let Some(seek_ms) = seek_ms {
            session.pending_seek = Some((
                state.seek_version,
                state.queue_version,
                state.index,
                seek_ms,
                Instant::now(),
            ));
            if output {
                self.pending_local_position = Some((seek_ms, Instant::now()));
            }
        }
        if let Some(volume) = volume {
            session.pending_volume = Some((volume, Instant::now()));
            if output {
                self.backend
                    .player(crate::player::PlayerCommand::VolumePreview(
                        percent_to_volume(volume),
                    ));
            }
        }
        true
    }

    pub(super) fn tick_device_sync(&mut self, ctx: &egui::Context) {
        use crate::player::{LoadSpec, Playback, PlayerCommand, RepeatMode};
        use serde_json::json;
        if !self.device_sync_account_ready || !self.music_accounts[0].connected {
            self.close_device_sync();
        }
        if self.device_sync.is_none() {
            if let Some(command) = self.pending_device_jam.take() {
                self.apply_addon(command, ctx);
                return;
            }
        }
        let Some(session) = self.device_sync.as_mut() else {
            return;
        };
        let was_output = session
            .applied
            .as_ref()
            .is_some_and(|state| state.output.as_deref() == Some(&session.id));
        let (snapshot, dropped_at) = session.poll_connection();
        if let Some(since) = dropped_at
            && was_output
            && !session.needs_snapshot
            && self.local.playback == Playback::Playing
            && !self.local.loading
            && session.disconnecting.is_none()
        {
            session.interrupted_at = Some(since);
        }
        let Some(snapshot) = snapshot else {
            if was_output && !session.needs_snapshot {
                log::info!("Connect: pausing local output until ownership is confirmed");
                self.backend.player(PlayerCommand::SetPlaying(false));
            }
            session.released = None;
            session.needs_snapshot = true;
            session.clear_output_pause();
            session.seeded_empty_revision = None;
            if session.disconnecting.is_some() {
                self.device_sync = None;
            }
            return;
        };
        let position_ms = snapshot.position();
        let state = snapshot.state;
        let output = state.output.as_deref() == Some(&session.id);
        if session.pending_volume.is_some_and(|(volume, since)| {
            volume == state.volume || since.elapsed() >= Duration::from_secs(2)
        }) {
            session.pending_volume = None;
        }
        if session
            .pending_seek
            .is_some_and(|(version, queue, index, position, since)| {
                index != state.index
                    || queue != state.queue_version
                    || since.elapsed() >= Duration::from_secs(2)
                    || state.seek_version > version && position.abs_diff(position_ms) < 1200
            })
        {
            session.pending_seek = None;
        }
        let release_position = || {
            let at = usize::try_from(state.index).ok();
            let current = self
                .local
                .track
                .as_ref()
                .and_then(|track| state.recording_index(&track.uri));
            let position = if at.is_some() && current == at {
                self.local.position_now()
            } else {
                position_ms
            };
            f64::from(position) / 1000.0
        };
        if let Some(since) = session.disconnecting {
            ctx.request_repaint_after(Duration::from_millis(500));
            if since.elapsed() >= Duration::from_secs(8) {
                if self.pending_device_jam.is_none() {
                    self.close_device_sync();
                    return;
                }
                session.disconnecting = None;
                self.pending_device_jam = None;
                self.toast("Could not switch to Jam. Try again when Vibefy Connect is available.");
                return;
            }
            if !output {
                self.device_sync = None;
            } else if self.local.playback == Playback::Playing || self.local.loading {
                if session.should_pause_output(Instant::now()) {
                    self.backend.player(PlayerCommand::SetPlaying(false));
                }
            } else if session.released != Some(state.revision)
                && session.send_at(
                    state.revision,
                    json!({"action":"detach-output","position":release_position()}),
                )
            {
                session.released = Some(state.revision);
            }
            return;
        }
        if output && state.handoff.is_some() {
            if session.released == Some(state.revision) && !session.needs_snapshot {
                return;
            }
            if let Some(since) = session.interrupted_at
                && let Some(old) = &session.applied
                && let Some(track) = &self.local.track
                && state.resume_after_drop(old, &session.id, &track.uri, since.elapsed())
            {
                if session.send_at(
                    state.revision,
                    json!({"action":"resume-output",
                    "id":state.queue[state.index as usize].id, "index":state.index,
                    "position":release_position(), "playing":true}),
                ) {
                    log::info!("Connect: requesting previous output after brief interruption");
                    session.released = Some(state.revision);
                    session.interrupted_at = None;
                    session.needs_snapshot = false;
                    session.applied = Some(state);
                } else {
                    ctx.request_repaint_after(Duration::from_millis(100));
                }
                return;
            }
            session.interrupted_at = None;
            if self.local.playback == Playback::Playing || self.local.loading {
                ctx.request_repaint_after(Duration::from_millis(500));
                if session.should_pause_output(Instant::now()) {
                    self.backend.player(PlayerCommand::SetPlaying(false));
                }
            } else if session.released != Some(state.revision)
                && session.send_at(
                    state.revision,
                    json!({"action":"release-output","position":release_position()}),
                )
            {
                session.released = Some(state.revision);
            }
            session.applied = Some(state);
            return;
        }
        session.clear_output_pause();
        session.interrupted_at = None;
        let first = std::mem::take(&mut session.needs_snapshot);
        if state.index < 0
            && state.output.is_none()
            && session.seeded_empty_revision != Some(state.revision)
            && !self.local.loading
            && self.local.playback == Playback::Playing
            && self.local.track.is_some()
        {
            let revision = state.revision;
            session.applied = Some(state);
            session.seeded_empty_revision = Some(revision);
            self.share_local_device_queue(revision);
            return;
        }
        if !first
            && session
                .applied
                .as_ref()
                .is_some_and(|old| old.revision == state.revision)
        {
            if !output || self.local.loading {
                return;
            }
            // Do not serialize artwork and other queue metadata on every frame.
            let duration = self.local.playback_duration_ms();
            let position = self.local.position_now();
            let drift = self.local.playback == Playback::Playing
                && state.playing
                && session.pending_seek.is_none()
                && position.abs_diff(position_ms) >= 350;
            if let Some(local) = self.local.track.as_ref()
                && let Some(index) = state.recording_index(&local.uri)
                && (state.index != index as i32
                    || drift
                    || duration > 0
                        && (state.duration(index) * 1000.0 - f64::from(duration)).abs() >= 1.0)
            {
                let retry = Duration::from_millis(500).saturating_sub(session.applied_at.elapsed());
                if !retry.is_zero() {
                    ctx.request_repaint_after(retry);
                    return;
                }
                if session.send_at(state.revision, json!({"action":"output-state","id":state.queue[index].id,"index":index,
                    "position":f64::from(self.local.position_now())/1000.0,"playing":self.local.playback==Playback::Playing,
                    "duration":f64::from(duration)/1000.0})) {
                    session.applied_at = Instant::now();
                }
            }
            return;
        }
        if !output || state.index < 0 {
            if was_output || state.index >= 0 && (first || self.local.playback == Playback::Playing)
            {
                self.backend.player(PlayerCommand::SetPlaying(false));
            }
            let queue_changed = session.applied.as_ref().is_none_or(|old| {
                old.queue_version != state.queue_version
                    || old.index != state.index
                    || old.order != state.order
            });
            session.applied = Some(state);
            if queue_changed {
                self.refresh_queue(false);
            }
            return;
        }
        let queue_changed = session.applied.as_ref().is_none_or(|old| {
            old.queue_version != state.queue_version
                || old.index != state.index
                || old.order != state.order
        });
        let repeat = if state.repeat {
            RepeatMode::Context
        } else {
            RepeatMode::Off
        };
        let adopted_local_playback = !was_output
            && session
                .seeded_empty_revision
                .and_then(|revision| revision.checked_add(1))
                == Some(state.revision);
        let force_load = first || (!was_output && !adopted_local_playback);
        let load = if queue_changed || force_load {
            let order = state
                .order
                .clone()
                .unwrap_or_else(|| (0..state.queue.len()).collect());
            let Some(index) = order
                .iter()
                .position(|index| *index == state.index as usize)
            else {
                return;
            };
            let Some(tracks) = order
                .iter()
                .map(|index| state.queue.get(*index)?.playback())
                .collect::<Option<Vec<_>>>()
            else {
                return;
            };
            let changed = self.local.queue_index != index
                || self
                    .local
                    .queue_tracks
                    .iter()
                    .map(|track| &track.uri)
                    .ne(tracks.iter().map(|track| &track.uri));
            (force_load || changed).then_some((tracks, index))
        } else {
            None
        };
        if let Some((tracks, index)) = load {
            self.backend.player(PlayerCommand::Load(LoadSpec {
                play: state.playing,
                autoplay: true,
                position_ms,
                uris: tracks.iter().map(|track| track.uri.clone()).collect(),
                offset_index: Some(index as u32),
                track: Some(tracks[index].clone()),
                queue_tracks: tracks,
                shuffle: Some(false),
                repeat: Some(repeat),
                ..Default::default()
            }));
        } else {
            if session
                .applied
                .as_ref()
                .is_some_and(|old| old.seek_version != state.seek_version)
            {
                self.pending_local_position = Some((position_ms, Instant::now()));
                self.backend.player(PlayerCommand::Seek(position_ms));
            }
            if session
                .applied
                .as_ref()
                .is_none_or(|old| old.playing != state.playing)
            {
                log::info!("Connect: applying confirmed playing={}", state.playing);
                self.backend
                    .player(PlayerCommand::SetPlaying(state.playing));
            }
            if self.local.repeat != repeat {
                self.backend.player(PlayerCommand::Repeat(repeat));
            }
        }
        if (first
            || !was_output
            || session
                .applied
                .as_ref()
                .is_none_or(|old| old.volume != state.volume))
            && session.pending_volume.is_none()
        {
            self.backend
                .player(PlayerCommand::Volume(percent_to_volume(state.volume)));
        }
        session.applied_at = Instant::now();
        session.applied = Some(state);
        if queue_changed {
            self.refresh_queue(false);
        }
    }

    pub(super) fn receive_addon_result(
        &mut self,
        request: u64,
        result: Result<crate::addons::Collection, String>,
    ) {
        if request != self.addons.request {
            return;
        }
        self.addons.busy = false;
        if self.addons.fetching_juice {
            self.addons.juice_result = result.as_ref().ok().cloned();
            self.addons.juice_message = result.as_ref().err().cloned();
            self.addons.fetching_juice = false;
        }
        if self.addons.fetching_soundcloud {
            self.addons.soundcloud_result = result.as_ref().ok().cloned();
            self.addons.soundcloud_message = result.as_ref().err().cloned();
            self.addons.fetching_soundcloud = false;
        }
        match result {
            Ok(collection) => {
                self.addons.message = None;
                if crate::addons::playlist_url(&collection.source).is_ok() {
                    self.save_source_collection(collection.clone());
                    self.addons.artwork_checked.remove(&collection.source);
                    self.start_source_artwork(&collection.source);
                }
                self.addons.result = Some(collection);
            }
            Err(error) => self.addons.message = Some(error),
        }
    }

    pub(super) fn apply_addon(&mut self, command: AddonCommand, ctx: &egui::Context) {
        if matches!(
            command,
            AddonCommand::Host | AddonCommand::Join(_) | AddonCommand::PairNearby(_)
        ) {
            if let AddonCommand::Join(invite) = &command
                && let Err(error) = crate::jam::parse_invite(invite)
            {
                self.addons.jam_message = Some(error.to_string());
                return;
            }
            if let Some(session) = self.device_sync.as_mut()
                && session
                    .snapshot()
                    .is_some_and(|snapshot| snapshot.state.output.as_deref() == Some(&session.id))
            {
                self.pending_device_jam = Some(command);
                session.disconnecting = Some(Instant::now());
                self.backend
                    .player(crate::player::PlayerCommand::SetPlaying(false));
                return;
            }
            self.close_device_sync();
        }
        match command {
            AddonCommand::ReloadNow => {
                self.addons
                    .reload_requested
                    .store(true, std::sync::atomic::Ordering::Release);
                self.addons.reload_notice = None;
                self.actions.push(Action::Quit);
            }
            AddonCommand::ReloadLater => self.addons.reload_notice = None,
            AddonCommand::CancelFetch => {
                self.addons.request = self.addons.request.wrapping_add(1);
                self.addons.busy = false;
                self.addons.fetching_soundcloud = false;
                self.addons.fetching_juice = false;
                self.backend.send(Command::AddonCancel);
            }
            AddonCommand::Enable(id, enabled) => {
                if id.is_visualizer() {
                    if enabled {
                        self.settings.addons.visualizer = Some(id);
                        self.settings_dirty = true;
                    }
                    return;
                }
                if self.addons.package_busy.contains(&id) {
                    return;
                }
                if enabled
                    && !self.addons.modules.contains_key(&id)
                    && !self.addons.package_pending.contains(&id)
                {
                    self.addons.package_errors.remove(&id);
                    self.addons.package_busy.insert(id);
                    self.backend.send(Command::InstallModPackage(id));
                    return;
                }
                self.settings.addons.set(id, enabled);
                if !enabled {
                    self.stop_addon(id, ctx);
                }
                self.settings_dirty = true;
            }
            AddonCommand::Uninstall(id) => {
                if id.is_visualizer() {
                    return;
                }
                if self.addons.package_busy.insert(id) {
                    self.backend.send(Command::RemoveModPackage(id));
                }
            }
            AddonCommand::FinishUninstall(id) => {
                if id.is_visualizer() {
                    return;
                }
                self.stop_addon(id, ctx);
                self.settings.addons.uninstall(id);
                self.settings.addons.ready_packages.remove(&id);
                self.addons.modules.remove(&id);
                self.addons.package_errors.remove(&id);
                self.addons.package_pending.remove(&id);
                self.settings_dirty = true;
            }
            AddonCommand::LoadJuiceCatalog => {
                let state = &mut self.addons.juice_catalog;
                if self.settings.addons.active(Id::JuiceVault) && !state.pending {
                    state.pending = true;
                    state.error = None;
                    self.backend.send(Command::LoadJuiceCatalog(state.revision));
                }
            }
            AddonCommand::Fetch(query) => {
                let id = if matches!(query, crate::addons::Request::JuiceVault(_)) {
                    Id::JuiceVault
                } else if matches!(query, crate::addons::Request::YouTube(_)) {
                    Id::YouTube
                } else {
                    Id::WaveLink
                };
                if !self.settings.addons.active(id) || self.addons.busy {
                    return;
                }
                self.addons.fetching_juice = matches!(query, crate::addons::Request::JuiceVault(_));
                if self.addons.fetching_juice {
                    self.addons.juice_result = None;
                    self.addons.juice_message = None;
                }
                self.addons.busy = true;
                self.addons.fetching_soundcloud =
                    matches!(query, crate::addons::Request::SoundCloud(_));
                if self.addons.fetching_soundcloud {
                    self.addons.soundcloud_result = None;
                    self.addons.soundcloud_message = None;
                }
                self.addons.request = self.addons.request.wrapping_add(1);
                self.addons.result = None;
                self.addons.message = None;
                self.backend.send(Command::AddonFetch {
                    request: self.addons.request,
                    query,
                });
            }
            AddonCommand::SaveCollection => {
                if let Some(collection) = self.addons.result.clone() {
                    self.save_source_collection(collection);
                }
            }
            AddonCommand::SaveSoundCloud => {
                if let Some(collection) = self.addons.soundcloud_result.clone() {
                    self.save_source_collection(collection);
                }
            }
            AddonCommand::DeleteCollection(index) => {
                if index < self.addons.collections.len() {
                    let removed = self.addons.collections.remove(index);
                    self.addons.collections_revision =
                        self.addons.collections_revision.wrapping_add(1);
                    self.save_addon_collections();
                    if self.page() == &Page::LocalCollection(removed.source) {
                        self.open(Page::Home);
                    }
                }
            }
            AddonCommand::Play { tracks, index } => {
                self.play_addon_tracks(tracks, index, 0, true);
            }
            AddonCommand::ChooseEffect { id, style } => {
                if crate::visualizers::select(&mut self.settings.addons, id, style) {
                    self.settings_dirty = true;
                }
            }
            AddonCommand::ChooseVisualizer(id) => {
                if id.is_visualizer() {
                    self.settings.addons.visualizer = Some(id);
                    self.settings_dirty = true;
                }
            }
            AddonCommand::Fullscreen => {
                if self.addons.fullscreen {
                    self.leave_addon_fullscreen(ctx);
                } else if let Some(id) = self
                    .settings
                    .addons
                    .visualizer
                    .filter(|id| id.is_visualizer())
                    .or_else(|| self.settings.addons.available_visualizers().next())
                {
                    let original_fullscreen = self
                        .lyrics_fullscreen
                        .unwrap_or_else(|| ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)));
                    self.leave_lyrics_fullscreen(ctx);
                    self.spicy.open = false;
                    self.settings.addons.visualizer = Some(id);
                    self.settings_dirty = true;
                    self.addons.was_fullscreen = original_fullscreen;
                    self.addons.fullscreen = true;
                    // Opening the visualizer changes content, never the window mode.
                }
            }
            AddonCommand::ConfigureVisual(mut config) => {
                config = config.sanitized();
                config.style = config.style.min(
                    if self.settings.addons.visualizer == Some(Id::SoundVisualizer) {
                        15
                    } else {
                        1
                    },
                );
                config.intensity = if config.intensity.is_finite() {
                    config.intensity.clamp(0.2, 3.0)
                } else {
                    1.0
                };
                config.brightness = if config.brightness.is_finite() {
                    config.brightness.clamp(0.2, 1.0)
                } else {
                    1.0
                };
                config.fps = config.fps.clamp(15, 60);
                let id = self.settings.addons.visualizer.unwrap_or(Id::Vivy);
                *self.settings.addons.visual_mut(id) = config;
                self.settings_dirty = true;
            }
            AddonCommand::CatJamScale(value) => {
                if self.settings.addons.installed.contains(&Id::CatJam) {
                    self.settings.addons.cat_jam_scale = if value.is_finite() {
                        value.clamp(0.5, 2.0)
                    } else {
                        0.9
                    };
                    self.settings_dirty = true;
                }
            }
            AddonCommand::Host => {
                if self.addons.jam.is_none() {
                    self.stop_peek(true);
                    self.addons.jam_message = None;
                    self.addons.jam = Some(crate::jam::Session::start_host());
                    self.addons.jam_monitor_open = true;
                    self.backend
                        .send(Command::JamHost(std::sync::Arc::downgrade(
                            &self.addons.jam.as_ref().unwrap().shared,
                        )));
                    self.addons.pending_sync = None;
                }
            }
            AddonCommand::PairNearby(device) => {
                if self.addons.jam.as_ref().is_some_and(|s| !s.host) {
                    self.toast("Leave the current Jam before connecting your phone.");
                } else {
                    self.apply_addon(AddonCommand::Host, ctx);
                    if let Some(session) = &self.addons.jam {
                        crate::nearby::pair(device, session.shared.clone());
                    }
                }
            }
            AddonCommand::Join(invite) => {
                if self.addons.jam.is_some() {
                    return;
                }
                match crate::jam::Session::join(&invite) {
                    Ok(session) => {
                        self.stop_peek(true);
                        self.addons.jam = Some(session);
                        self.addons.pending_sync = None;
                        self.addons.jam_message = None;
                    }
                    Err(e) => self.addons.jam_message = Some(e.to_string()),
                }
            }
            AddonCommand::Leave => {
                self.addons.jam_message = None;
                self.addons.jam = None;
                self.addons.jam_tracks.clear();
                self.addons.pending_sync = None;
            }
            AddonCommand::JamMonitor(open) => self.addons.jam_monitor_open = open,
            AddonCommand::JamDetails => {
                self.addons.jam_monitor_open = false;
                self.show_listen_together = true;
            }
            AddonCommand::JamPlayQueue { index, uri } => {
                let accepted = self
                    .addons
                    .jam
                    .as_ref()
                    .is_some_and(|session| session.play_queue(index, &uri));
                self.toast(if accepted {
                    "Starting queued song…"
                } else {
                    "Jam queue changed or the host is reconnecting. Try again."
                });
            }
        }
    }
    pub(super) fn stop_addon(&mut self, id: Id, ctx: &egui::Context) {
        if id == Id::TrackPeek {
            self.stop_peek(true);
        }
        if self.settings.addons.visualizer == Some(id) {
            self.settings.addons.visualizer = None;
            self.leave_addon_fullscreen(ctx);
        }
        if id == Id::JuiceVault {
            self.addons.juice_catalog.reset();
            self.music_accounts[1].password.0.clear();
            self.addons.juice_result = None;
            self.addons.juice_message = None;
            self.addons.fetching_juice = false;
        }
        if matches!(id, Id::YouTube | Id::WaveLink | Id::JuiceVault) {
            self.backend.send(Command::AddonCancel);
            self.addons.request = self.addons.request.wrapping_add(1);
            self.addons.busy = false;
            self.addons.fetching_soundcloud = false;
            if id == Id::WaveLink {
                self.addons.soundcloud_result = None;
                self.addons.soundcloud_message = None;
            }
            self.addons.result = None;
        }
    }
    pub(super) fn save_source_collection(&mut self, collection: crate::addons::Collection) -> bool {
        let bytes = self
            .addons
            .collections
            .iter()
            .filter(|c| c.source != collection.source)
            .chain(std::iter::once(&collection))
            .try_fold(2usize, |n, c| {
                serde_json::to_vec(c).map(|b| n.saturating_add(b.len() + 1))
            });
        if !crate::personal_library::validate(&collection)
            || bytes.is_err()
            || bytes.is_ok_and(|n| n > 20_000_000)
        {
            self.personal.message=Some("This playlist exceeds the supported metadata size. Export a backup and remove unused local copies before importing more.".into());
            return false;
        }
        if let Some(old) = self
            .addons
            .collections
            .iter_mut()
            .find(|saved| saved.source == collection.source)
        {
            *old = collection;
        } else if self.addons.collections.len() >= crate::personal_library::MAX_LISTS {
            self.addons.message = Some("Remove a saved playlist before adding another (limit: 200). Your import is still available below.".into());
            return false;
        } else {
            self.addons.collections.push(collection);
        }
        self.addons.collections_revision = self.addons.collections_revision.wrapping_add(1);
        self.save_addon_collections();
        self.addons.message = Some("Playlist saved on Home.".into());
        true
    }
    pub(super) fn save_addon_collections(&mut self) {
        if self.offline {
            return;
        }
        if let Ok(text) = serde_json::to_string(&self.addons.collections) {
            self.files.write(
                &self.dirs.state.join("library-playlists.json"),
                text,
                fastframe_file::Access::Default,
            );
        }
    }
    pub(super) fn leave_addon_fullscreen(&mut self, ctx: &egui::Context) {
        if self.addons.fullscreen {
            self.addons.fullscreen = false;
            if ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)) != self.addons.was_fullscreen
            {
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(
                    self.addons.was_fullscreen,
                ));
            }
        }
    }
    fn play_addon_tracks(
        &mut self,
        tracks: Vec<crate::player::LocalTrack>,
        index: u32,
        position_ms: u32,
        play: bool,
    ) {
        self.load_addon_tracks(tracks, index, position_ms, play, None);
    }

    /// Native source rows retain their sorted/filtered order and repeated videos.
    pub(crate) fn play_source_view(
        &mut self,
        source: &str,
        uris: &[String],
        index: u32,
        header: bool,
    ) {
        if uris.is_empty() || uris.len() > 20_000 {
            return;
        }
        let tracks = if crate::juice_catalog::section(source).is_some() {
            self.addons
                .juice_catalog
                .data
                .as_ref()
                .and_then(|index| index.ordered(uris))
        } else {
            let Some(saved) = self
                .personal
                .recommendations
                .playlist(source)
                .or_else(|| self.source_collection(source))
            else {
                return;
            };
            uris.iter()
                .map(|uri| saved.tracks.iter().find(|track| &track.uri == uri).cloned())
                .collect()
        };
        let Some(tracks) = tracks else { return };
        let index = if header && self.shuffle_wanted {
            rand::random_range(0..uris.len()) as u32
        } else {
            index
        };
        let Some(uri) = uris.get(index as usize).cloned() else {
            return;
        };
        let context = Page::LocalCollection(source.into()).encode();
        if self.load_addon_tracks(tracks, index, 0, true, Some(context.clone())) {
            self.played_row = Some(PlayedRow {
                context: context.clone(),
                view: true,
                index,
                uri,
            });
            self.assumed_context = Some(AssumedContext {
                uri: context,
                shuffle: Some(self.shuffle_wanted),
                at: Instant::now(),
            });
        } else if let Some(message) = self.addons.message.clone() {
            self.toast(message);
        }
    }

    pub(crate) fn load_addon_tracks(
        &mut self,
        tracks: Vec<crate::player::LocalTrack>,
        index: u32,
        position_ms: u32,
        play: bool,
        context: Option<String>,
    ) -> bool {
        if !self.local_ready {
            self.addons.message =
                Some("Local playback is still connecting. Try again in a moment.".into());
            return false;
        }
        let index = index as usize;
        if index >= tracks.len() || tracks.len() > 20_000 {
            return false;
        }
        if play
            && let Some(snapshot) = self
                .device_sync
                .as_ref()
                .and_then(|session| session.snapshot())
        {
            let shared = self.share_device_tracks(
                &tracks,
                index,
                self.shuffle_wanted,
                snapshot.state.revision,
            );
            if !shared {
                self.addons.message = Some("This queue cannot be shared.".into());
            }
            return shared;
        }
        if tracks.iter().any(|t| {
            !(crate::jam::Snapshot {
                track: t.clone(),
                position_ms: 0,
                playing: false,
            })
            .valid()
        }) {
            self.addons.message = Some("Unsupported source metadata.".into());
            return false;
        }
        self.supersede_play_search();
        self.queued_play = None;
        self.played_row = None;
        self.addons.active_tracks = tracks.clone();
        self.addons.active_collection = context.clone();
        self.addons.last_play_attempt = Some(Instant::now());
        self.backend.player(crate::player::PlayerCommand::Load(
            crate::player::LoadSpec {
                play,
                autoplay: true,
                position_ms,
                uris: tracks.iter().map(|t| t.uri.clone()).collect(),
                offset_index: Some(index as u32),
                track: Some(tracks[index].clone()),
                queue_tracks: tracks,
                shuffle: Some(context.is_some() && self.shuffle_wanted),
                repeat: Some(if context.is_some() {
                    self.local.repeat
                } else {
                    crate::player::RepeatMode::Off
                }),
                context_uri: context,
                ..Default::default()
            },
        ));
        true
    }
    pub(super) fn tick_addons(&mut self, ctx: &egui::Context) {
        self.tick_mod_tempo();
        if self.addons.fullscreen && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.leave_addon_fullscreen(ctx);
        }
        let notifications = self
            .addons
            .jam
            .as_ref()
            .map(|session| session.take_notifications())
            .unwrap_or_default();
        for notification in notifications {
            self.toast(notification);
        }
        let Some(session) = &self.addons.jam else {
            return;
        };
        ctx.request_repaint_after(Duration::from_millis(100));
        if session.host {
            // The relay thread reads the engine's live state. UI frames may stop
            // while this window is occluded and must never be the Jam clock.
            for track in session.take_additions() {
                if self.addons.jam_tracks.len() < 100 {
                    self.addons
                        .jam_tracks
                        .insert(track.uri.clone(), track.clone());
                }
                self.actions.push(Action::AddToQueue {
                    uri: track.uri,
                    label: track.title,
                });
            }
            return;
        }
        let received = session.take();
        if let Some(received) = received {
            self.addons.pending_sync = Some(received);
        }
        let (connected, waiting) = {
            let state = session.shared.lock().unwrap();
            (state.connected, state.host_waiting)
        };
        if connected && self.show_queue_panel {
            self.refresh_queue(false);
        }
        if !connected || waiting {
            if self.addons.pending_sync.is_some()
                && self
                    .now_playing()
                    .is_some_and(|n| n.local && n.playing && !n.loading)
            {
                self.backend.player(crate::player::PlayerCommand::Toggle);
            }
            if !connected {
                self.addons.pending_sync = None;
            }
            return;
        }
        let Some((snapshot, at)) = self.addons.pending_sync.clone() else {
            return;
        };
        if at.elapsed() > Duration::from_secs(15) {
            self.addons.pending_sync = None;
            return;
        }
        let target = if snapshot.playing {
            snapshot
                .position_ms
                .saturating_add(at.elapsed().as_millis() as u32)
        } else {
            snapshot.position_ms
        };
        let now = self.now_playing();
        if now.as_ref().is_none_or(|n| n.uri != snapshot.track.uri) {
            if self
                .addons
                .active_tracks
                .first()
                .is_none_or(|t| t.uri != snapshot.track.uri)
                || !self.local.loading
            {
                self.play_addon_tracks(vec![snapshot.track], 0, target, snapshot.playing);
            }
            return;
        }
        let now = now.unwrap();
        if snapshot.track.cover_url.is_some() && snapshot.track.cover_url != now.art_url {
            self.backend
                .player(crate::player::PlayerCommand::UpdateMetadata(
                    snapshot.track.clone(),
                ));
        }
        if now.loading {
            return;
        }
        if now.playing != snapshot.playing {
            if snapshot.playing
                && self.local.error.is_some()
                && self
                    .addons
                    .last_play_attempt
                    .is_some_and(|at| at.elapsed() < Duration::from_secs(20))
            {
                return;
            }
            self.backend.player(crate::player::PlayerCommand::Toggle);
            self.addons.last_play_attempt = Some(Instant::now());
        }
        if now.position_ms.abs_diff(target) > 350
            && self
                .addons
                .last_sync
                .is_none_or(|t| t.elapsed() > Duration::from_secs(2))
        {
            self.backend
                .player(crate::player::PlayerCommand::Seek(target));
            self.addons.last_sync = Some(Instant::now());
        }
    }
    fn tick_mod_tempo(&mut self) {
        let enabled =
            self.settings.addons.active(Id::Nyan) || self.settings.addons.active(Id::CatJam);
        let source = if enabled {
            self.local.source.as_ref().map(|s| s.youtube_id.clone())
        } else {
            None
        };
        if source == self.addons.tempo_recording {
            return;
        }
        self.backend.send(Command::AddonCancelTempo);
        self.addons.tempo_recording = source.clone();
        self.addons.tempo_bpm = None;
        self.addons.tempo_pending = false;
        let Some(recording) = source else {
            return;
        };
        if let Some(bpm) = self.addons.tempo_cache.get(&recording) {
            self.addons.tempo_bpm = *bpm;
            return;
        }
        if !(crate::addons::valid_video_id(&recording)
            || (recording.len() == 40 && recording.bytes().all(|b| b.is_ascii_hexdigit())))
        {
            return;
        }
        self.addons.tempo_pending = true;
        self.backend.send(Command::AddonTempo {
            file: self.dirs.audio_cache_dir().join(format!("{recording}.m4a")),
            recording,
        });
    }
}
