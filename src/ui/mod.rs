//! Window layout: panels, overlays, keyboard shortcuts.

use std::sync::Arc;

mod addon_visuals;
pub mod artist;
pub mod collection;
pub(crate) mod devices;
mod dialogs;
pub mod home;
mod keys;
pub mod library;
pub(crate) mod listen_together;
mod local_library;
pub mod login;
mod lyrics;
mod mod_host;
mod mods;
pub mod music_accounts;
pub mod music_search;
pub mod new_releases;
pub(crate) mod personal_library;
pub mod player_bar;

mod juice_visual;
mod music_background;
pub mod music_light;
mod prerelease;
pub mod queue;
pub mod radio;
pub mod search;
pub mod settings;
pub mod show;
pub mod sidebar;
mod spicy_lyrics;
pub mod topbar;
mod track_peek;
mod unreleased_world;
mod update;
mod visualizer_style;
pub mod widgets;
pub mod winamp;

use egui::{Align2, Color32, Context, CornerRadius, Frame, Id, Margin, Rect, Stroke, vec2};

use crate::api::models::pick_image;
use crate::app::App;
use crate::backend::AuthStatus;
use crate::model::{Action, Loadable, Page, ToastKind};
use crate::theme::{self, Icon};

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    let ctx = &ctx;
    keys::handle(app, ctx);
    let signed_in = app.library_access();
    let connecting = matches!(app.auth, AuthStatus::Connecting | AuthStatus::Starting)
        || (app.is_connected() && app.user.is_none());
    if !signed_in {
        player_bar::end_tint_session(ctx);
        login::show(app, ui, connecting);
        update::show(app, ctx);
        toasts(app, ctx, 20.0);
        caption_buttons(ui, &app.palette, app.locale);
        fastframe_titlebar::resize(ui);
        return;
    }
    if titlebar_spans_window(cfg!(target_os = "macos"), fastframe_titlebar::enabled()) {
        fastframe_titlebar::drag(
            ui,
            Rect::from_min_size(
                ui.max_rect().min,
                vec2(
                    ui.max_rect().width(),
                    theme::top_bar_height() + theme::titlebar_inset(ui.ctx()),
                ),
            ),
        );
    }
    let mut original = music_background::tint(app, ctx);
    if app.settings.custom_theme.as_deref() == Some("Vibefy - From the song.json")
        && let Some(color) = app.now_playing_tint()
    {
        original.get_or_insert(app.palette);
        let shade = ambient_color(ui, Id::new("studio-song-hue"), color);
        app.palette.window = app.palette.window.lerp_to_gamma(shade, 0.19);
        app.palette.panel = app.palette.panel.lerp_to_gamma(shade, 0.23);
        app.palette.surface = app.palette.surface.lerp_to_gamma(shade, 0.28);
        app.palette.accent = shade.lerp_to_gamma(app.palette.text, 0.4);
    }
    if !app.addons.fullscreen && !app.spicy.open && app.lyrics_fullscreen.is_none() {
        studio_backdrop(app, ui);
    }
    player_bar::show(app, ui);
    if app.show_queue_panel && (app.addons.fullscreen || app.spicy.open) {
        queue::side_panel(app, ui);
    }
    if app.addons.fullscreen {
        if !ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)) && app.settings.sidebar_visible
        {
            sidebar::show(app, ui);
        }
        addon_visuals::fullscreen(app, ui);
    } else if app.spicy.open {
        spicy_lyrics::show(app, ui);
    } else if app.lyrics_fullscreen.is_some() {
        lyrics::fullscreen(app, ui);
    } else {
        if app.settings.sidebar_visible {
            sidebar::show(app, ui);
        }
        if app.show_queue_panel {
            queue::side_panel(app, ui);
        }
        if app.show_lyrics_panel {
            lyrics::side_panel(app, ui);
        }
        central(app, ui);
    }
    keep_room_for_panels(app, ctx);
    devices::popup(app, ctx);
    dialogs::show(app, ctx);
    personal_library::dialog(app, ctx);
    personal_library::phone_dialog(app, ctx);
    mods::reload_prompt(app, ctx);
    update::show(app, ctx);
    widgets::drag_ghost(ctx, &app.palette, app.locale);
    listen_together::host_monitor(app, ctx);
    listen_together::dialog(app, ctx);
    toasts(app, ctx, theme::PLAYER_BAR_HEIGHT + 16.0);
    caption_buttons(ui, &app.palette, app.locale);
    fastframe_titlebar::resize(ui);
    addon_visuals::overlays(app, ui);
    track_peek::show(app, ctx);
    if let Some(base) = original {
        app.palette = base;
    }
}

/// The main window's narrowest width with these panels open: their least
/// widths and the page's.
fn main_min_width(page: f32, sidebar: bool, right_panel: bool) -> f32 {
    let sidebar = if sidebar { SIDEBAR_MIN_WIDTH } else { 0.0 };
    let right = if right_panel {
        theme::SIDE_PANEL_MIN_WIDTH
    } else {
        0.0
    };
    (sidebar + right + page).max(crate::window::MAIN_MIN_SIZE[0])
}

/// The sidebar's narrowest width.
pub(crate) const SIDEBAR_MIN_WIDTH: f32 = 210.0;

