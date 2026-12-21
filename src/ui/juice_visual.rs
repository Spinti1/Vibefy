//! Batch the JuiceVault spectrum into a single colored mesh behind the artwork.
use crate::{addons::VisualConfig, mod_packages::Draw};
use egui::{Color32, Mesh, Pos2, pos2, vec2};

fn palette(config: VisualConfig, art: Option<&[[u8; 3]]>) -> [Color32; 3] {
    let rgb = match config.juice_theme {
        0 => [[30, 58, 138], [59, 130, 246], [186, 230, 253]],
        2 => [[127, 29, 29], [239, 68, 68], [251, 191, 36]],
        3 => [[6, 78, 59], [16, 185, 129], [52, 211, 153]],
        4 => match art {
            Some(a) if !a.is_empty() => [a[0], a[a.len() / 2], a[a.len() - 1]],
            _ => [[124, 58, 237], [168, 85, 247], [236, 72, 153]],
        },
        _ => [[124, 58, 237], [168, 85, 247], [236, 72, 153]],
    };
    let mut colors = rgb.map(|[r, g, b]| Color32::from_rgb(r, g, b));
    if config.juice_theme == 4 {
        colors[2] = colors[2].lerp_to_gamma(Color32::WHITE, 0.45);
    }
    colors
}

// Connect two adjacent cross-sections. Coordinates run from one soft edge to the other.
fn join(mesh: &mut Mesh, stride: u32) {
    let start = mesh.vertices.len() as u32 - 2 * stride;
    for i in start..start + stride - 1 {
        mesh.add_triangle(i, i + 1, i + stride);
        mesh.add_triangle(i + 1, i + stride + 1, i + stride);
    }
}

fn bar(mesh: &mut Mesh, start: Pos2, end: Pos2, half: f32, colors: [Color32; 3], aa: f32) {
    let axis = end - start;
    let length = axis.length();
    if length <= 0.01 {
        return;
    }
    let dir = axis / length;
    let normal = vec2(-dir.y, dir.x);
    let radius = half.min(5.).min(length * 0.5);
    let fringe = aa.min(half);
    let [base, mid, tip] = colors;
    let mut first = true;
    let mut row = |at: f32, width: f32, color: Color32| {
        let p = start + dir * at;
        let edge = normal * width;
        let outer = normal * (width + fringe);
        mesh.colored_vertex(p - outer, Color32::TRANSPARENT);
        mesh.colored_vertex(p - edge, color);
        mesh.colored_vertex(p + edge, color);
        mesh.colored_vertex(p + outer, Color32::TRANSPARENT);
        if !first {
            join(mesh, 4);
        }
        first = false;
    };
    let cap = half - radius;
    row(-fringe, cap, Color32::TRANSPARENT);
    row(0., cap, base);
    row(radius * 0.076, cap + radius * 0.383, base);
    row(radius * 0.293, cap + radius * 0.707, base);
    row(radius, half, base.lerp_to_gamma(mid, 2. * radius / length));
    row(length * 0.5, half, mid);
    row(
        length - radius,
        half,
        tip.lerp_to_gamma(mid, 2. * radius / length),
    );
    row(length - radius * 0.293, cap + radius * 0.707, tip);
    row(length - radius * 0.076, cap + radius * 0.383, tip);
    row(length, cap, tip);
    row(length + fringe, cap, Color32::TRANSPARENT);
}

