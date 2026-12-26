//! Shared bounded-mesh backgrounds for lyrics and visualizers.
use crate::{
    app::App,
    spicy_lyrics::{Appearance, Background},
};
use egui::{Color32, Rect, pos2, vec2};
pub(super) fn paint(app: &mut App, ui: &mut egui::Ui, rect: Rect, appearance: &Appearance) {
    let mut appearance = appearance.clone();
    appearance.normalize();
    let primary = app.now_playing_tint().unwrap_or(app.palette.accent);
    let secondary = app
        .visualizer_art_palette()
        .and_then(|colors| colors.get(1))
        .map(|rgb| Color32::from_rgb(rgb[0], rgb[1], rgb[2]))
        .unwrap_or(primary.gamma_multiply(0.45));
    let solid = Color32::from_rgb(
        appearance.color[0],
        appearance.color[1],
        appearance.color[2],
    );
    ui.painter().rect_filled(rect, 0.0, solid);
    if crate::backgrounds::animated(appearance.background) {
        let reactive = crate::backgrounds::reactive(appearance.background);
        let moving = !crate::motion::reduced(ui.ctx())
            && (!reactive || app.now_playing().is_some_and(|n| n.playing && !n.loading));
        if crate::backgrounds::reactive(appearance.background) {
            let ctx = ui.ctx().clone();
            super::addon_visuals::audio(app, &ctx);
        }
        let sounding = app
            .now_playing()
            .is_some_and(|now| now.local && now.playing && !now.loading);
        let pulse = if sounding && !crate::motion::reduced(ui.ctx()) {
            (app.addons.beat.pulse * 0.94
                + app.addons.bands.iter().take(10).copied().sum::<f32>() / 10.0 * 0.22)
                * appearance.reactivity
        } else {
            0.0
        };
        let time_id = egui::Id::new("spicy-background-time");
        let delta = ui.input(|input| input.stable_dt).clamp(0.0, 0.1);
        let time = ui.ctx().data_mut(|data| {
            let previous = data.get_temp::<f32>(time_id).unwrap_or(0.0);
            let time = if moving {
                previous + delta * 0.45 * appearance.animation_speed
            } else {
                previous
            };
            data.insert_temp(time_id, time);
            time
        });
        if moving {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(
                    1.0 / f64::from(if appearance.limit_fps {
                        appearance.fps.clamp(15, 60)
                    } else {
                        60
                    }),
                ));
        }
        let mut mesh = egui::Mesh::default();
        let (cols, rows) = if reactive { (48u32, 32u32) } else { (32, 24) };
        let (low, mid, high) = colors(appearance.beat_palette, primary, secondary, time, pulse);
        mesh.vertices.reserve(((cols + 1) * (rows + 1)) as usize);
        mesh.indices.reserve((cols * rows * 6) as usize);
        for y in 0..=rows {
            for x in 0..=cols {
                let u = x as f32 / cols as f32;
                let v = y as f32 / rows as f32;
                let mix = crate::backgrounds::shade(appearance.background, u, v, time, pulse);
                mesh.colored_vertex(
                    pos2(
                        rect.left() + u * rect.width(),
                        rect.top() + v * rect.height(),
                    ),
                    if !reactive {
                        super::blend(primary, secondary, mix)
                    } else if mix < 0.58 {
                        super::blend(low, mid, mix / 0.58)
                    } else {
                        super::blend(mid, high, (mix - 0.58) / 0.42)
                    },
                );
                if x < cols && y < rows {
                    let index = y * (cols + 1) + x;
                    mesh.add_triangle(index, index + 1, index + cols + 1);
                    mesh.add_triangle(index + 1, index + cols + 2, index + cols + 1);
                }
            }
        }
        ui.painter().add(egui::Shape::mesh(mesh));
    } else if matches!(
        appearance.background,
        Background::BlurredCover | Background::CoverArt | Background::CustomImage
    ) {
        let uri = if appearance.background == Background::CustomImage {
            appearance.custom_image.clone()
        } else {
            app.now_playing()
                .and_then(|now| now.art_url.or(now.art_small))
        };
        let blur = appearance.blur;
        if let Some(texture) =
            app.lyrics_backdrop
                .texture_with_blur(ui.ctx(), app.backend.art(), uri.as_deref(), blur)
        {
            let ratio = (rect.width() / rect.height().max(1.0))
                / (texture.size_vec2().x / texture.size_vec2().y.max(1.0));
            let size = if ratio > 1.0 {
                vec2(1.0, 1.0 / ratio)
            } else {
                vec2(ratio, 1.0)
            };
            let uv = Rect::from_center_size(pos2(0.5, 0.5), size);
            ui.painter().image(texture.id(), rect, uv, Color32::WHITE);
        }
    }
    ui.painter().rect_filled(
        rect,
        0.0,
        Color32::from_black_alpha((appearance.darkness * 255.0) as u8),
    );
}