/// Raise the window's minimum width while the Queue or Lyrics panel is open,
/// so even at its narrowest the page beside the panels keeps the room its
/// top bar needs (#624), and lower it again once they close. Window managers
/// that tile ignore the minimum; the panels still give way there.
///
/// Full-screen lyrics draw no sidebar or side panel (an open queue becomes a
/// column inside them), so they ask for no room for them. A screen narrower
/// than the panels' minimum, such as a portrait monitor, then holds the
/// full-screen window without a minimum wider than itself (#783).
fn keep_room_for_panels(app: &App, ctx: &Context) {
    if crate::window::fixed_size() {
        return;
    }
    let panels = app.lyrics_fullscreen.is_none() && !app.spicy.open;
    let width = main_min_width(
        topbar::least_width(ctx),
        panels && app.settings.sidebar_visible,
        panels && (app.show_queue_panel || app.show_lyrics_panel),
    )
    .round();
    let id = Id::new("main-min-width");
    let sent = ctx.data(|data| data.get_temp::<f32>(id));
    // The window starts at MAIN_MIN_SIZE, so there is nothing to send until
    // the panels need more.
    if sent.unwrap_or(crate::window::MAIN_MIN_SIZE[0]) != width {
        ctx.data_mut(|data| data.insert_temp(id, width));
        ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(vec2(
            width,
            crate::window::MAIN_MIN_SIZE[1],
        )));
    }
}

/// How a resizable side panel fits beside the page.
pub(crate) struct PanelFit {
    /// The widths the panel may take this frame.
    pub range: std::ops::RangeInclusive<f32>,
    /// Whether the room the page needs holds the panel under the width the
    /// person chose for it.
    pub yielding: bool,
}

/// Fit a side panel between `range` and the page beside it. The panel gives
/// up width, down to its minimum, so the page keeps `room_for_page`, the
/// least its top bar needs (#624). The width chosen for the panel stays in
/// the settings and comes back once the window widens again.
///
/// `room` is what the panel and everything after it share.
pub(crate) fn yielding_panel(
    ctx: &Context,
    id: &str,
    range: std::ops::RangeInclusive<f32>,
    chosen: f32,
    room: f32,
) -> PanelFit {
    let (min, max) = range.into_inner();
    let max = max.min(room).max(min);
    let width = chosen.clamp(min, max);
    // egui remembers the width the panel last drew at. While nobody drags
    // its handle, hand it back the chosen width, either way: a resize made
    // elsewhere (the fullscreen queue column shares the queue width) shows
    // here too, and the panel never writes a stale width back over it.
    let id = Id::new(id);
    if !ctx.is_being_dragged(id.with("__resize"))
        && let Some(mut state) = egui::containers::panel::PanelState::load(ctx, id)
        && (state.outer_rect.width() - width).abs() > 0.5
    {
        state.outer_rect.set_width(width);
        ctx.data_mut(|data| data.insert_persisted(id, state));
    }
    PanelFit {
        range: min..=max,
        yielding: max < chosen - 0.5,
    }
}

/// Whether the person is dragging this panel's resize handle right now.
pub(crate) fn panel_dragged(ctx: &Context, id: &str) -> bool {
    ctx.is_being_dragged(Id::new(id).with("__resize"))
}

/// Whether a panel's new width is one the person chose: it moved while not
/// held back by the page, or by their own drag.
pub(crate) fn panel_width_chosen(ctx: &Context, id: &str, fit: &PanelFit) -> bool {
    !fit.yielding || panel_dragged(ctx, id)
}

/// Keeps the most recent loading preview of each metadata type available to
/// the loaded hero as an artwork fallback. The fixed typed slot bounds this to
/// one playlist, album, artist, and show instead of scanning known metadata on
/// every loaded frame.
fn loading_preview<T>(
    ctx: &Context,
    key: &str,
    details: &Loadable<T>,
    known: impl FnOnce() -> Option<T>,
) -> Option<Arc<T>>
where
    T: Send + Sync + 'static,
{
    let memory_id = Id::new("collection-loading-preview");
    let key = Id::new(key);
    if details.get().is_some() {
        ctx.data(|data| data.get_temp::<(Id, Arc<T>)>(memory_id))
            .filter(|(stored_key, _)| *stored_key == key)
            .map(|(_, preview)| preview)
    } else {
        let preview = known().map(Arc::new);
        ctx.data_mut(|data| match &preview {
            Some(preview) => {
                data.insert_temp(memory_id, (key, Arc::clone(preview)));
            }
            None => data.remove::<(Id, Arc<T>)>(memory_id),
        });
        preview
    }
}

fn page_tint(app: &mut App) -> Option<Color32> {
    let page = app.page().clone();
    let image = match &page {
        Page::LocalCollection(source) => app
            .personal
            .recommendations
            .playlist(source)
            .or_else(|| app.source_collection(source))
            .and_then(|saved| saved.cover())
            .map(str::to_owned),
        Page::Playlist(id) => app
            .playlist_pages
            .get(id)
            .and_then(|page| page.playlist.get())
            .or_else(|| app.known_playlist(id))
            .and_then(|playlist| pick_image(&playlist.images, 64))
            .map(str::to_string),
        Page::Album(id) => app
            .album_pages
            .get(id)
            .and_then(|page| page.album.get())
            .or_else(|| app.known_album(id))
            .and_then(|album| pick_image(&album.images, 64))
            .map(str::to_string),
        Page::Artist(id) => app
            .artist_pages
            .get(id)
            .and_then(|page| page.artist.get())
            .or_else(|| app.known_artist(id))
            .and_then(|artist| pick_image(&artist.images, 64))
            .map(str::to_string),
        Page::Show(id) => app
            .show_pages
            .get(id)
            .and_then(|page| page.show.get())
            .or_else(|| app.known_show(id))
            .and_then(|show| pick_image(&show.images, 64))
            .map(str::to_string),
        Page::Radio(seed) => pick_image(&app.radio_images(seed), 64).map(str::to_string),
        Page::LikedSongs => {
            return app
                .settings
                .accent_from_art
                .then_some(Color32::from_rgb(0x50, 0x38, 0xc8));
        }
        _ => None,
    };
    if !app.settings.accent_from_art && image.is_some() {
        return None;
    }
    match image {
        Some(url) => app.tint_for(Some(&url)).or_else(|| app.now_playing_tint()),
        None => app.now_playing_tint(),
    }
}

