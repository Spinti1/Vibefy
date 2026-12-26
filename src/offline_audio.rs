//! Explicit offline copies of recordings in the authorized audio catalog.
use crate::player::LocalTrack;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    time::Duration,
};

const CONFIG: &str = "https://vibefy-neon.vercel.app/api/audio-catalog-config";
const FILE_MAX: u64 = 24 * 1024 * 1024;
const LIBRARY_MAX: u64 = 512 * 1024 * 1024;
type Index = BTreeMap<String, BTreeMap<String, Recording>>;
static WRITER: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[derive(Clone, Debug, Deserialize, Serialize)]
struct Recording {
    hash: String,
    bytes: u64,
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub source: String,
    pub title: String,
    pub total: usize,
    pub matched: usize,
    pub bytes: u64,
    origin: String,
    files: BTreeMap<String, PathBuf>,
    tracks: BTreeMap<String, Recording>,
}

pub fn directory(cache: &Path) -> PathBuf {
    cache.join("offline-audio")
}

fn hash_is_valid(hash: &str) -> bool {
    hash.len() == 64
        && hash
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

fn reference(uri: &str) -> Option<String> {
    if let Some(id) = uri
        .strip_prefix("vibefy:youtube:")
        .filter(|id| crate::addons::valid_video_id(id))
    {
        return Some(format!("youtube:{id}"));
    }
    let id = uri.strip_prefix("spotify:track:")?;
    (id.len() == 22 && id.bytes().all(|c| c.is_ascii_alphanumeric()))
        .then(|| format!("spotify:{id}"))
}

async fn index(root: &Path) -> Result<Index> {
    match tokio::fs::read(root.join("index.json")).await {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Index::new()),
        Err(error) => Err(error.into()),
    }
}

fn client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .timeout(Duration::from_secs(40))
        .redirect(reqwest::redirect::Policy::none())
        .build()?)
}

fn media(origin: &str, hash: &str) -> String {
    format!("{origin}/media/{hash}")
}

