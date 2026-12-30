//! Continue a finished queue using personal mixes and related saved tracks.
//! Selection never initiates a search or mutates a saved playlist.
use crate::{addons::Collection, player::LocalTrack};
use std::collections::{HashMap, HashSet};

fn key(t: &LocalTrack) -> String {
    format!(
        "{}|{}",
        crate::audio_match::normalized(&t.artist_names()),
        crate::audio_match::normalized(&crate::audio_match::clean_title(&t.title))
    )
}

pub(crate) fn pick(
    queue: &[LocalTrack],
    seed: &LocalTrack,
    mixes: &[Collection],
    library: &[Collection],
) -> Vec<LocalTrack> {
    let mut ids: HashSet<&str> = queue.iter().map(|t| t.uri.as_str()).collect();
    ids.insert(&seed.uri);
    let mut heard: HashSet<_> = queue.iter().rev().take(500).map(key).collect();
    heard.insert(key(seed));
    let lead = seed.artist_names();
    let mut artists: HashSet<_> = queue
        .iter()
        .rev()
        .take(15)
        .map(LocalTrack::artist_names)
        .collect();
    artists.insert(lead.clone());
    artists.remove("");
    let mut pool = Vec::new();
    for (personal, lists) in [(true, mixes), (false, library)] {
        for list in lists {
            let related = list
                .tracks
                .iter()
                .take(512)
                .any(|t| ids.contains(t.uri.as_str()) || artists.contains(&t.artist_names()));
            for t in list.tracks.iter().take(512) {
                if ids.contains(t.uri.as_str()) || t.is_episode {
                    continue;
                }
                let artist = t.artist_names();
                let known = artists.contains(&artist);
                if !(known || related || personal) || !crate::personal_library::valid_track(t) {
                    continue;
                }
                let score = 4 * u8::from(known) + 2 * u8::from(related) + u8::from(personal);
                pool.push((score, artist, t));
                if pool.len() >= 1024 {
                    break;
                }
            }
            if pool.len() >= 1024 {
                break;
            }
        }
        if pool.len() >= 1024 {
            break;
        }
    }
    pool.sort_by_key(|(score, _, _)| std::cmp::Reverse(*score));
    let mut counts = HashMap::new();
    let mut picks = Vec::new();
    for limit in [1, 3, 12] {
        for (_, artist, t) in &pool {
            let count = counts.entry(artist).or_insert(0);
            if *count >= limit || ids.contains(t.uri.as_str()) || !heard.insert(key(t)) {
                continue;
            }
            ids.insert(t.uri.as_str());
            *count += 1;
            // A mix may win on relevance while its library duplicate has the artwork.
            let mut pick = (*t).clone();
            let art = |song: &LocalTrack| {
                [&song.cover_url, &song.art_url, &song.art_small_url]
                    .into_iter()
                    .flatten()
                    .find(|url| crate::addons::safe_art_url(url))
                    .cloned()
            };
            let image = art(t).or_else(|| {
                pool.iter().find_map(|(_, _, other)| {
                    (other.uri == pick.uri
                        || (!pick.title.is_empty()
                            && !artist.is_empty()
                            && other.artist_names() == *artist
                            && other.title.eq_ignore_ascii_case(&pick.title)))
                    .then(|| art(other))
                    .flatten()
                })
            });
            if let Some(url) = image {
                pick.cover_url = Some(url.clone());
                pick.art_small_url = Some(url.clone());
                pick.art_url = Some(url);
            }
            picks.push(pick);
            if picks.len() == 12 {
                return picks;
            }
        }
    }
    picks
}

#[test]
fn respects_queue_and_artist_affinity() {
    let make = |id: &str, artist: &str| LocalTrack {
        uri: format!("vibefy:youtube:{id}"),
        title: id.into(),
        artists: vec![crate::api::models::ArtistRef {
            name: artist.into(),
            id: None,
            uri: None,
        }],
        ..Default::default()
    };
    let seed = make("abcdefghijk", "A");
    let next = make("12345678901", "A");
    let other = make("12345678902", "B");
    let unrelated = make("12345678903", "Z");
    let collection = |tracks| Collection {
        tracks,
        ..Default::default()
    };
    let library = [
        collection(vec![unrelated]),
        collection(vec![
            seed.clone(),
            next.clone(),
            other.clone(),
            next.clone(),
        ]),
    ];
    assert_eq!(
        pick(&[], &seed, &[], &library),
        vec![next.clone(), other.clone()]
    );
    let mut saved = next.clone();
    saved.cover_url = Some("https://lh3.googleusercontent.com/album".into());
    let enriched = pick(
        &[],
        &seed,
        &[collection(vec![next.clone()])],
        &[collection(vec![saved.clone()])],
    );
    assert_eq!(enriched[0].art_url, saved.cover_url);
    assert!(pick(&[next, other], &seed, &[], &library).is_empty());
}
