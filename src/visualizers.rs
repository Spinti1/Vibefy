//! Built-in visual effects, compiled natively and available offline.
//! SoundVisualizer geometries: CaYatur / Çağan Turgut / CaYaDev, MIT,
//! revision c3e7fc6bc3fa826e323486256268fa764a317963. Notice in assets/mods.
use crate::{
    addons::{Id, Preferences},
    mod_packages::Draw,
};
use std::f32::consts::{PI, TAU};

#[cfg(test)]
mod release_update_tests {
    use super::*;
    fn input(width: f32, height: f32) -> Vec<f32> {
        let mut input = vec![0.; 3584];
        input[2] = width;
        input[3] = height;
        input[4] = 12.;
        input[6] = 1.;
        input[12] = 1.;
        input[18] = 128.;
        input[19] = 24.;
        input[26] = 30.;
        for (i, value) in input[64..192].iter_mut().enumerate() {
            *value = (i as f32 * 0.1).sin().abs();
        }
        for (i, value) in input[256..3328].iter_mut().enumerate() {
            *value = (i as f32 * 0.1).cos().abs();
        }
        input
    }
    #[test]
    fn juice_visualizers_require_the_mod_and_react_to_audio() {
        let mut p = Preferences::default();
        p.set(Id::JuiceVault, true);
        for effect in JUICE_EFFECTS {
            assert!(select(&mut p, effect.id, effect.style));
            assert_eq!(selected(&p), effect);
            let mut a = input(900., 500.);
            a[13] = effect.style as f32;
            a[20] = 96.;
            a[22] = 1.;
            a[256..512].fill(0.65);
            let loud = render(effect.id, &a);
            assert!(loud.len() < 1500 && loud.len() >= 96);
            a[256..512].fill(0.);
            let quiet = render(effect.id, &a);
            assert!(loud.iter().zip(quiet).any(|(a, b)| a.values != b.values));
        }
        p.set(Id::JuiceVault, false);
        assert_eq!(selected(&p).style, 0);
        assert_eq!(available(&p).count(), EFFECTS.len());
    }

