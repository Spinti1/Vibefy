use super::*;

pub(super) const GROUPS: [&str; 5] = ["All", "Vibefy", "YouTube", "Spotify", "JuiceVault"];
pub(super) fn group(c: &Collection) -> usize {
    if crate::personal_library::spotify_id(&c.source).is_some() {
        3
    } else if c.source.starts_with("https://api.juicevault.xyz/") {
        4
    } else if crate::addons::playlist_url(&c.source).is_ok() {
        2
    } else {
        1
    }
}
type Reply = Result<Vec<LocalTrack>, ()>;
#[derive(Default)]
pub(super) struct Panel {
    pub group: usize,
    pub query: String,
    pub results: Vec<LocalTrack>,
    pub error: bool,
    pub due: Option<Instant>,
    pub task: Option<tokio::task::JoinHandle<()>>,
    pub receive: Option<mpsc::Receiver<Reply>>,
    client: Option<crate::music::Client>,
    pub(super) last_check: Option<Instant>,
    pub(super) stamp: Option<std::time::SystemTime>,
    library: Option<mpsc::Receiver<(std::time::SystemTime, Vec<Collection>)>>,
}
impl Panel {
    pub fn edit(&mut self, c: char) {
        match c {
            '\r' => {
                if !self.query.trim().is_empty() {
                    self.due = Some(Instant::now())
                }
                return;
            }
            '\x08' => {
                self.query.pop();
            }
            _ if !c.is_control() && self.query.len() < 160 => self.query.push(c),
            _ => return,
        }
        if let Some(task) = self.task.take() {
            task.abort()
        }
        self.receive = None;
        self.results.clear();
        self.error = false;
        self.due =
            (!self.query.trim().is_empty()).then(|| Instant::now() + Duration::from_millis(420));
    }
    pub fn search(&mut self) {
        if self.due.is_some_and(|d| Instant::now() >= d) {
            self.due = None;
            if self.client.is_none() {
                self.client = crate::http::Http::from_proxy(&crate::settings::ProxyConfig::Off)
                    .ok()
                    .map(crate::music::Client::new)
            }
            let Some(client) = self.client.clone() else {
                self.error = true;
                return;
            };
            let query = self.query.trim().to_owned();
            let (tx, rx) = mpsc::channel();
            self.receive = Some(rx);
            if let Some(task) = self.task.take() {
                task.abort()
            }
            self.task = Some(tokio::spawn(async move {
                let found = client
                    .search(&query, crate::music::Filter::Songs, None)
                    .await
                    .map(|page| {
                        let mut seen = std::collections::HashSet::new();
                        page.entries
                            .into_iter()
                            .filter_map(|e| e.track)
                            .filter(|t| seen.insert(t.uri.clone()))
                            .take(40)
                            .collect()
                    })
                    .map_err(|_| ());
                let _ = tx.send(found);
            }));
        }
        if let Some(rx) = &self.receive {
            match rx.try_recv() {
                Ok(Ok(songs)) => {
                    self.results = songs;
                    self.error = false;
                }
                Err(mpsc::TryRecvError::Empty) => return,
                _ => self.error = true,
            }
            self.receive = None;
        }
    }
}
impl Tablet {
    pub(super) fn panel_tick(&mut self) {
        if let Some(bus) = &self.bus {
            bus.search_focus(self.shown && self.page == Page::Search);
            if self.shown && self.page == Page::Search {
                while let Some(c) = bus.next_char() {
                    if c == '\x1b' {
                        self.page = Page::Lists;
                        bus.search_focus(false);
                        break;
                    }
                    self.panel.edit(c);
                }
                self.panel.search();
            }
        }
        if self.memory.unlinked {
            return;
        }
        if let Some(rx) = &self.panel.library {
            match rx.try_recv() {
                Ok((stamp, mut fresh)) => {
                    self.lists.truncate(1);
                    self.lists.append(&mut fresh);
                    self.panel.stamp = Some(stamp);
                    self.panel.library = None;
                    if !lists(self).any(|_| true) {
                        self.panel.group = 0;
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => self.panel.library = None,
                _ => {}
            }
        }
        if self.panel.library.is_some()
            || self
                .panel
                .last_check
                .is_some_and(|t| t.elapsed() < Duration::from_secs(if self.shown { 3 } else { 20 }))
        {
            return;
        }
        self.panel.last_check = Some(Instant::now());
        let path = AppDirs::installed().state.join("library-playlists.json");
        let Ok(stamp) = std::fs::metadata(&path).and_then(|m| m.modified()) else {
            return;
        };
        if self.panel.stamp == Some(stamp) {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.panel.library = Some(rx);
        tokio::task::spawn_blocking(move || {
            let data = crate::addons::load_collections(&path);
            if std::fs::metadata(path).and_then(|m| m.modified()).ok() == Some(stamp) {
                let _ = tx.send((stamp, data));
            }
        });
    }
    pub(super) fn link(&mut self) {
        self.memory.unlinked = !self.memory.unlinked;
        crate::player::set_radio_library(!self.memory.unlinked);
        self.panel.library = None;
        self.panel.stamp = None;
        self.panel.last_check = None;
        self.panel.group = 0;
        if self.memory.unlinked {
            self.lists.truncate(1);
        }
        self.save();
    }
}
pub(super) fn settings(app: &Tablet, ui: &mut egui::Ui, accent: C) -> Option<Action> {
    let linked = !app.memory.unlinked;
    let mut result = None;
    text(ui, 315., 146., 330., 19., WHITE, "Radio settings");
    for (i, (name, desc, on, action)) in [
        (
            "Link Vibefy desktop",
            "Sync playlists from this PC",
            linked,
            Action::Link,
        ),
        (
            "Live radio",
            "Keep time while away",
            app.memory.live,
            Action::Select(Page::Main, 9),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 172. + i as f32 * 72.;
        let r = rect(310., y, 340., 64.);
        ui.painter().rect_filled(r, 13, TILE);
        text(ui, 324., y + 21., 260., 15., WHITE, name);
        text(ui, 324., y + 43., 260., 12., DIM, desc);
        ui.painter().rect_filled(
            rect(593., y + 20., 43., 24.),
            12,
            if on { accent } else { DIM },
        );
        ui.painter()
            .circle_filled(pos2(if on { 624. } else { 605. }, y + 32.), 9., INK);
        if ui
            .interact(r, ui.id().with(("setting", i)), egui::Sense::click())
            .clicked()
        {
            result = Some(action)
        }
    }
    text(
        ui,
        315.,
        345.,
        335.,
        13.,
        DIM,
        &format!("{} desktop playlists", app.lists.len().saturating_sub(1)),
    );
    result
}