// Only repaint while the target changes. Reuse the image cache's accent.
fn ambient_color(ui: &egui::Ui, key: Id, target: Color32) -> Color32 {
    if ui.style().animation_time == 0. {
        return target;
    }
    let now = ui.input(|i| i.time);
    let (from, to, start) = ui
        .data(|d| d.get_temp::<(Color32, Color32, f64)>(key))
        .unwrap_or((target, target, now));
    let t = ((now - start) / 0.55).clamp(0., 1.) as f32;
    let color = if from == to || t >= 1. {
        to
    } else {
        blend(from, to, t * t * (3. - 2. * t))
    };
    if to != target || from == to && start == now {
        ui.data_mut(|d| d.insert_temp(key, (color, target, now)));
    }
    if color != target {
        ui.ctx().request_repaint();
    }
    color
}

fn page_progress(ui: &egui::Ui, page: Id) -> f32 {
    let key = Id::new("page-entrance");
    let now = ui.input(|i| i.time);
    let previous = ui.data(|d| d.get_temp::<(Id, f64)>(key));
    let start = match previous {
        Some((last, start)) if last == page => start,
        _ => {
            let start = if previous.is_none() { now - 1. } else { now };
            ui.data_mut(|d| d.insert_temp(key, (page, start)));
            start
        }
    };
    let t = ((now - start) / 0.26).clamp(0., 1.) as f32;
    if t < 1. {
        ui.ctx().request_repaint();
    }
    1. - (1. - t).powi(4)
}

// The only transparent pixels are outside the restored window's rounded edges.
// Sample the same blurred artwork through the curved lip of every pane.
fn glass_path(rect: Rect, radius: f32, mut point: impl FnMut(egui::Pos2, egui::Vec2)) {
    let radius = radius.min(rect.width().min(rect.height()) * 0.5).max(0.);
    let inner = rect.shrink(radius);
    for (corner, center) in [
        inner.right_bottom(),
        inner.left_bottom(),
        inner.left_top(),
        inner.right_top(),
    ]
    .into_iter()
    .enumerate()
    {
        for step in 0..=10 {
            let a = (corner as f32 + step as f32 / 10.) * std::f32::consts::FRAC_PI_2;
            let n = vec2(a.cos(), a.sin());
            point(center + radius * n, n);
        }
    }
}

fn studio_backdrop(app: &mut App, ui: &egui::Ui) {
    let layout = app.settings.button_finish.layout();
    if layout.gap == 0. {
        return;
    }
    let rect = ui.max_rect();
    if !rect.is_positive() {
        return;
    }
    let restored = cfg!(windows)
        && !ui.ctx().input(|i| {
            i.viewport().maximized.unwrap_or(false) || i.viewport().fullscreen.unwrap_or(false)
        });
    let radius = if restored {
        layout.radius + layout.gap * 0.5
    } else {
        0.
    };
    let p = ui.painter();
    let base = app.palette.window.to_opaque();
    p.rect_filled(rect, radius, base);
    // Fetch once, even with lyrics and queue visible at the same time.
    let uri = app.now_playing().and_then(|n| n.art_url.or(n.art_small));
    let texture = app
        .lyrics_backdrop
        .texture_with_blur(ui.ctx(), app.backend.art(), uri.as_deref(), layout.blur)
        .map(|texture| (texture.id(), texture.aspect_ratio()));
    ui.ctx()
        .data_mut(|d| d.insert_temp(Id::new("studio-cover-sample"), texture));
    // A continuous field beneath all panels, including when artwork is absent.
    let palette = &app.palette;
    let art = app.now_playing_tint().unwrap_or(palette.accent);
    let tint = palette.accent.lerp_to_gamma(art, 0.32);
    let glow = if palette.tint.a() > 0 {
        palette.tint.to_opaque()
    } else {
        palette.secondary
    };
    let body = rect.shrink(1.);
    let r = (radius - 1.).max(0.);
    let mut mesh = egui::Mesh::default();
    for row in 0..=36 {
        let v = (1. - (row as f32 * std::f32::consts::PI / 36.).cos()) * 0.5;
        let y = v * body.height();
        let dy = (r - y.min(body.height() - y)).max(0.);
        let edge = r - (r * r - dy * dy).max(0.).sqrt();
        for col in 0..=48 {
            let u = col as f32 / 48.;
            let pos = egui::pos2(
                body.left() + edge + u * (body.width() - edge * 2.),
                body.top() + y,
            );
            let pool = |x: f32, y: f32, scale: f32| {
                1. / (1. + scale * ((u - x).powi(2) + (v - y).powi(2)))
            };
            let intensity = if palette.dark { 0.54 } else { 0.48 };
            let color = base
                .lerp_to_gamma(tint.to_opaque(), intensity * pool(0.13, 0.11, 18.))
                .lerp_to_gamma(glow, intensity * pool(0.86, 0.27, 17.))
                .lerp_to_gamma(
                    palette.surface_active.to_opaque(),
                    0.53 * pool(0.58, 0.99, 23.),
                );
            mesh.colored_vertex(pos, color);
            if col > 0 && row > 0 {
                let k = mesh.vertices.len() as u32 - 1;
                mesh.add_triangle(k - 50, k - 49, k);
                mesh.add_triangle(k - 50, k, k - 1);
            }
        }
    }
    p.add(mesh);
}

// Keep scrolled content and rectangular artwork inside the rounded lip.
fn glass_inset(radius: f32) -> f32 {
    (radius * (1. - std::f32::consts::FRAC_1_SQRT_2)).ceil() + 1.
}

