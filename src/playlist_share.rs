//! Small, opt-in playlist snapshots. Owner keys remain in the OS-protected store.
use crate::{addons::Collection, personal_library::ContextData, player::recording_reference_key};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
    time::Duration,
};

mod qr;
const HOST: &str = "https://vibefy-jam.pex-am.workers.dev/shares/";
static WRITE_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
#[derive(Clone, Serialize, Deserialize)]
struct Binding {
    id: String,
    owner: String,
    fingerprint: String,
    updated: u64,
}
#[derive(Clone)]
pub struct Panel {
    pub source: String,
    pub title: String,
    pub url: String,
    pub bytes: usize,
    pub unresolved: usize,
    pub qr: Arc<image::RgbaImage>,
}
fn key(source: &str) -> String {
    format!("playlist-share-{:x}", Sha256::digest(source.as_bytes()))
}
fn payload(c: &Collection, matches: &BTreeMap<String, String>) -> Result<serde_json::Value> {
    ensure!(
        c.tracks.len() <= 4000,
        "QR sharing supports up to 4,000 songs per playlist."
    );
    let mut tracks = Vec::new();
    for t in &c.tracks {
        let id = if let Some(id) = t
            .uri
            .strip_prefix("vibefy:youtube:")
            .or_else(|| t.uri.strip_prefix("youtube:track:"))
        {
            id.to_owned()
        } else if let Some(id) = t.uri.strip_prefix("spotify:track:") {
            matches
                .get(&recording_reference_key(t))
                .filter(|video| crate::addons::valid_video_id(video))
                .cloned()
                .unwrap_or_else(|| format!("spotify:{id}"))
        } else if let Some(id) = t.uri.strip_prefix("vibefy:juicevault:") {
            format!("jv:{id}")
        } else if let Some(url) = t.uri.strip_prefix("vibefy:soundcloud:") {
            format!("scurl:{url}")
        } else if let Some(url) = crate::addons::direct_url(&t.uri) {
            let u = reqwest::Url::parse(&url)?;
            if u.host_str() == Some("youtu.be") {
                u.path().trim_start_matches('/').to_owned()
            } else if let Some((_, id)) = u.query_pairs().find(|(k, _)| k == "v") {
                id.into_owned()
            } else {
                anyhow::bail!(
                    "This playlist contains a source that cannot be shared to mobile yet."
                )
            }
        } else {
            anyhow::bail!("This playlist contains a source that cannot be shared to mobile yet.")
        };
        let title: String = t.title.chars().take(150).collect();
        let artist: String = t.artist_names().chars().take(150).collect();
        let image = t
            .cover_url
            .as_deref()
            .or(t.art_url.as_deref())
            .filter(|url| url.len() <= 600);
        tracks.push(serde_json::json!({"id":id,"title":title,"artist":artist,"duration":t.duration_ms as f64/1000.0,"image":image}));
    }
    let title: String = c.title.chars().take(100).collect();
    let mut value = serde_json::json!({"title":title,"tracks":tracks});
    if let Some(url) = c
        .image
        .as_deref()
        .filter(|url| crate::library_covers::valid(url))
    {
        value["cover"] = url.into();
    }
    if serde_json::to_vec(&value)?.len() > 2 * 1024 * 1024 {
        if let Some(rows) = value["tracks"].as_array_mut() {
            for row in rows {
                if let Some(fields) = row.as_object_mut() {
                    fields.remove("image");
                }
            }
        }
    }
    ensure!(
        serde_json::to_vec(&value)?.len() <= 2 * 1024 * 1024,
        "Playlist metadata exceeds the 2 MiB sharing limit."
    );
    Ok(value)
}

async fn shared_recordings(
    collection: &Collection,
    context: &ContextData,
    share_id: &str,
) -> (
    BTreeMap<String, String>,
    Vec<(String, crate::player::LocalTrack)>,
) {
    let path = context
        .root
        .join("phone-shares")
        .join(format!("{share_id}.json"));
    let previous: BTreeMap<String, String> = match tokio::fs::read(&path).await {
        Ok(bytes) if bytes.len() <= 384_000 => serde_json::from_slice(&bytes).unwrap_or_default(),
        _ => BTreeMap::new(),
    };
    let mut matches = BTreeMap::new();
    let mut missing = Vec::new();
    let mut seen = BTreeSet::new();
    for track in &collection.tracks {
        let Some(spotify_id) = track.uri.strip_prefix("spotify:track:") else {
            continue;
        };
        let key = recording_reference_key(track);
        let verified = context
            .recording_cache
            .as_ref()
            .and_then(|cache| cache.get_match(spotify_id))
            .filter(|found| {
                found.matches_track(track) && crate::addons::valid_video_id(&found.youtube_id)
            })
            .map(|found| found.youtube_id);
        if let Some(video) = verified.or_else(|| previous.get(&key).cloned()) {
            matches.insert(key, video);
        } else if track.has_recording_metadata()
            && track.duration_ms > 0
            && seen.insert(key.clone())
        {
            missing.push((key, track.clone()));
        }
    }
    if matches != previous {
        let _ = store_recordings(path, &matches).await;
    }
    (matches, missing)
}

