use serde_json::json;
use spotifast::{
    lyrics::Query,
    music::{self, Kind},
    spicy_lyrics::verified_more,
};
#[test]
fn channel_results_keep_identity_and_ignore_videos() {
    let page = json!({"contents":[{"videoRenderer":{"videoId":"iEtJQmv7-LY","title":{"simpleText":"Wrong"}}},{"channelRenderer":{"channelId":"UCT9IsFq2x5YE6kKDjvrcyKQ","title":{"simpleText":"Ocult Records"}}},{"channelRenderer":{"channelId":"UCmember","title":{"simpleText":"Azteca Ocult Records"}}}]});
    let mut result = music::parse_channels(&page);
    assert_eq!(result.entries.len(), 2);
    result.entries.reverse();
    music::rank_results(&mut result, "ocult records");
    assert_eq!(result.entries[0].title, "Ocult Records");
    assert_eq!(result.entries[0].kind, Kind::Channel);
    assert!(result.entries[0].track.is_none());
    assert_eq!(
        result.entries[0].browse_id.as_deref(),
        Some("YTUCT9IsFq2x5YE6kKDjvrcyKQ")
    );
}
#[test]
fn unverified_or_different_lyrics_are_not_shown() {
    let query = Query {
        title: "Song".into(),
        artist: "Artist".into(),
        album: String::new(),
        duration_ms: 200000,
    };
    let mut value = json!({"trackName":"Song","artistName":"Artist","lines":[{"words":"Lyrics"}]});
    assert!(verified_more(&value, &query).is_some());
    value["trackName"] = "Another song".into();
    assert!(verified_more(&value, &query).is_none());
    value["trackName"] = "Song".into();
    value["artistName"] = "Artist tribute".into();
    assert!(verified_more(&value, &query).is_none());
    value.as_object_mut().unwrap().remove("artistName");
    assert!(verified_more(&value, &query).is_none());
}