fn glass_surface(app: &App, ui: &mut egui::Ui, rect: Rect) {
    if app.settings.button_finish != theme::studio::Finish::Glass
        || app.addons.fullscreen
        || app.spicy.open
        || app.lyrics_fullscreen.is_some()
        || rect.width().min(rect.height()) < 32.
    {
        return;
    }
    let glass = app.settings.glass();
    let radius = (app.settings.button_finish.layout().radius - 1.)
        .min(rect.width().min(rect.height()) * 0.5);
    let view = ui.ctx().content_rect();
    let tex = ui
        .ctx()
        .data(|d| d.get_temp::<Option<(egui::TextureId, f32)>>(Id::new("studio-cover-sample")))
        .flatten();
    let mut image = egui::Mesh::default();
    let mut shine = egui::Mesh::default();
    let cursor = ui.ctx().pointer_hover_pos().unwrap_or(rect.left_top());
    let highlight = app.palette.accent.lerp_to_gamma(Color32::WHITE, 0.73);
    let mut stride = 0;
    for (ring, (depth, bend, opacity)) in [
        (0., 12., 0.38),
        (1.2, 8., 0.15),
        (4., 2., 0.035),
        (11., 0., 0.),
    ]
    .into_iter()
    .enumerate()
    {
        glass_path(rect.shrink(depth), radius - depth, |pos, n| {
            let intensity = (0.5 + 0.5 * n.dot(vec2(0.55, 0.83))).clamp(0., 1.);
            let specular = (1. - intensity).powi(3) + 0.48 * intensity.powi(5);
            let alpha = opacity * glass.light * (0.14 + specular);
            let proximity = 1. / (1. + pos.distance_sq(cursor) / 48000.);
            shine.colored_vertex(
                pos,
                highlight.gamma_multiply((alpha + opacity * proximity * 0.7).min(1.)),
            );
            if let Some(texture) = tex {
                image.texture_id = texture.0;
                let aspect = view.aspect_ratio() / texture.1;
                let scale = vec2(aspect.min(1.), (1. / aspect).min(1.));
                let offset = (pos - view.center() - n * bend * glass.refraction) / view.size();
                image.vertices.push(egui::epaint::Vertex {
                    pos,
                    uv: egui::pos2(0.5, 0.5) + offset * scale,
                    color: Color32::from_white_alpha(if ring < 2 {
                        85
                    } else if app.palette.dark {
                        30
                    } else {
                        22
                    }),
                });
            }
        });
        if ring == 0 {
            stride = shine.vertices.len() as u32;
            continue;
        }
        let start = ring as u32 * stride;
        for i in 0..stride {
            let a = start + i;
            let b = start + (i + 1) % stride;
            shine.add_triangle(a - stride, b - stride, a);
            shine.add_triangle(a, b - stride, b);
        }
    }
    let p = ui.painter().with_clip_rect(rect);
    // The scroller may over-report its content size. Draw the base at the
    // same bounds as the lens instead of expanding a frame to that size.
    let alpha = glass.tint + if app.palette.dark { 0.35 } else { 0.47 };
    p.rect_filled(rect, radius, app.palette.panel.gamma_multiply(alpha));
    if tex.is_some() {
        image.indices.clone_from(&shine.indices);
        let start = image.vertices.len() as u32 - stride;
        for i in 1..stride - 1 {
            image.add_triangle(start, start + i, start + i + 1);
        }
        p.add(image);
    }
    p.add(shine);
    p.rect_stroke(rect, radius, Stroke::new(1., highlight.gamma_multiply(0.22)), egui::StrokeKind::Inside);
    ui.shrink_clip_rect(rect.shrink(glass_inset(radius)));
}

#[test]
fn studio_rounded_edges_are_symmetric_and_bounded() {
    for size in [vec2(320., 64.), vec2(800., 620.), vec2(36., 36.)] {
        let rect = Rect::from_min_size(egui::Pos2::ZERO, size);
        let mut points = Vec::new();
        glass_path(rect, 26., |p, _| points.push(p));
        let radius = 26_f32.min(size.x.min(size.y) * 0.5);
        let safe = rect.shrink(glass_inset(radius));
        assert!(safe.left_top().distance(rect.left_top() + egui::Vec2::splat(radius)) < radius);
        assert_eq!(points.len(), 44);
        for i in 0..22 {
            assert!(rect.expand(0.001).contains(points[i]));
            assert!(
                (points[i] - rect.center() + (points[i + 22] - rect.center())).length() < 0.001
            );
        }
    }
}