    #[test]
    fn builtin_visualizers_render_all_available_effects_without_mod_packages() {
        assert_eq!(EFFECTS.len(), 32);
        for (width, height) in [(1200., 760.), (320., 240.)] {
            for effect in EFFECTS {
                let mut input = input(width, height);
                input[13] = effect.style as f32;
                let commands = render(effect.id, &input);
                assert!(!commands.is_empty(), "{}", effect.label);
                assert!(commands.len() <= 4096, "{}", effect.label);
                assert!(
                    commands
                        .iter()
                        .all(|c| c.values.iter().all(|v| v.is_finite()))
                );
                input[6] = 0.;
                assert!(render(effect.id, &input).iter().all(|c| c.kind != 8));
            }
        }
    }
    #[test]
    fn studio_effects_persist_and_follow_audio() {
        for effect in &EFFECTS[8..] {
            let mut p = Preferences::default();
            assert!(select(&mut p, effect.id, effect.style));
            assert_eq!(selected(&p), *effect);
            let mut a = input(820., 460.);
            a[13] = effect.style as f32;
            a[12] = 1.;
            a[18] = 128.;
            a[64..192].fill(0.8);
            let loud = render(effect.id, &a);
            a[64..192].fill(0.);
            let quiet = render(effect.id, &a);
            assert!(
                loud.iter().zip(quiet).any(|(a, b)| a.values != b.values),
                "{}",
                effect.label
            );
        }
    }
    #[test]
    fn removed_visualizers_restore_bars_and_preserve_other_settings() {
        for style in [2, 3, 4, 7, 10, 11] {
            let mut preferences = Preferences::default();
            preferences.visualizer = Some(Id::SoundVisualizer);
            let config = preferences.visual_mut(Id::SoundVisualizer);
            config.style = style;
            config.intensity = 2.;
            preferences.migrate_builtin_visualizers();
            assert_eq!(selected(&preferences).style, 0);
            assert_eq!(preferences.visual(Id::SoundVisualizer).intensity, 2.);
            assert!(!select(&mut preferences, Id::SoundVisualizer, style));
            let mut data = input(800., 600.);
            data[13] = style as f32;
            let old = render(Id::SoundVisualizer, &data);
            data[13] = 0.;
            let bars = render(Id::SoundVisualizer, &data);
            assert_eq!(
                old.iter()
                    .map(|command| (command.kind, command.values))
                    .collect::<Vec<_>>(),
                bars.iter()
                    .map(|command| (command.kind, command.values))
                    .collect::<Vec<_>>()
            );
        }
    }
    #[test]
    fn enhanced_visualizers_keep_controls_compatible_and_finite() {
        let old: crate::addons::VisualConfig =
            serde_json::from_str(r#"{"style":1,"intensity":2.0}"#).unwrap();
        assert_eq!(old.cover_scale, 1.);
        assert!(old.artwork_colors);
        let bad = crate::addons::VisualConfig {
            intensity: f32::NAN,
            speed: f32::INFINITY,
            cover_scale: -4.,
            detail: 0,
            ..Default::default()
        }
        .sanitized();
        assert_eq!(bad.intensity, 1.);
        assert_eq!(bad.speed, 1.);
        assert_eq!(bad.cover_scale, 0.5);
        assert_eq!(bad.detail, 24);
        for effect in EFFECTS {
            for detail in [24., 64., 96.] {
                let mut data = input(320., 240.);
                data[13] = effect.style as f32;
                data[20] = detail;
                data[21] = 1.6;
                data[16] = 1.;
                let commands = render(effect.id, &data);
                assert!(commands.len() <= 4096);
                assert!(
                    commands
                        .iter()
                        .all(|c| c.values.iter().all(|v| v.is_finite()))
                );
                let cover = commands.iter().find(|c| c.kind == 7).unwrap();
                assert!(cover.values[2] <= 120.);
            }
        }
    }
    #[test]
    fn enhanced_visualizers_detail_reduces_work_and_spectrum_uses_treble() {
        let mut data = input(800., 600.);
        data[20] = 24.;
        let low = render(Id::SoundVisualizer, &data).len();
        data[20] = 96.;
        assert!(render(Id::SoundVisualizer, &data).len() > low);
        data[18] = 75.;
        data[64..192].fill(0.);
        let quiet: Vec<_> = render(Id::SoundVisualizer, &data)
            .into_iter()
            .map(|c| c.values)
            .collect();
        data[64 + 74] = 1.;
        let treble: Vec<_> = render(Id::SoundVisualizer, &data)
            .into_iter()
            .map(|c| c.values)
            .collect();
        assert_ne!(
            quiet, treble,
            "spectrum includes the highest available band"
        );
    }
    #[test]
    fn cover_and_colour_regression_all_effects_draw_one_optional_cover_inside_the_view() {
        for (width, height) in [(1200., 760.), (320., 240.), (80., 60.)] {
            for effect in EFFECTS {
                let mut input = input(width, height);
                input[13] = effect.style as f32;
                input[16] = 1.;
                let commands = render(effect.id, &input);
                let covers: Vec<_> = commands.iter().filter(|c| c.kind == 7).collect();
                assert_eq!(covers.len(), 1, "{}", effect.label);
                assert_eq!(
                    commands.last().unwrap().kind,
                    7,
                    "cover must be above the effect"
                );
                let [x, y, size, ..] = covers[0].values;
                assert_eq!(x, width / 2., "every effect uses the centered cover layout");
                assert!(size > 0. && x - size / 2. >= 0. && y - size / 2. >= 0.);
                assert!(x + size / 2. <= width && y + size / 2. <= height);
                input[16] = 0.;
                assert!(render(effect.id, &input).iter().all(|c| c.kind != 7));
            }
        }
    }
    #[test]
    fn builtin_visualizers_migrate_old_mod_settings_and_keep_optional_mods() {
        let mut p = Preferences::default();
        p.require_packages = true;
        p.set(Id::Oneko, true);
        p.visualizer = Some(Id::SoundVisualizer);
        p.visual_mut(Id::SoundVisualizer).intensity = 2.;
        for id in p.available_visualizers() {
            p.installed.insert(id);
            p.enabled.insert(id);
            p.ready_packages.insert(id);
        }
        p.migrate_builtin_visualizers();
        assert_eq!(p.visualizer, Some(Id::SoundVisualizer));
        assert_eq!(p.visual(Id::SoundVisualizer).intensity, 2.);
        assert!(p.installed.contains(&Id::Oneko));
        for effect in EFFECTS {
            assert!(p.active(effect.id));
            assert!(!p.installed.contains(&effect.id));
            assert!(
                !crate::mod_packages::catalog()
                    .iter()
                    .any(|e| e.id == effect.id)
            );
            assert!(select(&mut p, effect.id, effect.style));
            assert_eq!(selected(&p), effect);
        }
        assert_eq!(p.visual(Id::SoundVisualizer).intensity, 2.);
        let before = p.clone();
        assert!(!select(&mut p, Id::SoundVisualizer, 12));
        assert!(!select(&mut p, Id::Oneko, 0));
        assert_eq!(p, before);
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Effect {
    pub id: Id,
    pub style: u8,
    pub label: &'static str,
}
pub const EFFECTS: [Effect; 32] = [
    Effect {
        id: Id::Vivy,
        style: 0,
        label: "Vivy · Ridgeline",
    },
    Effect {
        id: Id::Vivy,
        style: 1,
        label: "Vivy · Drift",
    },
    Effect {
        id: Id::SoundVisualizer,
        style: 0,
        label: "SoundVisualizer · Bars",
    },
    Effect {
        id: Id::SoundVisualizer,
        style: 1,
        label: "SoundVisualizer · Center bars",
    },
    Effect {
        id: Id::SoundVisualizer,
        style: 5,
        label: "SoundVisualizer · Dots",
    },
    Effect {
        id: Id::SoundVisualizer,
        style: 6,
        label: "SoundVisualizer · Blocks",
    },
    Effect {
        id: Id::SoundVisualizer,
        style: 8,
        label: "SoundVisualizer · Helix",
    },
    Effect {
        id: Id::SoundVisualizer,
        style: 9,
        label: "SoundVisualizer · Strings",
    },
    Effect {
        id: Id::SoundVisualizer,
        style: 16,
        label: "Studio · Silk",
    },
    Effect {
        id: Id::SoundVisualizer,
        style: 17,
        label: "Studio · Night Sea",
    },
    Effect {
        id: Id::SoundVisualizer,
        style: 18,
        label: "Studio · Rain",
    },
    Effect {
        id: Id::SoundVisualizer,
        style: 19,
        label: "Studio · Fireflies",
    },
    Effect {
        id: Id::SoundVisualizer,
        style: 20,
        label: "Studio · Honeycomb",
    },
    Effect {
        id: Id::SoundVisualizer,
        style: 21,
        label: "Studio · Kaleidoscope",
    },
    Effect {
        id: Id::SoundVisualizer,
        style: 22,
        label: "Studio · Light Ring",
    },
    Effect {
        id: Id::SoundVisualizer,
        style: 23,
        label: "Studio · Northern Lights",
    },
    Effect {
        id: Id::SoundVisualizer,
        style: 24,
        label: "Studio · Vinyl",
    },
    Effect {
        id: Id::SoundVisualizer,
        style: 25,
        label: "Studio · Rings on water",
    },
    Effect {
        id: Id::SoundVisualizer,
        style: 26,
        label: "Studio · Galaxy",
    },
    Effect {
        id: Id::SoundVisualizer,
        style: 27,
        label: "Studio · Black hole",
    },
    Effect {
        id: Id::SoundVisualizer,
        style: 28,
        label: "Studio · Peaks",
    },
    Effect {
        id: Id::SoundVisualizer,
        style: 29,
        label: "Studio · Mountains",
    },
    Effect {
        id: Id::SoundVisualizer,
        style: 30,
        label: "Studio · Fire",
    },
    Effect {
        id: Id::SoundVisualizer,
        style: 31,
        label: "Studio · Smoke",
    },
    Effect {
        id: Id::SoundVisualizer,
        style: 32,
        label: "Studio · Tunnel",
    },
    Effect {
        id: Id::SoundVisualizer,
        style: 33,
        label: "Studio · Highway",
    },
    Effect {
        id: Id::SoundVisualizer,
        style: 34,
        label: "Studio · Ringed planet",
    },
    Effect {
        id: Id::SoundVisualizer,
        style: 35,
        label: "Studio · Lens flare",
    },
    Effect {
        id: Id::SoundVisualizer,
        style: 36,
        label: "Studio · Hologram",
    },
    Effect {
        id: Id::SoundVisualizer,
        style: 37,
        label: "Studio · Lava",
    },
    Effect {
        id: Id::SoundVisualizer,
        style: 38,
        label: "Studio · Deep water",
    },
    Effect {
        id: Id::SoundVisualizer,
        style: 39,
        label: "Studio · Neon",
    },
];
pub const JUICE_EFFECTS: [Effect; 4] = [
    Effect {
        id: Id::SoundVisualizer,
        style: 12,
        label: "JuiceVault · Mirror Bars",
    },
    Effect {
        id: Id::SoundVisualizer,
        style: 13,
        label: "JuiceVault · Neon Tide",
    },
    Effect {
        id: Id::SoundVisualizer,
        style: 14,
        label: "JuiceVault · Orbit",
    },
    Effect {
        id: Id::SoundVisualizer,
        style: 15,
        label: "JuiceVault · Skyline",
    },
];

pub fn available(p: &Preferences) -> impl Iterator<Item = Effect> {
    let extra = p.active(Id::JuiceVault);
    let (main, studio) = EFFECTS.split_at(8);
    main.iter()
        .copied()
        .chain(JUICE_EFFECTS.into_iter().filter(move |_| extra))
        .chain(studio.iter().copied())
}

pub fn selected(preferences: &Preferences) -> Effect {
    let id = preferences.visualizer.unwrap_or(Id::Vivy);
    let style = preferences.visual(id).style;
    available(preferences)
        .find(|v| v.id == id && v.style == style)
        .unwrap_or(EFFECTS[0])
}
pub fn select(preferences: &mut Preferences, id: Id, style: u8) -> bool {
    if !available(preferences).any(|v| v.id == id && v.style == style) {
        return false;
    }
    preferences.visualizer = Some(id);
    preferences.visual_mut(id).style = style;
    true
}
pub fn render(id: Id, input: &[f32]) -> Vec<Draw> {
    let mut frame = Frame {
        input,
        output: Vec::new(),
    };
    let (x, y, w, h) = (frame.n(0), frame.n(1), frame.n(2), frame.n(3));
    if w < 1. || h < 1. {
        return frame.output;
    }
    match id {
        Id::Vivy => frame.render_vivy(x, y, w, h),
        Id::SoundVisualizer => frame.render_sound(x, y, w, h),
        _ => {}
    }
    finish(frame, id, x, y, w, h)
}

pub(crate) fn foreground(id: Id, input: &[f32]) -> Vec<Draw> {
    let mut frame = Frame {
        input,
        output: Vec::new(),
    };
    if frame.n(6) > 0. {
        frame.repaint(frame.n(26));
    }
    finish(frame, id, input[0], input[1], input[2], input[3])
}

fn finish(mut frame: Frame<'_>, id: Id, x: f32, y: f32, w: f32, h: f32) -> Vec<Draw> {
    if id.is_visualizer() && frame.n(16) > 0. {
        let dim = w.min(h);
        let scale = if frame.n(21) > 0. {
            frame.n(21).clamp(0.5, 1.6)
        } else {
            1.
        };
        let offset = if matches!(frame.n(13) as u8, 12..=39) {
            0.
        } else {
            20.
        };
        let (cx, cy, size) = (x + w / 2., y + h / 2. - offset, dim * 0.22 * 1.15 * scale);
        // Append once, after the effect/particles, so the image stays visible.
        let size = size.min(dim * 0.5);
        let cx = cx.clamp(x + size / 2., x + w - size / 2.);
        let cy = cy.clamp(y + size / 2., y + h - size / 2.);
        let corner = if frame.n(13) as u8 == 24 {
            size * 0.5
        } else {
            12.
        };
        frame.draw(7, [cx, cy, size, corner, 0., 0., 0., 0.]);
    }
    frame.output
}
struct Frame<'a> {
    input: &'a [f32],
    output: Vec<Draw>,
}
impl Frame<'_> {
    fn detail(&self) -> usize {
        if self.n(20) > 0. {
            (self.n(20) as usize).clamp(24, 96)
        } else {
            64
        }
    }
    fn n(&self, i: i32) -> f32 {
        self.input
            .get(i as usize)
            .copied()
            .filter(|v| v.is_finite())
            .unwrap_or(0.)
    }
    fn draw(&mut self, kind: i32, values: [f32; 8]) {
        if self.output.len() < 4096 && values.iter().all(|v| v.is_finite()) {
            self.output.push(Draw { kind, values });
        }
    }
    fn line(&mut self, width: f32, alpha: f32) {
        self.draw(0, [width, alpha, 0., 0., 0., 0., 0., 0.]);
    }
    fn point(&mut self, x: f32, y: f32) {
        self.draw(1, [x, y, 0., 0., 0., 0., 0., 0.]);
    }
    fn end(&mut self) {
        self.draw(2, [0.; 8]);
    }
    fn repaint(&mut self, fps: f32) {
        self.draw(8, [fps, 0., 0., 0., 0., 0., 0., 0.]);
    }
    fn render_vivy(&mut self, x: f32, y: f32, w: f32, h: f32) {
        let count = (self.n(18) as i32).min(self.detail() as i32);
        let rows = self.n(19) as i32;
        for row in (0..rows.min(24)).rev() {
            let depth = row as f32 / 24.;
            let width = w * (0.9 - depth * 0.45);
            let base = y + h * (0.72 - depth * 0.52);
            self.line(if row == 0 { 2.5 } else { 1. }, 0.95 - depth * 0.7);
            for i in 0..count.min(128) {
                let drift = if self.n(13) > 0. {
                    (i as f32 * 0.15 + self.n(4) * 0.3 + depth * 4.).sin() * h * 0.05
                } else {
                    0.
                };
                self.point(
                    x + w / 2. - width / 2. + width * i as f32 / (count - 1).max(1) as f32,
                    base - self.n(256 + row * 128 + i * self.n(18) as i32 / count.max(1))
                        * self.n(12)
                        * h
                        * 0.16
                        * (1. - depth)
                        + drift,
                );
            }
            self.end();
        }
        if self.n(6) > 0. {
            self.repaint(self.n(26));
        }
    }
    fn band(&self, i: usize, count: usize) -> f32 {
        let len = (self.n(18) as usize).clamp(1, 128);
        (self.n(64 + (i * len / count.max(1)).min(len - 1) as i32) * self.n(12)).clamp(0., 1.)
    }
    fn segment(&mut self, x: f32, y: f32, xx: f32, yy: f32, width: f32, alpha: f32) {
        self.line(width, alpha);
        self.point(x, y);
        self.point(xx, yy);
        self.end();
    }
    fn dot(&mut self, x: f32, y: f32, r: f32, alpha: f32) {
        self.draw(4, [x, y, r, alpha, 0., 0., 0., 0.]);
    }
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, alpha: f32) {
        self.draw(3, [x, y, w, h, 2., alpha, -1., 0.]);
    }
    fn juice(&mut self, mode: u8, x: f32, y: f32, w: f32, h: f32) {
        let n = (self.n(20) as usize).clamp(16, 128);
        let mirror = self.n(22) > 0. && matches!(mode, 12 | 15);
        let count = if mirror { n.div_ceil(2) } else { n };
        let mut levels = [0.; 128];
        // The extension averages overlapping logarithmic ranges up to 72% of Nyquist.
        // Use the unquantized FFT, not the already clipped Winamp columns.
        let mut bin = 1;
        for (i, level) in levels[..count].iter_mut().enumerate() {
            let next = 184_f32.powf((i + 1) as f32 / count as f32) as usize;
            let end = next.max(bin + 1);
            let avg =
                (bin..=end).map(|k| self.n(256 + k as i32)).sum::<f32>() / (end - bin + 1) as f32;
            let tilt = 1. + 0.45 * (i as f32 / count as f32).powf(0.75);
            *level = (avg.clamp(0., 1.).powf(1.1) * tilt * 0.75 * self.n(12)).clamp(0., 0.88);
            bin = next;
        }
        let value = |i: usize| {
            levels[if mirror {
                (2 * i).abs_diff(n - 1) / 2
            } else {
                i
            }]
        };
        let dim = w.min(h);
        let pad = (dim * 0.04).min(28.);
        let width = w - 2. * pad;
        let slot = width / n as f32;
        let cy = y + h * 0.5;
        let floor = y + h - pad;
        match mode {
            12 | 15 => {
                let base = if mode == 12 { cy } else { floor };
                let max = base - y - pad;
                let half = (slot * 0.39 - 0.45)
                    .min((slot - 2.8) * 0.5)
                    .max(slot * 0.19);
                for i in 0..n {
                    let cx = x + pad + (i as f32 + 0.5) * slot;
                    let len = (max * value(i)).max(2.5).min(max);
                    self.draw(9, [cx, base, cx, base - len, half, 1., 0., 0.]);
                    if mode == 12 {
                        self.draw(9, [cx, base, cx, base + len, half, 0.85, 0., 0.]);
                    }
                }
            }
            13 => {
                // Quadratic spans meet at the midpoint between adjacent samples.
                let dx = width / (n - 1) as f32;
                for i in 0..n {
                    let a = value(i.saturating_sub(1));
                    let b = value(i);
                    let c = value((i + 1).min(n - 1));
                    for step in 0..8 {
                        if (i == 0 && step < 4) || (i == n - 1 && step > 4) {
                            continue;
                        }
                        let t = step as f32 / 8.;
                        let amp = b + 0.5 * ((a - b) * (1. - t).powi(2) + (c - b) * t * t);
                        let px = x + pad + dx * (i as f32 + t - 0.5);
                        self.draw(
                            10,
                            [
                                px,
                                floor - (h - 2. * pad) * amp - 2.,
                                floor,
                                h - 2. * pad,
                                0.,
                                0.,
                                0.,
                                0.,
                            ],
                        );
                    }
                }
            }
            _ => {
                let cx = x + w * 0.5;
                let square = self.n(16) > 0.;
                let half = if square {
                    dim * 0.1265 * self.n(21).clamp(0.5, 1.6)
                } else {
                    dim * 0.22
                };
                let r = (TAU * half / n as f32 * 0.28).clamp(0.65, 7.);
                let gap = (dim * 0.018).clamp(4., 12.) + r;
                for i in 0..n {
                    let (dy, dx) = (TAU * i as f32 / n as f32 - PI * 0.5).sin_cos();
                    let edge = if square {
                        half / dx.abs().max(dy.abs())
                    } else {
                        half
                    };
                    let start = edge + gap;
                    let limit = (dim * 0.49 - r) / dx.abs().max(dy.abs()) - start;
                    let end = start + (dim * 0.22 * value(i)).max(4.).min(limit.max(0.));
                    self.draw(
                        9,
                        [
                            cx + dx * start,
                            cy + dy * start,
                            cx + dx * end,
                            cy + dy * end,
                            r,
                            1.,
                            0.,
                            0.,
                        ],
                    );
                }
            }
        }
    }