fn colors(
    index: u8,
    art: Color32,
    other: Color32,
    t: f32,
    pulse: f32,
) -> (Color32, Color32, Color32) {
    let rgb = Color32::from_rgb;
    let (a, b) = match index {
        1 => {
            let hue = (t * 0.19).rem_euclid(1.0);
            let hue_color =
                |h: f32| Color32::from(egui::ecolor::Hsva::new(h.fract(), 0.86, 1.0, 1.0));
            (hue_color(hue), hue_color(hue + 0.29))
        }
        2 => (rgb(34, 83, 246), rgb(115, 255, 255)),
        3 => (rgb(213, 19, 49), rgb(255, 182, 32)),
        4 => (rgb(240, 19, 176), rgb(13, 231, 255)),
        5 => (rgb(12, 169, 88), rgb(206, 255, 24)),
        6 => (rgb(150, 39, 231), rgb(255, 117, 60)),
        7 => (rgb(0, 81, 151), rgb(23, 255, 177)),
        8 => (rgb(64, 39, 199), rgb(250, 109, 255)),
        _ => (other, super::blend(art, Color32::WHITE, 0.22)),
    };
    (
        super::blend(rgb(5, 7, 18), a, 0.14),
        super::blend(a, b, 0.12 + 0.2 * (t * 1.6).sin().abs()),
        super::blend(b, Color32::WHITE, 0.15 * pulse.clamp(0., 1.)),
    )
}

pub(super) fn tint(app: &mut App, ctx: &egui::Context) -> Option<crate::theme::Palette> {
    let style = if app.addons.fullscreen {
        &app.settings.visualizer_background
    } else if app.spicy.open {
        &app.settings.spicy_lyrics_appearance
    } else {
        return None;
    };
    if !style.tint_interface
        || !crate::backgrounds::reactive(style.background)
        || crate::motion::reduced(ctx)
        || !app
            .now_playing()
            .is_some_and(|n| n.local && n.playing && !n.loading)
    {
        return None;
    }
    let (index, strength) = (style.beat_palette, style.reactivity);
    super::addon_visuals::audio(app, ctx);
    let time = ctx
        .data(|d| d.get_temp::<f32>(egui::Id::new("spicy-background-time")))
        .unwrap_or_default();
    let pulse = (app.addons.beat.pulse * strength).clamp(0., 1.);
    let base = app.palette;
    let (_, mid, high) = colors(
        index,
        app.now_playing_tint().unwrap_or(base.accent),
        base.accent,
        time,
        pulse,
    );
    let p = &mut app.palette;
    let ink = super::blend(mid, high, 0.38 + pulse * 0.5);
    p.panel = super::blend(base.panel, ink, 0.09 + 0.06 * pulse);
    p.window = super::blend(base.window, mid, 0.08);
    p.surface = super::blend(base.surface, ink, 0.13);
    p.outline = super::blend(base.outline, ink, 0.34);
    p.accent = super::blend(
        ink,
        if base.dark {
            Color32::WHITE
        } else {
            Color32::BLACK
        },
        0.33,
    );
    p.accent_hover = super::blend(p.accent, base.text, 0.18);
    p.on_accent = if base.dark {
        Color32::BLACK
    } else {
        Color32::WHITE
    };
    Some(base)
}