fn studio_panel(app: &App, fill: egui::Color32) -> Frame {
    let l = app.settings.button_finish.layout();
    if l.gap == 0. {
        return Frame::new().fill(fill);
    }
    let g = app.settings.glass();
    let opaque =
        app.addons.fullscreen || app.spicy.open || app.lyrics_fullscreen.is_some() || l.blur == 0.;
    if !opaque {
        return Frame::new().outer_margin(l.gap * 0.5).inner_margin(0.).stroke(Stroke::new(1., Color32::TRANSPARENT));
    }
    Frame::new()
        .fill(fill)
        .outer_margin(l.gap * 0.5)
        .corner_radius(l.radius)
        .stroke(egui::Stroke::new(
            1.,
            app.palette.outline.blend(egui::Color32::from_white_alpha(
                (g.light.clamp(0., 2.) * 26.) as u8,
            )),
        ))
}
fn central(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let tint = page_tint(app);
    egui::CentralPanel::default()
        .frame(studio_panel(app, palette.window).inner_margin(if app.settings.button_finish == theme::studio::Finish::Glass { 9 } else { 0 }))
        .show(ui, |ui| {
            let rect = ui.max_rect();
            glass_surface(app, ui, rect.expand(9.));
            let page = app.page().clone();
            let overview = matches!(
                page,
                Page::Home
                    | Page::Search
                    | Page::MusicBrowse(_)
                    | Page::JuiceVault
                    | Page::Mods
                    | Page::Settings
                    | Page::Queue
            );
            // The wash belongs to the page's hero, so it scrolls away with
            // it. The page's offset is known once it has been laid out, so
            // the previous frame's serves.
            let page_key = page.encode();
            let scrolled_id = Id::new(("page-scrolled", &page_key));
            let progress = if app.motion.reduced() {
                1.
            } else {
                page_progress(ui, scrolled_id)
            };
            let surface = ambient_color(
                ui,
                Id::new("cover-ambient"),
                app.now_playing_tint().map_or(palette.window, |art| {
                    blend(palette.window, art, if palette.dark { 0.19 } else { 0.10 })
                }),
            );
            if surface != palette.window && app.settings.button_finish.layout().blur == 0. {
                let secondary = app
                    .now_playing_palette()
                    .and_then(|colors| colors.get(1))
                    .map(|&[r, g, b]| Color32::from_rgb(r, g, b));
                let side = ambient_color(
                    ui,
                    Id::new("cover-secondary"),
                    secondary.map_or(surface, |color| blend(palette.window, color, 0.14)),
                );
                let mut mesh = egui::Mesh::default();
                for (point, color) in [
                    (rect.left_top(), palette.window),
                    (rect.right_top(), palette.window),
                    (rect.right_bottom(), side),
                    (rect.left_bottom(), surface),
                ] {
                    mesh.colored_vertex(point, color);
                }
                mesh.add_triangle(0, 1, 2);
                mesh.add_triangle(0, 2, 3);
                ui.painter().add(mesh);
            }
            let scrolled = ui
                .ctx()
                .data(|data| data.get_temp::<f32>(scrolled_id))
                .unwrap_or(0.0);
            if app.settings.button_finish.layout().blur == 0.
                && let Some((top, bottom)) = header_wash(&palette, overview, tint)
            {
                let top = if tint.is_some() {
                    ambient_color(ui, Id::new("cover-header"), top)
                } else {
                    top
                };
                widgets::paint_vertical_gradient(ui, header_rect(rect, scrolled), top, bottom);
            }
            ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
            // egui fades a scrolled page's edge into the panel's plain
            // colour, which shows as a pale band over a cover's tint; the
            // page casts a shadow under the header instead.
            ui.spacing_mut().scroll.fade.strength = 0.0;
            topbar::show(app, ui);
            // One banner at a time: a song that will not play matters more
            // than a slow app, which waits its turn.
            if app.dialog.is_none() && page != Page::Settings {
                if app.audio_key_banner {
                    audio_key_banner(app, ui);
                } else if app.slow_banner {
                    slow_banner(app, ui);
                }
            }
            let scroll = crate::autoscroll::show(
                ui,
                egui::ScrollArea::vertical()
                    .id_salt(("page", page_key))
                    .auto_shrink([false, false]),
                egui::Vec2b::new(false, true),
                |ui| {
                    Frame::new()
                        .inner_margin(Margin {
                            left: widgets::PAGE_PADDING as i8,
                            right: widgets::PAGE_PADDING as i8,
                            top: 4 + ((1. - progress) * 8.) as i8,
                            bottom: 48,
                        })
                        .show(ui, |ui| {
                            ui.set_opacity(0.78 + 0.22 * progress);
                            ui.set_min_width(ui.available_width());
                            match page {
                                Page::Home => home::show(app, ui),
                                Page::TopSongs => collection::top_songs(app, ui),
                                Page::NewReleases => new_releases::page(app, ui),
                                Page::Search | Page::MusicBrowse(_) => music_search::show(app, ui),
                                Page::JuiceVault => mods::juicevault(app, ui),
                                Page::Mods => mods::show(app, ui),
                                Page::LocalCollection(source) => {
                                    collection::source_playlist(app, ui, &source)
                                }
                                Page::LikedSongs => collection::liked(app, ui),
                                Page::Albums | Page::Artists | Page::Podcasts | Page::Episodes => {
                                    library::show(app, ui, page)
                                }
                                Page::Playlist(id) => collection::playlist(app, ui, &id),
                                Page::Album(id) => collection::album(app, ui, &id),
                                Page::Artist(id) => artist::show(app, ui, &id),
                                Page::Show(id) => show::show(app, ui, &id),
                                Page::Radio(seed) => radio::radio(app, ui, &seed),
                                Page::Queue => queue::page(app, ui),
                                Page::Settings => settings::show(app, ui),
                            }
                        });
                    if app.dialog.is_none() && !app.show_devices {
                        keys::scroll_page(ui);
                    }
                },
            );
            ui.ctx()
                .data_mut(|data| data.insert_temp(scrolled_id, scroll.state.offset.y));
            header_shadow(ui, scroll.inner_rect, scroll.state.offset.y, palette.dark);
        });
}

/// Where the "Why?" link of the slow-app banner leads.
const SLOW_BANNER_GUIDE: &str =
    "https://developer.spotify.com/documentation/web-api/concepts/rate-limits";
/// Where the "Why?" link of the audio-key banner leads.
pub const AUDIO_KEY_GUIDE: &str = "https://spotifast.rocks/troubleshooting/#audio-key";

/// Explain the shared app's rate limit without promising that another
/// development app removes Spotify's limits. Developer setup stays optional.
fn slow_banner(app: &mut App, ui: &mut egui::Ui) {
    use crate::i18n::gettext;
    let locale = app.locale;
    banner(
        app,
        ui,
        &gettext(locale, "Spotify is temporarily limiting library requests."),
        &gettext(
            locale,
            "Search remains available. Your Spotify library can finish loading when Spotify accepts requests again.",
        ),
        [
            (gettext(locale, "Home"), Action::Open(Page::Home)),
            (
                // Translators: a button that opens a page explaining why
                // the banner it sits in appeared.
                gettext(locale, "Why?"),
                Action::OpenUrl(SLOW_BANNER_GUIDE.into()),
            ),
        ],
        Action::CloseSlowBanner,
    );
}