    // Only the playback clock and live bands drive these scenes. No timers or particles persist.
    fn studio(&mut self, mode: u8, x: f32, y: f32, w: f32, h: f32, t: f32) {
        let n = self.detail();
        let d = w.min(h);
        let bass = (self.band(0, 24) + self.band(1, 24) + self.band(2, 24)) / 3.;
        let (cx, cy) = (x + w * 0.5, y + h * 0.5);
        match mode {
            16 | 17 => {
                for layer in 0..8 {
                    let z = layer as f32 / 7.;
                    self.line(1. + z + bass, 0.17 + 0.58 * z);
                    for i in 0..=n {
                        let f = i as f32 / n as f32;
                        let v = self.band(i.min(n - 1), n);
                        let a = f * TAU;
                        let dy = if mode == 16 {
                            0.5 + (a * 1.3 + t * 0.7 + z * 2.).sin() * (0.13 + 0.09 * bass)
                                + (a * 2.7 - t + z * 0.9).cos() * 0.06
                                + (v - 0.5) * 0.18
                        } else {
                            0.37 + 0.5 * z + (a * 1.75 - t * 0.8 - z * 3.).sin() * 0.06
                                - v * (0.14 + 0.12 * z)
                        };
                        self.point(x + f * w, y + dy * h);
                    }
                    self.end();
                }
            }
            18 | 19 => {
                for i in 0..n * 2 {
                    let v = self.band(i % n, n);
                    let f = i as f32;
                    let u = (f * 0.618034).fract();
                    let phase = (f * 0.3721 + t * (0.12 + 0.07 * (f * 0.8).cos())).fract();
                    if mode == 18 {
                        let top = y + phase * h;
                        let len = h * (0.018 + 0.12 * v);
                        self.segment(
                            x + u * w,
                            top,
                            x + u * w,
                            (top + len).min(y + h),
                            1. + v,
                            0.18 + v * 0.74,
                        );
                    } else {
                        let px = x + w * (0.06 + u * 0.88 + 0.045 * (t + f).sin());
                        let py = y + h * (1. - phase);
                        let r = (d * 0.004).max(0.9) * (0.6 + v);
                        let a = (phase * PI).sin() * (0.22 + v * 0.76);
                        self.dot(px, py, r * 3., a * 0.12);
                        self.dot(px, py, r, a);
                    }
                }
            }
            20 => {
                let r = (w / (n as f32).sqrt() / 2.).max(h / 18.);
                for col in 0..((w / (1.5 * r)) as usize + 1) {
                    for row in 0..((h / (1.733 * r)) as usize + 1) {
                        let px = x + col as f32 * r * 1.5;
                        let py = y + (row as f32 + (col % 2) as f32 * 0.5) * r * 1.733;
                        let v = self.band((col + row * 3) % 16, 16);
                        let radius = r * (0.45 + 0.47 * v);
                        self.line(1. + v * 1.7, 0.14 + v * 0.79);
                        for j in 0..=6 {
                            let a = TAU * j as f32 / 6.;
                            self.point(px + radius * a.cos(), py + radius * a.sin());
                        }
                        self.end();
                    }
                }
            }
            21 | 22 => {
                for j in 0..6 {
                    let z = j as f32 / 6.;
                    self.line(1. + bass * 2., 0.22 + z * 0.64);
                    for i in 0..=n {
                        let a = TAU * i as f32 / n as f32;
                        let v = self.band(((a * 3.).sin().abs() * 23.).round() as usize, 24);
                        let radius = if mode == 21 {
                            0.08 + z * 0.18 + (a * 6. + t * 0.55 + z).cos() * 0.065 + 0.14 * v
                        } else {
                            0.19 + z * 0.15 + bass * 0.05 + v * 0.07
                        };
                        self.point(cx + d * radius * a.cos(), cy + d * radius * a.sin());
                    }
                    self.end();
                }
            }
            24 | 25 | 32 | 34 => {
                let count = if mode == 24 { 22 } else { 10 };
                if mode == 34 {
                    self.dot(cx, cy, d * (0.15 + bass * 0.02), 0.72);
                }
                for j in 0..count {
                    let v = self.band(j, count);
                    let u = j as f32 / count as f32;
                    let (r, squash, tilt, alpha) = match mode {
                        24 => (0.12 + u * 0.32, 1., 0., 0.24 + v * 0.48),
                        25 => {
                            let p = (u + t * 0.18).fract();
                            (p * 0.65, 0.54, 0., (1. - p) * (0.4 + v * 0.6))
                        }
                        32 => {
                            let p = (u + t * 0.31).fract();
                            (0.03 + p * p * 0.71, 1., t * 0.35 + u, 0.24 + v * 0.7)
                        }
                        _ => (0.24 + u * 0.24, 0.24, -0.36, 0.15 + v * 0.76),
                    };
                    let steps = if mode == 32 { 6 } else { n.clamp(40, 120) };
                    let (s, c) = tilt.sin_cos();
                    self.line(1. + v * 2., alpha);
                    for i in 0..=steps {
                        let a = i as f32 * TAU / steps as f32;
                        let dx = d * r * a.cos();
                        let dy = d * r * a.sin() * squash;
                        self.point(cx + c * dx - s * dy, cy + s * dx + c * dy);
                    }
                    self.end();
                }
                if mode == 24 {
                    self.dot(cx, cy, d * 0.095, 0.78);
                    self.dot(
                        cx + d * 0.37 * t.cos(),
                        cy + d * 0.37 * t.sin(),
                        d * 0.012,
                        0.9,
                    );
                }
            }
            26 | 27 | 30 | 31 | 37 => {
                for i in 0..n * 3 {
                    let v = self.band(i % n, n);
                    let k = i as f32;
                    let u = (k * 0.618034).fract();
                    let p = (k * 0.371 + t * (0.11 + u * 0.21)).fract();
                    let (px, py, r, a) = match mode {
                        26 | 27 => {
                            let radial = if mode == 27 { 1. - p } else { u };
                            let a =
                                radial * 5. + (i % 4) as f32 * PI * 0.5 + t * 0.36 + 0.24 * k.sin();
                            let r = (0.08 + radial * 0.4) * (1. + bass * 0.11);
                            (
                                cx + d * r * a.cos(),
                                cy + d * r * a.sin() * if mode == 27 { 0.56 } else { 0.9 },
                                0.002 + v * 0.005,
                                0.38 + v * 0.58,
                            )
                        }
                        37 => (
                            cx + w * 0.43 * (t * 0.33 + k).sin(),
                            cy + h * 0.36 * (k * 2.7 + t * 0.51).cos(),
                            0.034 + 0.09 * v,
                            0.048,
                        ),
                        _ => {
                            let drift = if mode == 31 {
                                p * 0.14 * (t + p * 5.).sin()
                            } else {
                                0.
                            };
                            (
                                cx + w * ((u - 0.5) * (1. - p) * 0.83 + drift),
                                y + h * (1. - p * (0.55 + 0.4 * v)),
                                if mode == 31 {
                                    0.028 + p * 0.1
                                } else {
                                    0.009 + (1. - p) * 0.022
                                },
                                (1. - p) * if mode == 31 { 0.065 } else { 0.42 },
                            )
                        }
                    };
                    self.dot(px, py, (r * d).max(0.8), a);
                }
            }
            33 => {
                for j in 0..13 {
                    let f = j as f32 / 12. - 0.5;
                    self.segment(cx, cy, cx + w * f, y + h, 1. + bass * 2., 0.46);
                    let z = (j as f32 / 13. + t * 0.44).fract().powi(2);
                    self.segment(
                        cx - w * z * 0.5,
                        cy + h * z * 0.5,
                        cx + w * z * 0.5,
                        cy + h * z * 0.5,
                        1. + bass,
                        0.64,
                    );
                }
            }
            35 => {
                let px = cx + 0.32 * w * (t * 0.4).sin();
                let py = cy + 0.18 * h * (t * 0.6).cos();
                self.segment(x, py, x + w, py, 1. + bass * 3., 0.68);
                for i in 0..10 {
                    let v = self.band(i, 10);
                    let f = i as f32 / 5.;
                    self.dot(
                        px + (cx - px) * f,
                        py + (cy - py) * f,
                        d * (0.025 + 0.09 * v),
                        0.18,
                    );
                }
            }
            28 | 29 | 36 | 38 | 39 => {
                for j in 0..12 {
                    let z = j as f32 / 12.;
                    self.line(
                        if mode == 39 {
                            1. + j as f32 * 0.9
                        } else {
                            1. + bass
                        },
                        if mode == 39 {
                            0.78 / (1. + j as f32)
                        } else {
                            0.2 + z * 0.65
                        },
                    );
                    for i in 0..=n {
                        let f = i as f32 / n as f32;
                        let v = self.band(i.min(n - 1), n);
                        let a = f * TAU;
                        let dy = match mode {
                            28 => 0.8 - 0.56 * v - z * 0.16,
                            29 => {
                                0.5 + z * 0.45
                                    - 0.18 * (a * 1.6 + z * 7. + t * 0.12).sin()
                                    - 0.21 * v
                            }
                            36 => 0.14 + z * 0.76 - 0.16 * v * (a * 2. + t).sin(),
                            38 => 0.25 + z * 0.59 + 0.09 * (a * 2. - t + z * 4.).sin() + 0.12 * v,
                            _ => 0.5 + (a * 3. + t).sin() * (0.08 + v * 0.32),
                        };
                        self.point(x + f * w, y + dy * h);
                    }
                    self.end();
                }
            }
            _ => {
                for i in 0..n {
                    let f = i as f32 / n as f32;
                    let v = self.band(i, n);
                    let top = y + h * (0.33 + 0.13 * (f * TAU + t * 0.45).sin() - 0.15 * v);
                    let length = h * (0.14 + 0.24 * v + 0.09 * bass);
                    for j in 0..4 {
                        self.rect(
                            x + w * f,
                            top + j as f32 * length / 4.,
                            w / n as f32 + 0.3,
                            length / 4.,
                            (0.3 + 0.62 * v) * (1. - j as f32 * 0.24),
                        );
                    }
                }
            }
        }
    }

