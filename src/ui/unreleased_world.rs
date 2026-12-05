use crate::{
    app::App,
    theme::{self, Icon},
};

pub fn card(app: &mut App, ui: &mut egui::Ui, width: f32) {
    let p = app.palette;
    egui::Frame::new()
        .fill(p.surface)
        .stroke(egui::Stroke::new(1.0, p.outline))
        .corner_radius(14)
        .inner_margin(16)
        .show(ui, |ui| {
            ui.set_width((width - 34.0).max(100.0));
            ui.set_min_height(220.0);
            ui.horizontal(|ui| {
                let (rect, _) =
                    ui.allocate_exact_size(egui::Vec2::splat(32.0), egui::Sense::hover());
                ui.painter()
                    .rect_filled(rect, 8.0, p.accent.gamma_multiply(0.12));
                theme::paint_icon(ui, Icon::Disc, rect.shrink(6.0), 20.0, p.accent);
                theme::text(ui, "Unreleased World", theme::bold(17.0), p.text);
            });
            ui.add_space(15.0);
            ui.allocate_ui(egui::vec2(ui.available_width(), 64.0), |ui| {
                ui.label(
                    egui::RichText::new("Browse the artist catalogue and recent tracks.")
                        .color(p.secondary),
                );
            });
            let enabled = app.settings.addons.unreleased_world;
            ui.horizontal_wrapped(|ui| {
                if theme::soft_button(
                    ui,
                    &p,
                    None,
                    if enabled { "Remove" } else { "Install" },
                    !enabled,
                )
                .clicked()
                {
                    app.settings.addons.unreleased_world = !enabled;
                    app.addons.unreleased_world.open = false;
                    app.mark_settings_dirty();
                }
                if enabled
                    && theme::soft_button(ui, &p, Some(Icon::Disc), "Open catalogue", true)
                        .clicked()
                {
                    app.addons.unreleased_world.open = true;
                    app.addons.unreleased_world.load(ui.ctx(), false);
                }
            });
        });
}

pub fn catalogue(app: &mut App, ctx: &egui::Context) {
    let p = app.palette;
    let loader = app.backend.art();
    let state = &mut app.addons.unreleased_world;
    if !state.open {
        return;
    }
    state.poll();
    let mut open = true;
    let mut next = None;
    let title = state
        .detail
        .as_ref()
        .map_or("Unreleased World", |page| page.title.as_str())
        .to_owned();
    egui::Window::new(title)
        .id(egui::Id::new("unreleased-world-catalogue"))
        .open(&mut open)
        .collapsible(false)
        .default_width(530.0)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                if state.detail.is_some() {
                    if theme::soft_button(ui, &p, Some(Icon::ArrowLeft), "Back", false).clicked() {
                        state.back();
                    }
                } else if theme::soft_button(ui, &p, None, "Recent tracks", !state.artists_view)
                    .clicked()
                {
                    state.artists_view = false;
                    state.query.clear();
                }
                if state.detail.is_none()
                    && theme::soft_button(ui, &p, None, "Artists", state.artists_view).clicked()
                {
                    state.artists_view = true;
                    state.query.clear();
                }
            });
            ui.add(
                egui::TextEdit::singleline(&mut state.query)
                    .hint_text("Filter catalogue")
                    .char_limit(100),
            );
            if state.loading() {
                ui.spinner();
            } else if state.error {
                ui.horizontal(|ui| {
                    ui.label("Catalogue unavailable.");
                    if state.catalogue.is_none()
                        && theme::soft_button(ui, &p, None, "Retry", false).clicked()
                    {
                        state.load(ctx, true);
                    }
                });
            }
            let Some(catalogue) = state.detail.as_ref().or(state.catalogue.as_ref()) else {
                return;
            };
            let entries = if state.detail.is_some() {
                if catalogue.albums.is_empty()
                    && !catalogue.tracks.is_empty()
                    && !state.loading()
                    && !state.error
                {
                    ui.small("Audio playback is unavailable for this tracklist.");
                }
                catalogue.albums.iter().chain(catalogue.tracks.iter())
            } else if state.artists_view {
                [].iter().chain(catalogue.artists.iter())
            } else {
                [].iter().chain(catalogue.tracks.iter())
            };
            let query = state.query.trim().to_lowercase();
            let visible = entries
                .filter(|row| {
                    query.is_empty()
                        || row.title.to_lowercase().contains(&query)
                        || row.artist.to_lowercase().contains(&query)
                })
                .collect::<Vec<_>>();
            if visible.is_empty() {
                ui.label(if query.is_empty() {
                    "No tracks are available."
                } else {
                    "No matches."
                });
            }
            egui::ScrollArea::vertical()
                .max_height((ctx.content_rect().height() - 190.0).max(110.0))
                .show_rows(ui, 51.0, visible.len(), |ui, rows| {
                    for &entry in &visible[rows] {
                        let path = entry.path();
                        let (rect, click) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width(), 51.0),
                            if path.is_some() {
                                egui::Sense::click()
                            } else {
                                egui::Sense::hover()
                            },
                        );
                        if path.is_some() && click.hovered() {
                            ui.painter().rect_filled(rect, 8.0, p.surface_hover);
                        }
                        let cover = egui::Rect::from_min_size(
                            rect.min + egui::vec2(6.0, 5.0),
                            egui::Vec2::splat(40.0),
                        );
                        let artwork = if entry.image.is_empty() {
                            &catalogue.image
                        } else {
                            &entry.image
                        };
                        super::widgets::paint_cover(
                            ui,
                            &p,
                            (!artwork.is_empty()).then_some(artwork.as_str()),
                            cover,
                            6.0,
                            Icon::Disc,
                            Some(loader),
                        );
                        let left = cover.right() + 10.0;
                        let text_clip = egui::Rect::from_min_max(
                            egui::pos2(left, rect.top()),
                            egui::pos2(rect.right() - 34.0, rect.bottom()),
                        );
                        let painter = ui.painter().with_clip_rect(text_clip);
                        painter.text(
                            egui::pos2(left, rect.top() + 8.0),
                            egui::Align2::LEFT_TOP,
                            &entry.title,
                            theme::bold(14.0),
                            p.text,
                        );
                        let detail = entry.track_count.map_or_else(
                            || entry.artist.clone(),
                            |count| format!("{count} tracks"),
                        );
                        painter.text(
                            egui::pos2(left, rect.top() + 29.0),
                            egui::Align2::LEFT_TOP,
                            detail,
                            theme::regular(11.0),
                            p.secondary,
                        );
                        let icon = egui::Rect::from_center_size(
                            egui::pos2(rect.right() - 17.0, rect.center().y),
                            egui::Vec2::splat(19.0),
                        );
                        if path.is_some() {
                            theme::paint_icon(ui, Icon::ChevronRight, icon, 16.0, p.secondary);
                        }
                        if click.clicked() {
                            next = path;
                        }
                    }
                });
        });
    state.open = open;
    if let Some(path) = next {
        state.browse(ctx, path);
    }
}