fn file_key(title: &str) -> String {
    title
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

// Only files explicitly selected by the listener. Never guess between duplicate titles.
async fn local_plan(collection: crate::addons::Collection) -> Result<Plan> {
    let selected = rfd::AsyncFileDialog::new()
        .set_title("No catalog audio · Choose your MP3s named Artist - Title or Title")
        .add_filter("MP3", &["mp3"])
        .pick_files()
        .await
        .context("Offline import cancelled")?;
    let mut keys = BTreeMap::<String, BTreeSet<String>>::new();
    for track in &collection.tracks {
        if let Some(id) = reference(&track.uri) {
            for name in [
                track.title.clone(),
                format!("{} - {}", track.artist_names(), track.title),
            ] {
                keys.entry(file_key(&name)).or_default().insert(id.clone());
            }
        }
    }
    let mut plan = Plan {
        source: collection.source,
        title: collection.title,
        total: collection.tracks.len(),
        matched: 0,
        bytes: 0,
        origin: String::new(),
        files: BTreeMap::new(),
        tracks: BTreeMap::new(),
    };
    for file in selected {
        let path = file.path();
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let Some(ids) = keys.get(&file_key(stem)).filter(|ids| ids.len() == 1) else {
            continue;
        };
        let id = ids.first().unwrap();
        if plan.tracks.contains_key(id) {
            continue;
        }
        let size = tokio::fs::metadata(path).await?.len();
        if !(1..=FILE_MAX).contains(&size) {
            continue;
        }
        let bytes = tokio::fs::read(path).await?;
        ensure!(bytes.len() as u64 == size, "File changed during import");
        let hash = format!("{:x}", Sha256::digest(&bytes));
        if plan.files.insert(hash.clone(), path.to_owned()).is_none() {
            plan.bytes += size;
        }
        ensure!(
            plan.bytes <= LIBRARY_MAX,
            "This playlist exceeds the 512 MB offline storage limit"
        );
        plan.tracks
            .insert(id.clone(), Recording { hash, bytes: size });
    }
    plan.matched = plan.tracks.len();
    ensure!(
        plan.matched > 0,
        "No matching MP3s (up to 24 MB each). Use Artist - Title.mp3 or a unique Title.mp3."
    );
    Ok(plan)
}

pub async fn estimate(collection: crate::addons::Collection) -> Result<Plan> {
    let client = client()?;
    let config = async {
        client
            .get(CONFIG)
            .timeout(Duration::from_secs(5))
            .send()
            .await?
            .error_for_status()?
            .json::<serde_json::Value>()
            .await
    }
    .await
    .unwrap_or_default();
    let Some(origin) = config["origin"].as_str().filter(|v| !v.is_empty()) else {
        return local_plan(collection).await;
    };
    let url = reqwest::Url::parse(origin)?;
    ensure!(
        url.scheme() == "https"
            && url.port().is_none()
            && url.username().is_empty()
            && url.password().is_none()
            && url.path() == "/"
            && url.query().is_none()
            && url.fragment().is_none()
            && url
                .host_str()
                .is_some_and(|host| host.ends_with(".workers.dev")),
        "Invalid audio catalog"
    );
    let sources: Vec<_> = collection
        .tracks
        .iter()
        .filter_map(|track| reference(&track.uri))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let mut found = BTreeMap::new();
    for part in sources.chunks(100) {
        let query: Vec<_> = part.iter().map(|id| ("source", id)).collect();
        let result = client
            .get(format!("{origin}/matches"))
            .query(&query)
            .send()
            .await?
            .error_for_status()?
            .json::<serde_json::Value>()
            .await?;
        let matches = result["matches"]
            .as_object()
            .context("Catalog lookup failed")?;
        for source in part {
            if let Some(hash) = matches
                .get(source)
                .and_then(|value| value.as_str())
                .filter(|hash| hash_is_valid(hash))
            {
                found.insert(source.clone(), hash.to_owned());
            }
        }
    }
    if found.is_empty() {
        return local_plan(collection).await;
    }
    let mut sizes = BTreeMap::new();
    let mut bytes = 0;
    for hash in found.values().collect::<BTreeSet<_>>() {
        let metadata = client
            .head(media(origin, hash))
            .send()
            .await?
            .error_for_status()?;
        let size: u64 = metadata
            .headers()
            .get(reqwest::header::CONTENT_LENGTH)
            .context("Unknown audio size")?
            .to_str()?
            .parse()?;
        ensure!(
            (1..=FILE_MAX).contains(&size),
            "Audio is outside the allowed size"
        );
        bytes += size;
        ensure!(
            bytes <= LIBRARY_MAX,
            "This playlist exceeds the 512 MB offline storage limit"
        );
        sizes.insert(hash, size);
    }
    let matched = collection
        .tracks
        .iter()
        .filter(|track| reference(&track.uri).is_some_and(|id| found.contains_key(&id)))
        .count();
    let tracks = found
        .iter()
        .map(|(source, hash)| {
            (
                source.clone(),
                Recording {
                    hash: hash.clone(),
                    bytes: sizes[hash],
                },
            )
        })
        .collect();
    Ok(Plan {
        source: collection.source,
        title: collection.title,
        total: collection.tracks.len(),
        matched,
        bytes,
        origin: origin.to_owned(),
        files: BTreeMap::new(),
        tracks,
    })
}

async fn write(root: &Path, index: &Index) -> Result<()> {
    let path = root.join("index.json");
    let data = serde_json::to_vec(index)?;
    tokio::task::spawn_blocking(move || fastframe_file::write(&path, data)).await??;
    Ok(())
}

pub async fn save(
    root: PathBuf,
    plan: Plan,
    progress: &(dyn Fn(String) + Send + Sync),
) -> Result<usize> {
    let _lock = WRITER.lock().await;
    tokio::fs::create_dir_all(&root).await?;
    let mut index = index(&root).await?;
    let client = client()?;
    let mut existing = 0;
    let mut entries = tokio::fs::read_dir(&root).await?;
    while let Some(entry) = entries.next_entry().await? {
        if entry.path().extension().is_some_and(|ext| ext == "mp3") {
            existing += entry.metadata().await?.len();
        }
    }
    let recordings: BTreeMap<_, _> = plan
        .tracks
        .values()
        .map(|recording| (&recording.hash, recording))
        .collect();
    let mut downloaded = Vec::new();
    let result: Result<()> = async {
        for (i, (hash, recording)) in recordings.iter().enumerate() {
            let path = root.join(format!("{hash}.mp3"));
            if tokio::fs::metadata(&path)
                .await
                .is_ok_and(|file| file.len() == recording.bytes)
            {
                continue;
            }
            ensure!(
                existing + recording.bytes <= LIBRARY_MAX,
                "Offline storage has reached 512 MB"
            );
            progress(format!("Saving offline · {}/{}", i + 1, recordings.len()));
            let bytes = if let Some(file) = plan.files.get(hash.as_str()) {
                ensure!(
                    tokio::fs::metadata(file).await?.len() == recording.bytes,
                    "Audio size changed"
                );
                tokio::fs::read(file).await?
            } else {
                let mut response = client
                    .get(media(&plan.origin, hash))
                    .send()
                    .await?
                    .error_for_status()?;
                let mut bytes = Vec::new();
                while let Some(chunk) = response.chunk().await? {
                    ensure!(
                        bytes.len() + chunk.len() <= recording.bytes as usize,
                        "Audio size changed"
                    );
                    bytes.extend_from_slice(&chunk);
                }
                bytes
            };
            ensure!(
                bytes.len() as u64 == recording.bytes
                    && format!("{:x}", Sha256::digest(&bytes)) == hash.as_str(),
                "Recording verification failed"
            );
            let target = path.clone();
            tokio::task::spawn_blocking(move || fastframe_file::write(&target, bytes)).await??;
            downloaded.push(path);
            existing += recording.bytes;
        }
        index.insert(plan.source.clone(), plan.tracks.clone());
        write(&root, &index).await
    }
    .await;
    if result.is_err() {
        for path in downloaded {
            let _ = tokio::fs::remove_file(path).await;
        }
    }
    result?;
    Ok(plan.matched)
}

pub async fn remove(root: PathBuf, source: String) -> Result<()> {
    let _lock = WRITER.lock().await;
    let mut index = index(&root).await?;
    let Some(previous) = index.remove(&source) else {
        return Ok(());
    };
    write(&root, &index).await?;
    let retained: BTreeSet<_> = index
        .values()
        .flat_map(|tracks| tracks.values().map(|track| &track.hash))
        .collect();
    for recording in previous.values() {
        if hash_is_valid(&recording.hash) && !retained.contains(&recording.hash) {
            let _ = tokio::fs::remove_file(root.join(format!("{}.mp3", recording.hash))).await;
        }
    }
    Ok(())
}

pub async fn playback(root: &Path, track: &LocalTrack) -> Option<Vec<u8>> {
    let source = reference(&track.uri)?;
    let index = index(root).await.ok()?;
    for recording in index.values().filter_map(|tracks| tracks.get(&source)) {
        if hash_is_valid(&recording.hash) && (1..=FILE_MAX).contains(&recording.bytes) {
            let path = root.join(format!("{}.mp3", recording.hash));
            if tokio::fs::metadata(&path)
                .await
                .is_ok_and(|file| file.len() == recording.bytes)
            {
                if let Ok(bytes) = tokio::fs::read(path).await {
                    return Some(bytes);
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn offline_recording_is_reused_until_its_last_playlist_is_removed() {
        let root = std::env::temp_dir().join(format!("vibefy-offline-{}", rand::random::<u64>()));
        tokio::fs::create_dir(&root).await.unwrap();
        let content = b"Offline recording fixture".to_vec();
        let hash = format!("{:x}", Sha256::digest(&content));
        tokio::fs::write(root.join(format!("{hash}.mp3")), &content)
            .await
            .unwrap();
        let tracks = BTreeMap::from([(
            "youtube:abcdefghijk".into(),
            Recording {
                hash,
                bytes: content.len() as u64,
            },
        )]);
        let expected =
            BTreeMap::from([("first".into(), tracks.clone()), ("second".into(), tracks)]);
        write(&root, &expected).await.unwrap();
        let track = LocalTrack {
            uri: "vibefy:youtube:abcdefghijk".into(),
            ..Default::default()
        };
        remove(root.clone(), "first".into()).await.unwrap();
        assert_eq!(playback(&root, &track).await, Some(content));
        remove(root.clone(), "second".into()).await.unwrap();
        assert!(playback(&root, &track).await.is_none());
        tokio::fs::remove_file(root.join("index.json"))
            .await
            .unwrap();
        tokio::fs::remove_dir(root).await.unwrap();
    }
}
