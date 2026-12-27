use serde_json::json;
use spotifast::{
    addons::Collection,
    music::{self, Filter, Kind},
    personal_library,
};
#[test]
fn clips_play_as_audio_and_old_recovery_is_opt_in() {
    let row = |kind: &str, id: &str| json!({"musicResponsiveListItemRenderer":{"musicVideoType":kind,"playlistItemData":{"videoId":id},"flexColumns":[{"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"text":"Song","navigationEndpoint":{"watchEndpoint":{"videoId":id}}}]}}},{"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"text":"Artist"},{"text":" • "},{"text":"3:20"}]}}}]}});
    let page = json!({"contents":[row("MUSIC_VIDEO_TYPE_OMV","abcdefghijk"),row("MUSIC_VIDEO_TYPE_UGC","bbbbbbbbbbb"),row("MUSIC_VIDEO_TYPE_ATV","ccccccccccc")]});
    for filter in [Filter::All, Filter::Songs] {
        let result = music::parse(&page, filter).unwrap();
        assert_eq!(result.entries.len(), 3);
        for e in result.entries {
            assert_eq!(e.kind, Kind::Song);
            assert!(e.track.unwrap().uri.starts_with("vibefy:youtube:"));
        }
    }
    assert!(Filter::ALL.iter().all(|f| f.label() != "Videos"));
    let format = spotifast::player::YOUTUBE_AUDIO_FORMAT;
    assert!(
        format
            .split('/')
            .all(|part| part.starts_with("ba[") && part.contains("[vcodec=none]"))
    );
    let mut list = Collection {
        title: "Recovered".into(),
        source: "https://www.youtube.com/playlist?list=PLexample".into(),
        tracks: vec![],
        image: None,
        owner: Some("Imported playlist".into()),
    };
    assert!(personal_library::legacy_recovered(&list));
    list.owner = Some("YouTube Music".into());
    assert!(!personal_library::legacy_recovered(&list));
    let settings: spotifast::settings::Settings = serde_json::from_str("{}").unwrap();
    assert!(settings.playlist_snapshot_recovery_v1);
    println!(
        "Clip audio parsing, strict audio-only formats and legacy recovery classification checks passed"
    );
}
