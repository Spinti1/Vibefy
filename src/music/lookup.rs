use crate::{
    api::models::ArtistRef,
    music::{Client, Filter, Kind, album_credit, fill_missing_album_art, valid_browse_id},
    player::LocalTrack,
};
use anyhow::{Result, ensure};
use std::collections::HashSet;

#[derive(Clone, Debug)]
pub enum Lookup {
    Artist(String),
    Album {
        id: String,
        target: Option<String>,
        credit: String,
        cover: Option<String>,
    },
}

pub enum Found {
    Artist(String),
    Search(String),
    Songs(Option<String>, Vec<LocalTrack>),
}

pub fn artist_action(id: Option<&str>, name: &str) -> crate::model::Action {
    use crate::model::Action;
    if let Some(id) = id.filter(|id| channel(id)) {
        return Action::MusicBrowse(id.into());
    }
    Action::MusicLookup(Lookup::Artist(clean(name).into()))
}

fn channel(id: &str) -> bool {
    valid_browse_id(id)
        && ["UC", "YTUC", "MPLA"]
            .iter()
            .any(|prefix| id.starts_with(prefix))
}

fn clean(name: &str) -> &str {
    name.trim()
        .strip_suffix(" - Topic")
        .unwrap_or(name.trim())
        .trim()
}

impl Client {
    pub async fn lookup(&self, request: Lookup) -> Result<Found> {
        match request {
            Lookup::Artist(name) => {
                ensure!(!name.is_empty(), "Missing artist name");
                if let Ok(page) = self.search(&name, Filter::Artists, None).await {
                    let key = name.to_lowercase();
                    let mut matches = page
                        .entries
                        .into_iter()
                        .filter(|e| {
                            matches!(e.kind, Kind::Artist | Kind::Channel)
                                && clean(&e.title).to_lowercase() == key
                        })
                        .filter_map(|e| e.browse_id)
                        .filter(|id| channel(id));
                    if let Some(id) = matches.next()
                        && matches.all(|other| other == id)
                    {
                        return Ok(Found::Artist(id));
                    }
                }
                Ok(Found::Search(name))
            }
            Lookup::Album {
                id,
                target,
                mut credit,
                mut cover,
            } => {
                let mut tracks = Vec::new();
                let mut seen = HashSet::new();
                let mut cursors = HashSet::new();
                let mut cursor = None;
                loop {
                    let mut page = self.browse_page(&id, cursor.as_deref()).await?;
                    if let Some(profile) = &page.profile {
                        if cover.is_none() {
                            cover.clone_from(&profile.image);
                        }
                        if credit.is_empty() {
                            credit = album_credit(&profile.subtitle).to_owned();
                        }
                    }
                    fill_missing_album_art(&mut page, cover.as_deref());
                    for mut t in page
                        .entries
                        .into_iter()
                        .filter(|e| e.kind == Kind::Song)
                        .filter_map(|e| e.track)
                    {
                        if !credit.is_empty() && t.artists.iter().all(|a| a.name.trim().is_empty())
                        {
                            t.artists = vec![ArtistRef {
                                name: credit.clone(),
                                ..Default::default()
                            }];
                        }
                        if crate::personal_library::valid_track(&t) && seen.insert(t.uri.clone()) {
                            tracks.push(t);
                        }
                    }
                    let Some(next) = page.continuation else { break };
                    ensure!(
                        cursors.len() < 100 && cursors.insert(next.clone()),
                        "Incomplete album. Try again."
                    );
                    cursor = Some(next);
                }
                ensure!(!tracks.is_empty(), "No playable tracks in this album");
                ensure!(
                    tracks.len() <= crate::personal_library::MAX_TRACKS,
                    "Album exceeds the playlist limit"
                );
                Ok(Found::Songs(target, tracks))
            }
        }
    }
}