/// A strip under the top bar after Spotify refused the key that decrypts a
/// song on this computer, offering another Spotify device, which fetches
/// its own audio, and the guide's explanation.
fn audio_key_banner(app: &mut App, ui: &mut egui::Ui) {
    use crate::i18n::gettext;
    let locale = app.locale;
    banner(
        app,
        ui,
        &gettext(
            locale,
            "Spotify won't let this computer play this song right now.",
        ),
        &gettext(
            locale,
            "Spotify refused the key that unlocks the audio. Spotifast can't fix that, but it sometimes clears up on its own. You can still play on your phone or another Spotify device.",
        ),
        [
            (
                gettext(locale, "Play on another device"),
                Action::PlayOnAnotherDevice,
            ),
            (
                gettext(locale, "Why?"),
                Action::OpenUrl(AUDIO_KEY_GUIDE.into()),
            ),
        ],
        Action::CloseAudioKeyBanner,
    );
}

/// A notice under the top bar: a bold line, a sentence or two, a main and
/// a secondary button, and a close button.
fn banner(
    app: &mut App,
    ui: &mut egui::Ui,
    title: &str,
    text: &str,
    [(primary, primary_action), (secondary, secondary_action)]: [(std::borrow::Cow<'static, str>, Action);
        2],
    close: Action,
) {
    use crate::i18n::gettext;
    let palette = app.palette;
    let locale = app.locale;
    Frame::new()
        .outer_margin(Margin {
            left: widgets::PAGE_PADDING as i8,
            right: widgets::PAGE_PADDING as i8,
            top: 0,
            bottom: 8,
        })
        .fill(palette.surface)
        .stroke(Stroke::new(1.0, palette.outline))
        .corner_radius(CornerRadius::same(theme::RADIUS))
        .inner_margin(Margin {
            left: 16,
            right: 6,
            top: 12,
            bottom: 12,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                if theme::icon_button(
                    ui,
                    Icon::X,
                    16.0,
                    palette.secondary,
                    palette.text,
                    &gettext(locale, "Close banner"),
                )
                .clicked()
                {
                    app.actions.push(close);
                }
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(title)
                                .font(theme::bold(14.0))
                                .color(palette.text),
                        )
                        .wrap(),
                    );
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(text)
                                .font(theme::regular(13.0))
                                .color(palette.secondary),
                        )
                        .wrap(),
                    );
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        if theme::pill_button(ui, &palette, &primary, true).clicked() {
                            app.actions.push(primary_action);
                        }
                        if theme::pill_button(ui, &palette, &secondary, false).clicked() {
                            app.actions.push(secondary_action);
                        }
                    });
                });
            });
        });
}

/// The gradient behind a page's header, top to bottom: the art's colour
/// blended into the window, stronger on a cover's own page than on an
/// overview, or else the palette's `tint` fading out, whose alpha is its
/// strength. `None` leaves the plain window.
fn header_wash(
    palette: &theme::Palette,
    overview: bool,
    art: Option<Color32>,
) -> Option<(Color32, Color32)> {
    if let Some(art) = art {
        let strength = if overview { 0.45 } else { 0.85 };
        return Some((blend(palette.window, art, strength), palette.window));
    }
    (palette.tint.a() > 0).then_some((palette.tint, Color32::TRANSPARENT))
}

/// Where the header's wash is painted: the top of the panel, moved up by
/// how far the page has scrolled, so it leaves with the hero.
fn header_rect(panel: Rect, scrolled: f32) -> Rect {
    Rect::from_min_size(
        panel.min - vec2(0.0, scrolled.max(0.0)),
        vec2(panel.width(), 340.0),
    )
}

/// The shadow the header casts on a page scrolled under it, deepening over
/// the first few points of scrolling. Dark in both themes, lighter over a
/// light page.
fn header_shadow(ui: &egui::Ui, page: Rect, scrolled: f32, dark: bool) {
    let depth = (scrolled / 24.0).clamp(0.0, 1.0);
    if depth <= 0.0 {
        return;
    }
    let strength = if dark { 110.0 } else { 36.0 };
    let rect = Rect::from_min_size(page.min, vec2(page.width(), 14.0));
    widgets::paint_vertical_gradient(
        ui,
        rect,
        egui::Color32::from_black_alpha((strength * depth) as u8),
        egui::Color32::TRANSPARENT,
    );
}

/// Without a native title bar, the top of every panel drags the window, not
/// only the page's top bar.
const fn titlebar_spans_window(on_macos: bool, custom_titlebar: bool) -> bool {
    on_macos || custom_titlebar
}

/// The room the top bar's own controls need beside the caption buttons: the
/// 760-point minimum with the default 250-point sidebar leaves 510 points.
const TOPBAR_MIN_CONTENT: f32 = 510.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct WindowControlsReservation {
    pub topbar_width: f32,
    pub topbar_top: f32,
    pub queue_top: f32,
    pub lyrics_top: f32,
}

/// The caption buttons on the right belong to the outermost header: the
/// queue's or the lyrics' when either panel is open, otherwise the top bar,
/// beside its controls or above them when the page is too narrow.
fn controls_reservation(
    footprint: fastframe_titlebar::Footprint,
    queue: bool,
    lyrics: bool,
    topbar_width: f32,
) -> WindowControlsReservation {
    let mut space = WindowControlsReservation {
        topbar_width: 0.0,
        topbar_top: 0.0,
        queue_top: 0.0,
        lyrics_top: 0.0,
    };
    if footprint.right <= 0.0 {
        return space;
    }
    if queue {
        space.queue_top = footprint.height;
    } else if lyrics {
        space.lyrics_top = footprint.height;
    } else {
        let reserve = footprint.reserve(topbar_width, TOPBAR_MIN_CONTENT);
        space.topbar_width = reserve.inline_width;
        space.topbar_top = reserve.push_down;
    }
    space
}

/// Left-hand Linux controls sit above the sidebar's navigation rows.
pub(super) fn linux_left_controls_inset(ctx: &egui::Context) -> f32 {
    if !cfg!(target_os = "linux") {
        return 0.0;
    }
    let footprint = fastframe_titlebar::footprint(ctx, theme::CUSTOM_TOP_BAR_HEIGHT);
    if footprint.left > 0.0 {
        footprint.height
    } else {
        0.0
    }
}

