use spotifast::{
    addons::{Id, Preferences},
    backgrounds::{reactive, shade},
    spicy_lyrics::{Appearance, Background},
};
#[test]
fn backgrounds_are_bounded_and_animate() {
    for style in [
        Background::Aurora,
        Background::Fluid,
        Background::Orbit,
        Background::BeatGlow,
        Background::BeatWaves,
        Background::Shockwave,
        Background::SolarFlare,
        Background::Prism,
        Background::BassTunnel,
        Background::NeonTide,
        Background::Vortex,
    ] {
        let mut changes = 0;
        for x in 0..32 {
            let u = x as f32 / 31.;
            for y in 0..24 {
                let v = y as f32 / 23.;
                let a = shade(style, u, v, 0., 0.);
                let b = shade(style, u, v, 2., 0.9);
                assert!(a.is_finite() && (0.0..=1.0).contains(&a));
                assert!(b.is_finite() && (0.0..=1.0).contains(&b));
                changes += usize::from((a - b).abs() > 0.01);
            }
        }
        assert!(changes > 100, "{style:?} must visibly change");
        assert!(shade(style, f32::NAN, f32::INFINITY, f32::NAN, f32::INFINITY).is_finite());
    }
}
#[test]
fn only_reactive_styles_respond_to_audio() {
    for style in [
        Background::Aurora,
        Background::Fluid,
        Background::Orbit,
        Background::BeatGlow,
        Background::BeatWaves,
    ] {
        let delta = (shade(style, 0.4, 0.3, 1., 1.) - shade(style, 0.4, 0.3, 1., 0.)).abs();
        assert_eq!(delta > 0.01, reactive(style));
    }
}
#[test]
fn removed_visualizers_do_not_reset_user_preferences() {
    let prefs: Preferences = serde_json::from_str(r#"{"visualizer":"Backmusic","installed":["Backmusic","CatJam"],"enabled":["Backmusic","CatJam"],"cat_jam_scale":1.3,"backmusic":{"style":1}}"#).unwrap();
    assert_eq!(prefs.visualizer, None);
    assert_eq!(prefs.cat_jam_scale, 1.3);
    assert!(prefs.installed.contains(&Id::CatJam));
    assert_eq!(prefs.available_visualizers().count(), 2);
    for removed in [2, 3, 4, 7, 10, 11] {
        assert!(
            !spotifast::visualizers::EFFECTS
                .iter()
                .any(|effect| effect.id == Id::SoundVisualizer && effect.style == removed)
        );
    }
    assert!(
        spotifast::visualizers::EFFECTS
            .iter()
            .all(|e| !e.label.contains("Backmusic"))
    );
}
#[test]
fn background_settings_round_trip_and_old_settings_load() {
    let old: Appearance =
        serde_json::from_str(r#"{"background":"BlurredCover","font_size":42}"#).unwrap();
    assert_eq!(old.reactivity, 1.0);
    assert_eq!(old.font_size, 42.0);
    let mut appearance = old;
    appearance.background = Background::BeatWaves;
    appearance.reactivity = 1.7;
    let restored: Appearance =
        serde_json::from_str(&serde_json::to_string(&appearance).unwrap()).unwrap();
    assert_eq!(appearance, restored);
    appearance.reactivity = f32::NAN;
    appearance.normalize();
    assert_eq!(appearance.reactivity, 1.0);
}
#[test]
fn removed_background_names_migrate_without_losing_other_preferences() {
    for (old, expected) in [
        ("Solid", Background::BlurredCover),
        ("Theme", Background::BlurredCover),
        ("CoverColors", Background::AnimatedColors),
    ] {
        let value = serde_json::json!({"background": old, "font_size": 46.0, "darkness": 0.72, "custom_image": "file:///saved.png"});
        let appearance: Appearance = serde_json::from_value(value).unwrap();
        assert_eq!(appearance.background, expected);
        assert_eq!(appearance.font_size, 46.0);
        assert_eq!(appearance.darkness, 0.72);
        assert_eq!(
            appearance.custom_image.as_deref(),
            Some("file:///saved.png")
        );
        let saved = serde_json::to_value(&appearance).unwrap();
        assert_ne!(saved["background"], old);
    }
}
