#![cfg(feature = "demo")]

use spotifast::{
    addons,
    api::models::{Page as ApiPage, SearchResults, Track},
    app::{App, AppOptions},
    backend::{ApiResponse, Waker},
    model::{Action, Page, SearchCache},
    paths::AppDirs,
};
use std::time::{Duration, Instant};

fn results(name: &str) -> SearchResults {
    SearchResults {
        tracks: Some(ApiPage {
            items: vec![Track {
                name: name.into(),
                uri: format!("spotify:track:{name}"),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    }
}

#[test]
fn search_cache_expires_without_extending_lifetime_on_a_hit() {
    let mut cache = SearchCache::default();
    let now = Instant::now();
    cache.insert("Song", &results("Song"), now);
    assert!(cache.get("song", now).is_none());
    assert!(cache.get("Song", now + Duration::from_secs(119)).is_some());
    assert!(cache.get("Song", now + Duration::from_secs(120)).is_none());
}

#[test]
fn search_cache_is_bounded_and_keeps_the_recently_used_query() {
    let mut cache = SearchCache::default();
    let now = Instant::now();
    for i in 0..8 {
        cache.insert(&i.to_string(), &results(&i.to_string()), now);
    }
    assert!(cache.get("0", now).is_some());
    cache.insert("8", &results("8"), now);
    assert!(cache.get("0", now).is_some());
    assert!(cache.get("1", now).is_none());
}

fn app() -> (egui::Context, App, std::path::PathBuf) {
    let root = std::env::temp_dir().join(format!("vibefy-fast-paths-{}", rand::random::<u64>()));
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let waker = Waker::default();
    waker.attach(&ctx);
    let mut app = App::new(
        &waker,
        AppDirs {
            config: root.join("config"),
            state: root.join("state"),
            cache: root.join("cache"),
        },
        Default::default(),
        AppOptions {
            media_controls: false,
            restore_sign_in: false,
            tray: false,
            autostart: false,
        },
    );
    app.attach(&ctx);
    spotifast::demo::populate(&mut app);
    (ctx, app, root)
}

fn frame(ctx: &egui::Context, app: &mut App, width: f32) -> egui::FullOutput {
    let mut out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(width, 1000.0),
            )),
            ..Default::default()
        },
        |ui| app.frame_ui(ui),
    );
    out.textures_delta.clear();
    out
}

fn search(ctx: &egui::Context, app: &mut App, query: &str) -> u64 {
    app.actions.push(Action::Search(query.into()));
    frame(ctx, app, 1280.0);
    app.search.serial
}

#[test]
fn complete_search_is_instant_on_return_and_rejects_old_responses() {
    use spotifast::music::{Entry, Filter, Kind, Results};
    let result = |name: &str| Results {
        profile: None,
        entries: vec![Entry {
            id: name.into(),
            kind: Kind::Song,
            title: name.into(),
            subtitle: "Artist".into(),
            image: None,
            version: None,
            views: None,
            spotify_note: None,
            browse_id: None,
            track: None,
        }],
        continuation: None,
    };
    let (ctx, mut app, root) = app();
    let old = search(&ctx, &mut app, "one");
    app.demo_music_response(old, "one".into(), Filter::All, false, Ok(result("one")));
    let second = search(&ctx, &mut app, "two");
    app.demo_music_response(second, "two".into(), Filter::All, false, Ok(result("two")));
    assert_eq!(
        app.settings.search_history.first().map(String::as_str),
        Some("two")
    );
    let serial = search(&ctx, &mut app, "one");
    assert_ne!(serial, old);
    assert!(!app.search.music.loading);
    assert_eq!(app.search.music.results.entries[0].title, "one");
    app.demo_music_response(old, "one".into(), Filter::All, false, Ok(result("wrong")));
    assert_eq!(app.search.music.results.entries[0].title, "one");
    assert_eq!(
        app.settings.search_history.first().map(String::as_str),
        Some("one")
    );
    app.backend.shutdown();
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn partial_split_search_does_not_enter_the_cache() {
    let (ctx, mut app, root) = app();
    let serial = search(&ctx, &mut app, "partial");
    app.demo_api_response(ApiResponse::SearchStarted {
        query: "partial".into(),
        serial,
        split: true,
    });
    app.demo_api_response(ApiResponse::Search {
        query: "partial".into(),
        serial,
        result: Ok(results("partial")),
    });
    assert!(app.search.cache.get("partial", Instant::now()).is_none());
    app.demo_api_response(ApiResponse::SearchPlaylists {
        query: "partial".into(),
        serial,
        result: Ok(Default::default()),
    });
    assert!(app.search.cache.get("partial", Instant::now()).is_some());
    app.backend.shutdown();
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn retired_soundcloud_button_is_not_restored_by_old_preferences() {
    let (ctx, mut app, root) = app();
    app.open(Page::Home);
    app.settings.addons.installed.insert(addons::Id::WaveLink);
    app.settings.addons.enabled.insert(addons::Id::WaveLink);
    app.settings.addons.migrate_builtin_visualizers();
    for width in [760.0, 1280.0] {
        let out = frame(&ctx, &mut app, width);
        let nodes = &out.platform_output.accesskit_update.as_ref().unwrap().nodes;
        assert!(
            !nodes
                .iter()
                .any(|(_, node)| node.label() == Some("SoundCloud search"))
        );
    }
    // Old navigation and saved source metadata remain readable.
    assert_eq!(
        Page::decode(&Page::SoundCloud.encode()),
        Some(Page::SoundCloud)
    );
    app.backend.shutdown();
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn legacy_soundcloud_metadata_survives_another_import_and_mod_removal() {
    let (ctx, mut app, root) = app();
    app.addons.fetching_soundcloud = true;
    let soundcloud = addons::Collection {
        title: "SoundCloud result".into(),
        source: "scsearch20:Artist".into(),
        tracks: vec![spotifast::player::LocalTrack {
            uri: "vibefy:soundcloud:https://soundcloud.com/artist/song".into(),
            title: "Song".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    app.demo_source_response(app.addons.request, Ok(soundcloud.clone()));
    let youtube = addons::Collection {
        title: "YouTube import".into(),
        source: "https://www.youtube.com/playlist?list=PL1234567890".into(),
        tracks: vec![spotifast::player::LocalTrack {
            uri: "vibefy:youtube:abcdefghijk".into(),
            title: "Video".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    app.demo_source_response(app.addons.request, Ok(youtube));
    assert_eq!(app.addons.soundcloud_result.as_ref(), Some(&soundcloud));
    app.actions
        .push(Action::Addon(addons::Command::SaveSoundCloud));
    frame(&ctx, &mut app, 1280.0);
    assert!(app.addons.collections.iter().any(|c| c == &soundcloud));
    app.actions.push(Action::Addon(addons::Command::Uninstall(
        addons::Id::WaveLink,
    )));
    frame(&ctx, &mut app, 1280.0);
    assert!(app.addons.package_busy.contains(&addons::Id::WaveLink));
    // Simulate the asynchronous backend acknowledgement in demo mode.
    app.addons.package_busy.remove(&addons::Id::WaveLink);
    app.actions
        .push(Action::Addon(addons::Command::FinishUninstall(
            addons::Id::WaveLink,
        )));
    frame(&ctx, &mut app, 1280.0);
    assert!(app.addons.soundcloud_result.is_none());
    assert!(app.addons.collections.iter().any(|c| c == &soundcloud));
    app.backend.shutdown();
    std::fs::remove_dir_all(root).unwrap();
}