async fn enrich_recordings(
    collection: Collection,
    context: ContextData,
    published: Binding,
    mut matches: BTreeMap<String, String>,
    missing: Vec<(String, crate::player::LocalTrack)>,
) -> Result<()> {
    let original_count = matches.len();
    if let Some(binary) = crate::player::find_yt_dlp_binary() {
        let mut missing = missing.into_iter();
        let mut pending = tokio::task::JoinSet::new();
        let deadline = tokio::time::Instant::now() + Duration::from_secs(25);
        loop {
            while pending.len() < 2 {
                let Some((key, track)) = missing.next() else {
                    break;
                };
                let binary = binary.clone();
                let proxy = context.proxy.clone();
                pending.spawn(async move {
                    let video = crate::player::resolve_shared_recording(&binary, &track, &proxy)
                        .await
                        .ok()
                        .flatten();
                    (key, video)
                });
            }
            let Ok(Some(result)) = tokio::time::timeout_at(deadline, pending.join_next()).await
            else {
                break;
            };
            if let Ok((key, Some(video))) = result {
                matches.insert(key, video);
            }
        }
    }
    if matches.len() == original_count {
        return Ok(());
    }
    let _guard = WRITE_LOCK.lock().await;
    let Some(mut current) = binding(&collection, &context).await? else {
        return Ok(());
    };
    // A late match must not replace an edited or revoked playlist.
    if current.id != published.id || current.fingerprint != published.fingerprint {
        return Ok(());
    }
    let path = context
        .root
        .join("phone-shares")
        .join(format!("{}.json", current.id));
    let value = payload(&collection, &matches)?;
    let bytes = serde_json::to_vec(&value)?;
    store_recordings(path, &matches).await?;
    update_snapshot(&collection, &context, &mut current, &bytes).await
}

async fn store_recordings(
    path: std::path::PathBuf,
    matches: &BTreeMap<String, String>,
) -> Result<()> {
    let bytes = serde_json::to_vec(matches)?;
    tokio::task::spawn_blocking(move || -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        fastframe_file::write_private(&path, bytes)?;
        Ok(())
    })
    .await?
}
async fn binding(c: &Collection, context: &ContextData) -> Result<Option<Binding>> {
    let bytes =
        crate::music_accounts::protected_named(&context.config, key(&c.source), None).await?;
    bytes
        .map(|b| serde_json::from_slice(&b).map_err(Into::into))
        .transpose()
}

async fn update_snapshot(
    c: &Collection,
    context: &ContextData,
    b: &mut Binding,
    bytes: &[u8],
) -> Result<()> {
    let response = context
        .http
        .client()
        .map_err(anyhow::Error::msg)?
        .put(format!("{HOST}{}", b.id))
        .bearer_auth(&b.owner)
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .body(bytes.to_vec())
        .timeout(Duration::from_secs(20))
        .send()
        .await?;
    ensure!(
        response.status().is_success(),
        "Playlist sharing could not update (HTTP {}). Your local playlist is safe.",
        response.status().as_u16()
    );
    b.fingerprint = format!("{:x}", Sha256::digest(bytes));
    b.updated = crate::playlist_tools::now();
    crate::music_accounts::protected_named(
        &context.config,
        key(&c.source),
        Some(Some(serde_json::to_vec(b)?)),
    )
    .await?;
    Ok(())
}