pub(super) fn spectrum(
    cmds: &[Draw],
    config: VisualConfig,
    art: Option<&[[u8; 3]]>,
    scale: f32,
) -> Mesh {
    let mut mesh = Mesh::default();
    let (verts, indices) = if config.style == 13 {
        (6, 30)
    } else {
        (54, 207)
    };
    mesh.vertices.reserve(cmds.len() * verts);
    mesh.indices.reserve(cmds.len() * indices);
    let primary = palette(config, art);
    let neon = [
        [
            Color32::from_rgb(139, 92, 246),
            Color32::from_rgb(168, 85, 247),
            Color32::from_rgb(236, 72, 153),
        ],
        [
            Color32::from_rgb(236, 72, 153),
            Color32::from_rgb(244, 114, 182),
            Color32::from_rgb(52, 211, 153),
        ],
        [
            Color32::from_rgb(16, 185, 129),
            Color32::from_rgb(52, 211, 153),
            Color32::from_rgb(29, 185, 84),
        ],
    ];

    let aa = 1. / scale.max(0.5);
    let mut wave = false;
    for (index, cmd) in cmds.iter().enumerate() {
        let [x, y, a, b, r, opacity, _, _] = cmd.values;
        let [dark, body, light] = if config.juice_theme == 5 {
            let i = if config.style == 12 { index / 2 } else { index };
            let t = i as f32 / config.detail.saturating_sub(1).max(1) as f32;
            let f = if config.style == 13 {
                0.5
            } else if config.mirror_center && matches!(config.style, 12 | 15) {
                1. - (2. * t - 1.).abs()
            } else {
                t
            };
            neon[if f < 0.35 {
                0
            } else if f < 0.7 {
                1
            } else {
                2
            }]
        } else {
            primary
        }
        .map(|c| c.gamma_multiply(config.brightness));

        match cmd.kind {
            9 => {
                let gradient = if config.style == 14 {
                    [body.gamma_multiply(0.65), body, light]
                } else {
                    [dark.gamma_multiply(0.24), body.gamma_multiply(0.82), light]
                };
                // Local falloff around the cap, without an offscreen blur pass.
                let tip = pos2(a, b);
                let center = mesh.vertices.len() as u32;
                let strength = ((tip - pos2(x, y)).length() / 42.).min(1.) * opacity;
                mesh.colored_vertex(tip, light.gamma_multiply(0.18 * strength));
                for k in 0..=8 {
                    let dir = egui::Vec2::angled(k as f32 * std::f32::consts::FRAC_PI_4);
                    mesh.colored_vertex(tip + dir * (r * 2.7).clamp(3., 16.), Color32::TRANSPARENT);
                    if k > 0 {
                        mesh.add_triangle(center, center + k, center + k + 1);
                    }
                }
                bar(
                    &mut mesh,
                    pos2(x, y),
                    pos2(a, b),
                    r,
                    gradient.map(|c| c.gamma_multiply(opacity)),
                    aa,
                );
            }
            10 => {
                let h = a - y;
                let height = b.max(1.);
                let top = body.lerp_to_gamma(light, ((h / height - 0.4) / 0.48).clamp(0., 1.));
                for (py, col) in [
                    (a, dark.gamma_multiply(0.18)),
                    (a - (height * 0.42).min(h * 0.8), body.gamma_multiply(0.65)),
                    (y + (h * 0.25).min(2.), top.gamma_multiply(0.88)),
                    (y, top.lerp_to_gamma(light, 0.65)),
                    (y - aa, light.gamma_multiply(0.32)),
                    (y - aa * 7., Color32::TRANSPARENT),
                ] {
                    mesh.colored_vertex(pos2(x, py), col);
                }
                if wave {
                    join(&mut mesh, 6);
                }
                wave = true;
            }
            _ => {}
        }
    }
    mesh
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{addons::Id, visualizers::render};

    fn frame(style: u8, count: usize, mirrored: bool, cover: f32, w: f32, h: f32) -> Vec<Draw> {
        let mut a = [0.; 512];
        a[2] = w;
        a[3] = h;
        a[12] = 0.95;
        a[13] = style as f32;
        a[16] = f32::from(cover > 0.);
        a[20] = count as f32;
        a[21] = cover;
        a[22] = f32::from(mirrored);
        for (i, d) in a[256..].iter_mut().enumerate() {
            let x = (i as f32 + 1.).ln();
            *d = (0.7 - 0.085 * x
                + 0.12 * (x * 6.).cos()
                + 0.12 * (x * 11.).sin()
                + 0.12 * (x * 21.).sin())
            .clamp(0., 1.);
        }
        render(Id::SoundVisualizer, &a)
    }

    #[test]
    fn juice_visual_mesh_is_bounded_and_well_formed() {
        for style in 12..=15 {
            for n in [16, 24, 63, 96, 128] {
                for (w, h) in [(320., 164.), (1440., 768.)] {
                    let cmds = frame(style, n, true, 1.6, w, h);
                    let mesh = spectrum(
                        &cmds,
                        VisualConfig {
                            style,
                            ..Default::default()
                        },
                        None,
                        1.,
                    );
                    assert!(mesh.is_valid() && !mesh.is_empty());
                    assert!(mesh.vertices.len() <= 13824);
                    assert!(mesh.vertices.iter().all(|v| v.pos.is_finite()
                        && v.pos.x >= 0.
                        && v.pos.y >= 0.
                        && v.pos.x <= w
                        && v.pos.y <= h));
                }
            }
        }
    }

    #[test]
    fn juice_visual_mirror_is_symmetric_even_at_odd_counts() {
        for count in [63, 96] {
            let bars = frame(12, count, true, 0., 640., 360.);
            for i in 0..count {
                let top = bars[2 * i].values;
                let bottom = bars[2 * i + 1].values;
                assert!((top[3] + bottom[3] - 360.).abs() < 0.001);
                assert_eq!(top[3], bars[2 * (count - i - 1)].values[3]);
            }
        }
    }
    #[test]
    fn juice_visual_rays_clear_the_actual_cover() {
        for scale in [0.5, 1.0, 1.6] {
            let cmds = frame(14, 96, false, scale, 800., 600.);
            let [cx, cy, size, ..] = cmds.iter().find(|c| c.kind == 7).unwrap().values;
            for cmd in cmds.iter().filter(|c| c.kind == 9) {
                let [x, y, _, _, r, ..] = cmd.values;
                assert!((x - cx).abs().max((y - cy).abs()) > size * 0.5 + r);
            }
        }
    }
    #[test]
    fn juice_visual_audio_tracks_frequency_and_decay() {
        let mut analyzer = crate::vis::WideAnalyser::default();
        let mut bins = Vec::new();
        let mut samples = [0.; crate::vis::WIDE_SAMPLES];
        for (i, s) in samples.iter_mut().enumerate() {
            *s = 0.1
                * (std::f32::consts::TAU * 16. * i as f32 / crate::vis::WIDE_SAMPLES as f32).sin();
        }
        let start = std::time::Instant::now();
        analyzer.step(&samples, start);
        analyzer.smooth_spectrum(&mut bins, 0.75);
        let peak = bins[16];
        assert!(peak > 0.02 && peak < 0.03 && peak > bins[32] * 10.);
        samples.fill(0.);
        analyzer.step(&samples, start + std::time::Duration::from_millis(17));
        analyzer.smooth_spectrum(&mut bins, 0.75);
        assert!((bins[16] - peak * 0.75).abs() < 0.0001);
        analyzer.smooth_spectrum(&mut bins, 0.);
        assert_eq!(bins[16], 0.);
    }
}