pub(super) fn window_controls_reservation(
    ctx: &egui::Context,
    queue: bool,
    lyrics: bool,
    topbar_width: f32,
) -> WindowControlsReservation {
    controls_reservation(
        fastframe_titlebar::footprint(ctx, theme::CUSTOM_TOP_BAR_HEIGHT),
        queue,
        lyrics,
        topbar_width,
    )
}

/// Draws the caption buttons over the window's top corners in the palette's
/// colours: Windows' glyphs in the secondary text colour, GNOME's round
/// buttons in the text colour on the hover surface.
fn caption_buttons(ui: &mut egui::Ui, palette: &theme::Palette, locale: crate::i18n::Locale) {
    use crate::i18n::gettext;
    let style = fastframe_titlebar::Style {
        icon: if cfg!(target_os = "linux") {
            palette.text
        } else {
            palette.secondary
        },
        button: palette.surface_hover,
        header_height: theme::CUSTOM_TOP_BAR_HEIGHT,
    };
    // Literal calls, so xgettext extracts each label.
    let minimize = gettext(locale, "Minimize");
    let maximize = gettext(locale, "Maximize");
    let restore = gettext(locale, "Restore");
    let close = gettext(locale, "Close");
    let labels = fastframe_titlebar::Labels {
        minimize: &minimize,
        maximize: &maximize,
        restore: &restore,
        close: &close,
    };
    if !cfg!(windows) || !fastframe_titlebar::visible(ui.ctx()) {
        fastframe_titlebar::controls(ui, &style, &labels);
        return;
    }
    let maximized = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
    egui::Area::new(Id::new("vibefy-caption"))
        .anchor(Align2::RIGHT_TOP, vec2(-10., 10.))
        .order(egui::Order::Foreground)
        .movable(false)
        .show(ui.ctx(), |ui| {
            ui.spacing_mut().item_spacing.x = 3.;
            ui.horizontal(|ui| {
                for (i, (name, command)) in [
                    (labels.minimize, egui::ViewportCommand::Minimized(true)),
                    (
                        if maximized {
                            labels.restore
                        } else {
                            labels.maximize
                        },
                        egui::ViewportCommand::Maximized(!maximized),
                    ),
                    (labels.close, egui::ViewportCommand::Close),
                ]
                .into_iter()
                .enumerate()
                {
                    let (rect, response) =
                        ui.allocate_exact_size(vec2(32., 32.), egui::Sense::click());
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name)
                    });
                    let active = response.hovered() || response.has_focus();
                    let p = ui.painter();
                    let c = rect.center();
                    let close = i == 2 && active;
                    let fill = if close {
                        Color32::from_rgb(204, 45, 64)
                    } else if active {
                        palette.surface_hover
                    } else {
                        palette.surface.gamma_multiply(0.52)
                    };
                    theme::studio::disc(ui,
                        c,
                        if response.is_pointer_button_down_on() {
                            13.
                        } else {
                            15.
                        },
                        fill,
                    );
                    let stroke =
                        Stroke::new(1.5, if close { Color32::WHITE } else { palette.text });
                    match i {
                        0 => {
                            p.line_segment([c - vec2(5., 0.), c + vec2(5., 0.)], stroke);
                        }
                        1 => {
                            let frame = Rect::from_center_size(
                                c,
                                egui::Vec2::splat(if maximized { 9. } else { 11. }),
                            );
                            if maximized {
                                p.rect_stroke(
                                    frame.translate(vec2(1.5, -1.5)),
                                    2.,
                                    stroke,
                                    egui::StrokeKind::Inside,
                                );
                            }
                            p.rect(
                                frame.translate(if maximized {
                                    vec2(-1.5, 1.5)
                                } else {
                                    egui::Vec2::ZERO
                                }),
                                2.,
                                if maximized {
                                    palette.surface
                                } else {
                                    Color32::TRANSPARENT
                                },
                                stroke,
                                egui::StrokeKind::Inside,
                            );
                        }
                        _ => {
                            for y in [-4.5, 4.5] {
                                let d = vec2(4.5, y);
                                p.line_segment([c - d, c + d], stroke);
                            }
                        }
                    }
                    if response.on_hover_text(name).clicked() {
                        ui.ctx().send_viewport_cmd(command);
                    }
                }
            });
        });
}

pub fn blend(base: Color32, tint: Color32, amount: f32) -> Color32 {
    let a = egui::Rgba::from(base);
    let b = egui::Rgba::from(tint);
    let mixed = a * (1.0 - amount) + b * amount;
    let mut color = Color32::from(mixed);
    color[3] = 255;
    color
}

fn toasts(app: &mut App, ctx: &egui::Context, bottom_offset: f32) {
    if app.toasts.is_empty() {
        return;
    }
    let palette = app.palette;
    egui::Area::new(egui::Id::new("toasts"))
        .anchor(Align2::RIGHT_BOTTOM, vec2(-20.0, -bottom_offset))
        .order(egui::Order::Tooltip)
        .interactable(false)
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            for toast in &app.toasts {
                let age = toast.created.elapsed().as_secs_f32();
                let alpha = if age < 0.15 {
                    age / 0.15
                } else if age > 2.8 {
                    ((3.2 - age) / 0.4).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                ui.set_opacity(alpha);
                Frame::new()
                    .fill(palette.overlay)
                    .stroke(Stroke::new(1.0, palette.outline))
                    .corner_radius(CornerRadius::same(theme::RADIUS))
                    .inner_margin(Margin::symmetric(14, 10))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 4],
                        blur: 16,
                        spread: 0,
                        color: palette.shadow,
                    })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (icon, color) = match toast.kind {
                                ToastKind::Info => (Icon::CircleCheck, palette.accent),
                                ToastKind::Error => (Icon::CircleAlert, palette.danger),
                            };
                            theme::icon(ui, icon, 16.0, color);
                            // Laid out at its own width. The area
                            // remembers its size, so after a short toast a
                            // label left to wrap at the area's width broke
                            // long messages on every word.
                            let galley = ui.painter().layout(
                                toast.message.clone(),
                                theme::medium(13.5),
                                palette.text,
                                280.0,
                            );
                            ui.add(egui::Label::new(galley));
                        });
                    });
            }
        });
}