pub async fn publish(
    c: Collection,
    create: bool,
    revoke: bool,
    context: ContextData,
) -> Result<crate::personal_library::Output> {
    let _guard = WRITE_LOCK.lock().await;
    let existing = binding(&c, &context).await?;
    let is_new = existing.is_none();
    if revoke {
        if let Some(b) = existing {
            let response = context
                .http
                .client()
                .map_err(anyhow::Error::msg)?
                .post(format!("{HOST}{}/revoke", b.id))
                .bearer_auth(&b.owner)
                .timeout(std::time::Duration::from_secs(15))
                .send()
                .await?;
            ensure!(
                response.status().is_success(),
                "Cannot disable sharing right now. Retry shortly."
            );
            crate::music_accounts::protected_named(&context.config, key(&c.source), Some(None))
                .await?;
        }
        return Ok(crate::personal_library::Output::PhoneShared(None));
    }
    if existing.is_none() && !create {
        return Ok(crate::personal_library::Output::PhoneShared(None));
    }
    let mut b = existing.unwrap_or_else(|| {
        let owner = format!(
            "{:032x}{:032x}",
            rand::random::<u128>(),
            rand::random::<u128>()
        );
        let id = format!("{:x}", Sha256::digest(owner.as_bytes()))[..32].to_owned();
        Binding {
            id,
            owner,
            fingerprint: String::new(),
            updated: 0,
        }
    });
    ensure!(
        c.tracks.len() <= 4000,
        "QR sharing supports up to 4,000 songs per playlist."
    );
    let (matches, missing) = shared_recordings(&c, &context, &b.id).await;
    let value = payload(&c, &matches)?;
    let bytes = serde_json::to_vec(&value)?;
    let fingerprint = format!("{:x}", Sha256::digest(&bytes));
    let now = crate::playlist_tools::now();
    let changed = b.fingerprint != fingerprint;
    if is_new {
        // Save the owner key before sending, so an interrupted response cannot orphan a live link.
        crate::music_accounts::protected_named(
            &context.config,
            key(&c.source),
            Some(Some(serde_json::to_vec(&b)?)),
        )
        .await?;
    }
    if changed || now.saturating_sub(b.updated) > 7 * 86400 {
        update_snapshot(&c, &context, &mut b, &bytes).await?;
    }
    if !create {
        return Ok(crate::personal_library::Output::PhoneSynced(
            BTreeMap::from([(c.source, format!("shared:{}", b.id))]),
        ));
    }
    let url = format!("https://vibefy-neon.vercel.app/share/{}", b.id);
    let qr = Arc::new(qr::render(&url)?);
    let unresolved = value["tracks"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|track| {
            track["id"]
                .as_str()
                .is_some_and(|id| id.starts_with("spotify:"))
        })
        .count();
    let panel = Panel {
        source: c.source.clone(),
        title: c.title.clone(),
        url,
        bytes: bytes.len(),
        unresolved,
        qr,
    };
    if changed && !missing.is_empty() {
        tokio::spawn(async move {
            let _ = enrich_recordings(c, context, b, matches, missing).await;
        });
    }
    Ok(crate::personal_library::Output::PhoneShared(Some(panel)))
}
pub async fn sync(
    collections: Vec<Collection>,
    context: ContextData,
) -> Result<crate::personal_library::Output> {
    let mut failure = None;
    let mut keys = BTreeMap::new();
    for c in collections {
        let child = ContextData {
            progress: Box::new(|_| {}),
            root: context.root.clone(),
            config: context.config.clone(),
            proxy: context.proxy.clone(),
            http: context.http.clone(),
            recording_cache: context.recording_cache.clone(),
        };
        match publish(c, false, false, child).await {
            Ok(crate::personal_library::Output::PhoneSynced(entries)) => keys.extend(entries),
            Err(error) => {
                failure.get_or_insert(error);
            }
            _ => {}
        }
    }
    if let Some(error) = failure {
        return Err(error);
    }
    Ok(crate::personal_library::Output::PhoneSynced(keys))
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::LocalTrack;

    #[test]
    fn snapshot_reuses_verified_video_ids_and_preserves_unmatched_tracks() {
        let track = LocalTrack {
            uri: "spotify:track:0123456789abcdefghijkl".into(),
            title: "Song".into(),
            ..Default::default()
        };
        let collection = Collection {
            title: "Demo".into(),
            tracks: vec![track.clone()],
            ..Default::default()
        };
        let unresolved = payload(&collection, &BTreeMap::new()).unwrap();
        assert_eq!(
            unresolved["tracks"][0]["id"],
            "spotify:0123456789abcdefghijkl"
        );
        let key = recording_reference_key(&track);
        let resolved =
            payload(&collection, &BTreeMap::from([(key, "abcdefghijk".into())])).unwrap();
        assert_eq!(resolved["tracks"][0]["id"], "abcdefghijk");
        assert_eq!(resolved.as_object().unwrap().len(), 2);
        assert!(!super::key("private/source").contains("private"));
    }
}
