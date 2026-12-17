//! A public, read-only index. Never part of personal collections or backups.
use crate::player::LocalTrack;
use anyhow::{Result, ensure};
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub const SECTIONS: [(&str, &str); 9] = [
    ("all", "All songs"),
    ("sessions", "Sessions"),
    ("stem", "Stems"),
    ("cut", "Cut Files"),
    ("freestyle", "Freestyles"),
    ("released", "Released"),
    ("instrumental", "Instrumentals"),
    ("acapella", "Acapellas"),
    ("remaster", "Remasters"),
];

pub fn section(source: &str) -> Option<(&'static str, &'static str)> {
    let key = source.strip_prefix("juice-catalog:")?;
    SECTIONS.iter().copied().find(|&(id, _)| id == key)
}

#[derive(Default)]
pub struct State {
    pub data: Option<Catalog>,
    pub pending: bool,
    pub error: Option<String>,
    pub revision: u64,
}

impl State {
    pub fn reset(&mut self) {
        *self = Self {
            revision: self.revision.wrapping_add(1),
            ..Self::default()
        };
    }
}

pub struct Catalog {
    tracks: Vec<LocalTrack>,
    by_uri: HashMap<String, usize>,
    groups: HashMap<&'static str, Vec<usize>>,
    loaded: Instant,
}
impl Catalog {
    pub fn stale(&self) -> bool {
        self.loaded.elapsed() >= Duration::from_secs(1800)
    }

    pub fn rows(&self, key: &str) -> impl ExactSizeIterator<Item = &LocalTrack> {
        self.groups
            .get(key)
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .map(|&i| &self.tracks[i])
    }

    pub fn ordered(&self, uris: &[String]) -> Option<Vec<LocalTrack>> {
        uris.iter()
            .map(|uri| self.by_uri.get(uri).map(|&i| self.tracks[i].clone()))
            .collect()
    }

    pub(crate) fn from_response(data: &serde_json::Value) -> Result<Self> {
        let songs = data["songs"]
            .as_array()
            .ok_or_else(|| anyhow::anyhow!("Invalid JuiceVault index"))?;
        ensure!(
            songs.len() <= 20_000,
            "JuiceVault index exceeds the playlist limit"
        );
        let mut result = Self {
            tracks: Vec::with_capacity(songs.len()),
            by_uri: HashMap::with_capacity(songs.len()),
            groups: HashMap::new(),
            loaded: Instant::now(),
        };
        for row in songs {
            let Some(mut track) = crate::music_accounts::juice_song(row) else {
                continue;
            };
            track.uri.make_ascii_lowercase();
            if track.title.trim().is_empty()
                || track.title.len() > 500
                || track.duration_ms > 86_400_000
                || track.artists.iter().any(|a| a.name.len() > 300)
                || result.by_uri.contains_key(&track.uri)
            {
                continue;
            }
            let i = result.tracks.len();
            result.by_uri.insert(track.uri.clone(), i);
            result.tracks.push(track);
            for (key, _) in SECTIONS {
                let matches = match key {
                    "all" => true,
                    "sessions" => row["is_session_edit"] == true,
                    _ => row["category"] == key,
                };
                if matches {
                    result.groups.entry(key).or_default().push(i);
                }
            }
        }
        ensure!(
            !result.tracks.is_empty(),
            "JuiceVault returned no playable tracks"
        );
        Ok(result)
    }
}

pub async fn fetch(proxy: crate::settings::ProxyConfig) -> Result<Catalog> {
    let http = crate::http::Http::from_proxy(&proxy).map_err(anyhow::Error::msg)?;
    let data =
        crate::music_accounts::get(&http, "https://api.juicevault.xyz/music/list", None, &[])
            .await
            .map_err(|_| {
                anyhow::anyhow!("Could not load the public JuiceVault catalog. Try again shortly.")
            })?;
    Catalog::from_response(&data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[tokio::test]
    #[ignore = "Reads the public JuiceVault metadata index; no audio or account"]
    async fn live_catalog_covers_every_public_track() {
        let http = crate::http::Http::from_proxy(&crate::settings::ProxyConfig::Off).unwrap();
        let data =
            crate::music_accounts::get(&http, "https://api.juicevault.xyz/music/list", None, &[])
                .await
                .unwrap();
        let catalog = Catalog::from_response(&data).unwrap();
        assert_eq!(
            catalog.rows("all").len(),
            data["total"].as_u64().unwrap() as usize
        );
        for (key, title) in SECTIONS {
            let count = catalog.rows(key).len();
            assert!(count > 0, "{title} is empty");
            println!("{title}: {count}");
        }
        for track in catalog.rows("all") {
            assert!(crate::addons::direct_url(&track.uri).is_some());
            assert_eq!(track.to_playable_item().uri(), track.uri);
        }
    }

    #[test]
    fn catalog_is_shared_and_preserves_play_order() {
        let a = json!({"id":"aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa","title":"A","length":"3:30","category":"main","is_session_edit":true});
        let b = json!({"id":"bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb","title":"B","category":"stem"});
        let c =
            Catalog::from_response(&json!({"songs":[a,b,a,{"id":"invalid","title":"X"}]})).unwrap();
        assert_eq!(c.rows("all").len(), 2);
        assert_eq!(c.rows("sessions").next().unwrap().duration_ms, 210000);
        assert_eq!(c.rows("stem").next().unwrap().title, "B");
        assert_eq!(c.rows("cut").len(), 0);
        let order = c
            .ordered(&[c.tracks[1].uri.clone(), c.tracks[0].uri.clone()])
            .unwrap();
        assert_eq!(order[0].title, "B");
        assert!(c.ordered(&["bad".into()]).is_none());
        assert!(Catalog::from_response(&json!({"songs":[]})).is_err());
    }
}
