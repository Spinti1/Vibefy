use std::{
    io::Read,
    sync::mpsc,
    time::{Duration, Instant},
};

use serde::Deserialize;

const CATALOGUE: &str = "https://vibefy-neon.vercel.app/api/unreleased-world";

#[derive(Deserialize)]
pub struct Entry {
    #[serde(alias = "name")]
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(rename = "trackCount")]
    pub track_count: Option<u32>,
    #[serde(default)]
    pub image: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    path: String,
}

impl Entry {
    pub fn path(&self) -> Option<String> {
        let path = if self.path.is_empty() {
            let url = reqwest::Url::parse(&self.url).ok()?;
            if url.origin().ascii_serialization() != "https://www.unreleased.world"
                || !url.username().is_empty()
                || url.password().is_some()
            {
                return None;
            }
            url.path().trim_matches('/').to_owned()
        } else {
            self.path.clone()
        };
        let parts: Vec<_> = path.split('/').collect();
        (parts.len() <= 2
            && parts.iter().all(|part| {
                !part.is_empty()
                    && part.len() <= 100
                    && part
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
            }))
        .then_some(path)
    }
}

#[derive(Deserialize)]
pub struct Catalogue {
    #[serde(default)]
    pub artists: Vec<Entry>,
    pub tracks: Vec<Entry>,
    #[serde(default)]
    pub albums: Vec<Entry>,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub image: String,
}

#[derive(Default)]
pub struct State {
    pub open: bool,
    pub artists_view: bool,
    pub query: String,
    pub catalogue: Option<Catalogue>,
    pub detail: Option<Catalogue>,
    pub error: bool,
    ancestors: Vec<Catalogue>,
    loading_detail: bool,
    pending: Option<mpsc::Receiver<anyhow::Result<Catalogue>>>,
    loaded_at: Option<Instant>,
}

impl State {
    pub fn load(&mut self, ctx: &egui::Context, retry: bool) {
        if self.pending.is_some()
            || (!retry
                && self
                    .loaded_at
                    .is_some_and(|time| time.elapsed() < Duration::from_secs(300)))
        {
            return;
        }
        self.start(ctx, None);
    }

    pub fn browse(&mut self, ctx: &egui::Context, path: String) {
        if self.pending.is_none() {
            self.start(ctx, Some(path));
        }
    }

    pub fn back(&mut self) {
        self.pending = None;
        self.detail = self.ancestors.pop();
        self.error = false;
        self.query.clear();
    }

    pub fn loading(&self) -> bool {
        self.pending.is_some()
    }

    fn start(&mut self, ctx: &egui::Context, path: Option<String>) {
        let (send, receive) = mpsc::channel();
        let ctx = ctx.clone();
        self.pending = Some(receive);
        self.error = false;
        self.loading_detail = path.is_some();
        std::thread::spawn(move || {
            let _ = send.send(fetch(path.as_deref()));
            ctx.request_repaint();
        });
    }

    pub fn poll(&mut self) {
        let Some(pending) = &self.pending else { return };
        match pending.try_recv() {
            Ok(Ok(catalogue)) => {
                if self.loading_detail {
                    if let Some(previous) = self.detail.replace(catalogue) {
                        self.ancestors.push(previous);
                    }
                    self.query.clear();
                } else {
                    self.catalogue = Some(catalogue);
                    self.loaded_at = Some(Instant::now());
                }
                self.pending = None;
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Ok(Err(_)) | Err(mpsc::TryRecvError::Disconnected) => {
                self.pending = None;
                self.error = true;
            }
        }
    }
}

fn fetch(path: Option<&str>) -> anyhow::Result<Catalogue> {
    let client = reqwest::blocking::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(24))
        .build()?;
    let url = path.map_or_else(
        || CATALOGUE.to_owned(),
        |path| format!("{CATALOGUE}/{path}"),
    );
    let response = client.get(url).send()?.error_for_status()?;
    const MAX: u64 = 512 * 1024;
    let mut bytes = Vec::new();
    response.take(MAX + 1).read_to_end(&mut bytes)?;
    anyhow::ensure!(bytes.len() as u64 <= MAX, "Catalogue response is too large");
    Ok(serde_json::from_slice(&bytes)?)
}