#[cfg(test)]
mod window_chrome_tests {
    use super::*;
    use fastframe_titlebar::Footprint;

    /// Windows' three buttons in its 48-point header.
    const BUTTONS: Footprint = Footprint {
        left: 0.0,
        right: 3.0 * 36.0 + 5.0,
        height: theme::CUSTOM_TOP_BAR_HEIGHT,
    };

    #[test]
    fn the_side_panels_drag_a_window_without_a_native_title_bar() {
        assert!(titlebar_spans_window(true, false));
        assert!(titlebar_spans_window(false, true));
        assert!(!titlebar_spans_window(false, false));
    }

    #[test]
    fn caption_space_belongs_to_the_outermost_header() {
        let values = |footprint, queue, lyrics| {
            let space = controls_reservation(footprint, queue, lyrics, f32::INFINITY);
            [
                space.topbar_width,
                space.topbar_top,
                space.queue_top,
                space.lyrics_top,
            ]
        };
        let [width, height] = [BUTTONS.right, BUTTONS.height];
        assert_eq!(values(BUTTONS, false, false), [width, 0.0, 0.0, 0.0]);
        assert_eq!(values(BUTTONS, true, false), [0.0, 0.0, height, 0.0]);
        assert_eq!(values(BUTTONS, false, true), [0.0, 0.0, 0.0, height]);
        assert_eq!(values(BUTTONS, true, true), [0.0, 0.0, height, 0.0]);
        // No buttons on the right: full screen, the native frame, macOS's
        // traffic lights, or a GNOME layout with them all on the left.
        let none = Footprint {
            left: 50.0,
            ..Footprint::default()
        };
        for (queue, lyrics) in [(false, false), (true, false), (false, true)] {
            assert_eq!(values(none, queue, lyrics), [0.0; 4]);
        }
    }

    #[test]
    fn minimum_windows_window_stacks_caption_space_above_the_topbar() {
        let available = 760.0 - 250.0;
        let space = controls_reservation(BUTTONS, false, false, available);
        assert_eq!(space.topbar_width, 0.0);
        assert_eq!(space.topbar_top, BUTTONS.height);

        let inline =
            controls_reservation(BUTTONS, false, false, TOPBAR_MIN_CONTENT + BUTTONS.right);
        assert_eq!(inline.topbar_width, BUTTONS.right);
        assert_eq!(inline.topbar_top, 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page fades from its cover's colour while art tints the interface,
    /// otherwise from the palette's own wash, and from nothing when the
    /// palette has none.
    #[test]
    fn the_header_fades_from_the_art_or_the_palettes_wash() {
        let mut palette = theme::Palette::dark();
        assert_eq!(header_wash(&palette, false, None), None);

        let art = Color32::from_rgb(0x50, 0x38, 0xc8);
        let (page, _) = header_wash(&palette, false, Some(art)).unwrap();
        let (overview, _) = header_wash(&palette, true, Some(art)).unwrap();
        assert_eq!(page, blend(palette.window, art, 0.85));
        assert_eq!(overview, blend(palette.window, art, 0.45));

        palette.tint = Color32::from_black_alpha(24);
        assert_eq!(
            header_wash(&palette, false, None),
            Some((palette.tint, Color32::TRANSPARENT))
        );
        assert_eq!(
            header_wash(&palette, false, Some(art)).unwrap().0,
            page,
            "art wins over the wash"
        );
    }

    /// The wash sits at the top of an unscrolled page and leaves with the
    /// hero as the page scrolls, instead of staying behind the page.
    #[test]
    fn the_header_wash_scrolls_away_with_the_page() {
        let panel = Rect::from_min_size(egui::pos2(0.0, 80.0), vec2(800.0, 600.0));
        assert_eq!(header_rect(panel, 0.0).min, panel.min);
        assert_eq!(header_rect(panel, 0.0).width(), 800.0);
        assert_eq!(header_rect(panel, 120.0).min.y, panel.min.y - 120.0);
        assert_eq!(header_rect(panel, 120.0).max.y, panel.min.y + 220.0);
        assert!(
            header_rect(panel, 400.0).max.y < panel.min.y,
            "gone once scrolled past"
        );
        assert_eq!(
            header_rect(panel, -5.0).min,
            panel.min,
            "no overscroll bounce"
        );
    }

    /// The header casts a shadow only on a page scrolled under it, and it
    /// is black in both themes, never the page's own colour.
    #[test]
    fn the_header_shadow_appears_once_the_page_scrolls() {
        let ctx = egui::Context::default();
        let page = Rect::from_min_size(egui::pos2(0.0, 80.0), vec2(800.0, 600.0));
        let shadows = |scrolled: f32, dark: bool| {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                header_shadow(ui, page, scrolled, dark);
            });
            output.textures_delta.clear();
            output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Mesh(mesh) => Some(mesh.vertices.clone()),
                    _ => None,
                })
                .flatten()
                .collect::<Vec<_>>()
        };
        assert!(
            shadows(0.0, true).is_empty(),
            "nothing at the top of the page"
        );
        for dark in [true, false] {
            let vertices = shadows(40.0, dark);
            let top = vertices
                .iter()
                .find(|vertex| vertex.pos.y == page.top())
                .expect("a shadow along the page's top edge");
            assert!(top.color.a() > 0);
            assert_eq!((top.color.r(), top.color.g(), top.color.b()), (0, 0, 0));
        }
    }
}
