//! Shared metadata helpers for local playlists and YouTube backups.
use crate::{
    api::models::{Track, pick_image},
    player::LocalTrack,
};
use std::{
    collections::BTreeMap,
    time::{SystemTime, UNIX_EPOCH},
};

pub fn valid_title(title: &str) -> bool {
    !title.trim().is_empty() && title.chars().count() <= 100 && !title.chars().any(char::is_control)
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
pub fn local_track(track: &Track) -> LocalTrack {
    let art = track
        .album
        .as_ref()
        .and_then(|a| pick_image(&a.images, 300))
        .filter(|url| crate::addons::safe_art_url(url))
        .map(str::to_owned);
    LocalTrack {
        uri: track.uri.clone(),
        title: track.name.clone(),
        name: track.name.clone(),
        artists: track.artists.clone(),
        duration_ms: track.duration_ms,
        album: track
            .album
            .as_ref()
            .map(|a| a.name.clone())
            .unwrap_or_default(),
        cover_url: art.clone(),
        art_url: art.clone(),
        art_small_url: art,
        ..Default::default()
    }
}
pub fn counts(ids: impl IntoIterator<Item = String>) -> BTreeMap<String, usize> {
    let mut result = BTreeMap::new();
    for id in ids {
        *result.entry(id).or_default() += 1;
    }
    result
}
/// High-confidence catalogue matches only. Ambiguous versions remain unmatched.
pub fn choose_recording(source: &LocalTrack, candidates: &[LocalTrack]) -> Option<LocalTrack> {
    use crate::recording_match::{Recording, Reference, verified_match};
    let norm = crate::audio_match::normalized;
    if source.duration_ms == 0 {
        return None;
    }
    let reference = Reference {
        title: source.title.clone(),
        artists: source
            .artists
            .iter()
            .map(|artist| artist.name.clone())
            .collect(),
        album: source.album.clone(),
        duration_secs: source.duration_ms.div_ceil(1000),
    };
    let mut scored: Vec<_> = candidates
        .iter()
        .filter_map(|candidate| {
            let id = candidate.uri.strip_prefix("vibefy:youtube:")?;
            if !crate::addons::valid_video_id(id) || candidate.duration_ms == 0 {
                return None;
            }
            let artists = candidate
                .artists
                .iter()
                .map(|artist| {
                    let name = norm(&artist.name);
                    name.strip_suffix(" topic").unwrap_or(&name).to_owned()
                })
                .collect();
            let recording = Recording {
                title: Some(candidate.title.clone()),
                artists: Some(artists),
                album: Some(candidate.album.clone()),
                duration: Some(f64::from(candidate.duration_ms) / 1000.0),
                ..Default::default()
            };
            let matched = verified_match(&reference, &recording)?;
            Some((matched.score, candidate))
        })
        .collect();
    scored.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    let (score, best) = scored.first()?;
    if let Some((second, other)) = scored
        .iter()
        .skip(1)
        .find(|(_, other)| other.uri != best.uri)
    {
        // The same studio recording is commonly released on an album, single
        // and compilation. Different album names alone do not make it ambiguous.
        let equivalent = best.duration_ms.abs_diff(other.duration_ms) <= 3500;
        if score - second < 10 && !equivalent {
            return None;
        }
    }
    Some((*best).clone())
}