    fn render_sound(&mut self, x: f32, y: f32, w: f32, h: f32) {
        let mode = match self.n(13) as u8 {
            style @ (0 | 1 | 5 | 6 | 8 | 9 | 12..=39) => style,
            _ => 0,
        };
        let t = self.n(4); // Playback time freezes while paused, independent of UI repaints.
        let cy = y + h / 2.;
        match mode {
            16..=39 => self.studio(mode, x, y, w, h, t),
            12..=15 => self.juice(mode, x, y, w, h),
            0 | 1 => {
                // bars.js / centerbars.js
                let count = self.detail();
                let slot = w / count as f32;
                for i in 0..count {
                    let k = if mode == 1 {
                        (((i as f32 - (count - 1) as f32 / 2.).abs() / (count as f32 / 2.))
                            * (count - 1) as f32)
                            .round() as usize
                    } else {
                        i
                    };
                    let bh =
                        (self.band(k, count) * h * if mode == 1 { 0.44 } else { 0.80 }).max(1.);
                    self.rect(
                        x + i as f32 * slot + slot * 0.1,
                        if mode == 1 { cy - bh } else { y + h * 0.9 - bh },
                        slot * 0.8,
                        if mode == 1 { bh * 2. } else { bh },
                        0.9,
                    );
                }
            }
            5 | 6 => {
                // dots.js / blocks.js: bounded 48 x 24 grid.
                let cols = self.detail().min(64);
                let rows = (h / 30.).round().clamp(5., 24.) as usize;
                let sx = w / cols as f32;
                let sy = h * 0.84 / rows as f32;
                for i in 0..cols {
                    let lit = self.band(i, cols) * rows as f32;
                    for row in 0..rows {
                        let alpha = if (row as f32) < lit { 0.9 } else { 0.055 };
                        let px = x + (i as f32 + 0.5) * sx;
                        let py = y + h * 0.92 - (row as f32 + 0.5) * sy;
                        if mode == 5 {
                            self.dot(px, py, sx.min(sy) * 0.34, alpha);
                        } else {
                            self.rect(px - sx * 0.4, py - sy * 0.38, sx * 0.8, sy * 0.76, alpha);
                        }
                    }
                }
            }
            8 => {
                // extras.js Helix
                let count = self.detail();
                for side in 0..2 {
                    self.line(2., 0.85);
                    for i in 0..count {
                        let f = i as f32 / (count - 1) as f32;
                        let amp = h * 0.276 * (0.35 + self.band(i, count) * 0.9);
                        self.point(
                            x + f * w,
                            cy + (f * TAU * 2.4 + t * 1.1 + side as f32 * PI).sin() * amp,
                        );
                    }
                    self.end();
                }
                for i in (0..count).step_by(2) {
                    let f = i as f32 / (count - 1) as f32;
                    let v = self.band(i, count);
                    let dy = (f * TAU * 2.4 + t * 1.1).sin() * h * 0.276 * (0.35 + v * 0.9);
                    self.segment(x + f * w, cy - dy, x + f * w, cy + dy, 1., 0.25 + v * 0.6);
                }
            }
            9 => {
                // extras.js Strings
                let count = (self.detail() / 4).clamp(6, 24);
                let slot = h / (count + 1) as f32;
                for i in 0..count {
                    let v = self.band(i, count);
                    self.line(1. + v, 0.35 + v * 0.65);
                    for j in 0..=90 {
                        let f = j as f32 / 90.;
                        let dy = (f * PI * (1 + i % 3) as f32 * 2. + t * (7. + i as f32 * 1.7))
                            .sin()
                            * (f * PI).sin()
                            * slot
                            * 0.4232
                            * v;
                        self.point(x + f * w, y + slot * (i + 1) as f32 + dy);
                    }
                    self.end();
                }
            }
            _ => unreachable!(),
        }
        if self.n(6) > 0. {
            self.repaint(self.n(26));
        }
    }
}
