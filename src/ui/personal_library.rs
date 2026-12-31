//! Home library controls and compact, themed playlist dialogs.
use crate::{
    app::App,
    model::{Action, Page},
    personal_library::{self as library, Action as Edit, Dialog},
    theme::{self, Icon},
};
fn send(app: &mut App, action: Edit) {
    app.actions.push(Action::Personal(action));
}

pub(super) fn default_cards(width: f32, connected: bool) -> [u8; 3] {
    if width >= 860. || (!connected && width >= 580.) {
        [0, 1, 2]
    } else {
        [1, 2, 0]
    }
}

pub fn home(app: &mut App, ui: &mut egui::Ui) {
    let connected = app.music_accounts[0].connected;
    let width = ui
        .available_width()
        .min(if connected { 1110.0 } else { 810.0 });
    let stored = app.settings.home.card_order;
    let order = if super::home::valid_cards(stored) {
        stored
    } else {
        default_cards(width, connected)
    };
    let visible: Vec<_> = order
        .into_iter()
        .filter(|&id| connected || id != 1)
        .collect();
    let mut row = |ui: &mut egui::Ui, cards: &[(u8, f32)]| home_row(app, ui, cards, order);
    if connected && width >= 860. {
        let stats = (width * 0.27).min(296.);
        let widths = [width - 248. - stats, stats, 220.];
        row(ui, &order.map(|id| (id, widths[id as usize])));
    } else if connected && width >= 500. {
        let right = if visible[0] == 2 { width - 234. } else { 220. };
        row(
            ui,
            &[(visible[0], width - right - 14.), (visible[1], right)],
        );
        ui.add_space(12.);
        row(ui, &[(visible[2], width)]);
    } else if !connected && width >= 580. {
        let widths = [width - 234., 0., 220.];
        row(
            ui,
            &[
                (visible[0], widths[visible[0] as usize]),
                (visible[1], widths[visible[1] as usize]),
            ],
        );
    } else {
        for (index, id) in visible.into_iter().enumerate() {
            if index > 0 {
                ui.add_space(12.);
            }
            row(ui, &[(id, width)]);
        }
    }
    ui.add_space(20.0);
}

fn home_row(app: &mut App, ui: &mut egui::Ui, cards: &[(u8, f32)], order: [u8; 3]) {
    let glass = app.settings.button_finish == theme::studio::Finish::Glass;
    let panel = app.palette.panel;
    let frame = egui::Frame::new()
        .fill(if glass { panel.gamma_multiply(0.61) } else { panel })
        .stroke(egui::Stroke::new(1.0, if glass { app.palette.text.gamma_multiply(0.22) } else { app.palette.outline }))
        .corner_radius(16)
        .inner_margin(16);
    let width =
        cards.iter().map(|card| card.1).sum::<f32>() + 14. * cards.len().saturating_sub(1) as f32;
    ui.allocate_ui_with_layout(
        egui::vec2(width, 0.),
        egui::Layout::left_to_right(egui::Align::Min),
        |ui| {
            ui.spacing_mut().item_spacing.x = 14.;
            let mut panels = Vec::with_capacity(cards.len());
            for &(id, width) in cards {
                let item = ui.allocate_ui_with_layout(
                    egui::vec2(width, 0.),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        let mut panel = frame.begin(ui);
                        panel
                            .content_ui
                            .set_width((width - frame.total_margin().sum().x).max(0.));
                        match id {
                            0 => playlist_actions(app, &mut panel.content_ui),
                            1 => stats_card(app, &mut panel.content_ui),
                            _ => account_actions(app, &mut panel.content_ui),
                        }
                        panel.allocate_space(ui);
                        panel
                    },
                );
                panels.push((id, item.inner, item.response));
            }
            let height = panels
                .iter()
                .map(|(_, p, _)| p.content_ui.min_rect().height())
                .fold(0., f32::max);
            for (id, mut panel, mut response) in panels {
                let mut bounds = panel.content_ui.min_rect();
                bounds.set_height(height);
                panel.content_ui.expand_to_include_rect(bounds);
                panel.paint(ui);
                response
                    .rect
                    .set_height(height + frame.total_margin().sum().y);
                response.interact_rect = ui.clip_rect().intersect(response.rect);
                let drag = response.interact(egui::Sense::click_and_drag());
                super::home::card_drag(app, ui, &drag, id, order);
            }
        },
    );
}

fn stats_card(app: &mut App, ui: &mut egui::Ui) {
    let p = &app.palette;
    home_heading(ui, p, "Listening stats");
    let Some((_, Ok(stats))) = app.personal.stats.as_ref().filter(|(scope, _)| {
        app.personal.scope.as_ref() == Some(scope)
            && app.personal.observed == Some(app.music_accounts_serial[0])
    }) else {
        ui.small("Waiting for listening history…");
        return;
    };
    let cloud = app.personal.stats_cloud.as_ref();
    if cloud.is_none() {
        ui.small(if app.personal.stats_status.is_some() {
            "This device only · Sync unavailable"
        } else {
            "This device · Syncing…"
        });
    } else if app.personal.stats_status.is_some() {
        ui.small("Last synced totals · Retrying…");
    }
    let periods = cloud
        .and_then(|c| c.months.as_ref())
        .unwrap_or(&stats.months);
    let key = ui.id().with("stats-range");
    let mut period = ui.data(|d| d.get_temp::<u8>(key)).unwrap_or_default();
    ui.horizontal_wrapped(|ui| {
        for (i, label) in [(0, "All time"), (1, "Month"), (2, "Year"), (3, "Wrapped")] {
            if ui.selectable_label(period == i, label).clicked() {
                period = i;
                ui.data_mut(|d| d.insert_temp(key, i));
            }
        }
    });
    if period != 0 {
        let current = crate::listening_stats::month_key();
        let size = if period == 1 { 7 } else { 4 };
        let latest = &current[..size];
        let choice = key.with(period);
        let mut selected = ui
            .data(|d| d.get_temp::<String>(choice))
            .filter(|s| periods.keys().any(|k| k.starts_with(s)))
            .unwrap_or_else(|| latest.to_string());
        egui::ComboBox::from_id_salt(choice)
            .selected_text(&selected)
            .show_ui(ui, |ui| {
                let mut last = "";
                for label in std::iter::once(latest)
                    .chain(periods.keys().rev().filter_map(|k| k.get(..size)))
                {
                    if label != last {
                        ui.selectable_value(&mut selected, label.to_owned(), label);
                    }
                    last = label;
                }
            });
        let total = crate::listening_stats::period(periods, &selected);
        if selected != latest {
            ui.data_mut(|d| d.insert_temp(choice, selected.clone()));
        } else {
            ui.data_mut(|d| d.remove::<String>(choice));
        }
        if period == 3 {
            theme::text(
                ui,
                format!("Vibefy Wrapped · {selected}"),
                theme::bold(16.),
                p.accent,
            );
            let months: [u64; 12] = std::array::from_fn(|i| {
                periods
                    .get(&format!("{selected}-{:02}", i + 1))
                    .map_or(0, |m| m.milliseconds)
            });
            let (best, peak) = months
                .iter()
                .copied()
                .enumerate()
                .max_by_key(|(_, n)| *n)
                .unwrap();
            if peak > 0 {
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 40.),
                    egui::Sense::hover(),
                );
                let step = rect.width() / 12.;
                for (i, ms) in months.iter().enumerate() {
                    let h = (38. * (*ms as f32 / peak as f32)).max(2.);
                    let r = egui::Rect::from_min_size(
                        egui::pos2(rect.left() + i as f32 * step, rect.bottom() - h),
                        egui::vec2((step - 3.).max(1.), h),
                    );
                    ui.painter().rect_filled(
                        r,
                        3.,
                        if i == best {
                            p.accent
                        } else if *ms == 0 {
                            p.outline
                        } else {
                            p.accent.gamma_multiply(0.52)
                        },
                    );
                }
                let names = [
                    "January",
                    "February",
                    "March",
                    "April",
                    "May",
                    "June",
                    "July",
                    "August",
                    "September",
                    "October",
                    "November",
                    "December",
                ];
                ui.small(format!(
                    "Peak month · {}   /   {} active months",
                    names[best],
                    months.iter().filter(|m| **m > 0).count()
                ));
            }
            if let Some(y) = stats.years.get(&selected) {
                ui.small("Top picks on this device");
                for entries in [&y.artists, &y.tracks] {
                    theme::text(
                        ui,
                        crate::listening_stats::Stats::top(entries),
                        theme::semibold(13.),
                        p.text,
                    );
                }
            }
        }
        let minutes = total.milliseconds / 60000;
        theme::text(
            ui,
            &format!("{} h  {} min", minutes / 60, minutes % 60),
            theme::bold(24.),
            p.accent,
        );
        ui.small(format!("{} plays  ·  UTC", total.plays));
        if cloud.is_some_and(|c| c.months.is_none()) {
            ui.small("This device");
        }
        return;
    }
    let minutes = cloud.map_or(stats.milliseconds / 60_000, |t| t.seconds / 60);
    theme::text(
        ui,
        &format!("{} h  {} min", minutes / 60, minutes % 60),
        theme::bold(24.),
        p.accent,
    );
    ui.small(format!(
        "{} plays  ·  {} songs  ·  {} playlists",
        cloud.map_or(stats.plays, |t| t.plays),
        cloud.map_or(stats.tracks.len(), |t| t.songs),
        cloud.map_or(stats.playlists.len(), |t| t.playlists)
    ));
    ui.separator();
    for (label, value) in [
        (
            "Song",
            cloud.map_or_else(
                || crate::listening_stats::Stats::top(&stats.tracks),
                |t| t.track.as_deref().unwrap_or("—"),
            ),
        ),
        (
            "Artist",
            cloud.map_or_else(
                || crate::listening_stats::Stats::top(&stats.artists),
                |t| t.artist.as_deref().unwrap_or("—"),
            ),
        ),
        (
            "Playlist",
            cloud.map_or_else(
                || crate::listening_stats::Stats::top(&stats.playlists),
                |t| t.playlist.as_deref().unwrap_or("—"),
            ),
        ),
    ] {
        ui.horizontal(|ui| {
            ui.add_sized(
                [48., 18.],
                egui::Label::new(egui::RichText::new(label).small().color(p.secondary)),
            );
            ui.add(egui::Label::new(egui::RichText::new(value).strong()).truncate())
                .on_hover_text(value);
        });
    }
}

fn account_actions(app: &mut App, ui: &mut egui::Ui) {
    let p = app.palette;
    home_heading(ui, &p, "Accounts & Imports");
    ui.add_space(6.0);
    ui.spacing_mut().item_spacing.y = 8.0;
    ui.style_mut().spacing.button_padding.x = 12.0;
    if service_button(ui, &p, Icon::YouTubeBrand, "YouTube", 124.0).clicked() {
        send(app, Edit::Show(Dialog::YouTube));
    }
    if service_button(ui, &p, Icon::SoundCloudBrand, "SoundCloud", 124.0).clicked() {
        send(app, Edit::Show(Dialog::SoundCloud(String::new())));
    }
    if service_button(ui, &p, Icon::SpotifyBrand, "Spotify", 124.0).clicked() {
        send(
            app,
            Edit::Show(Dialog::Import {
                youtube: false,
                url: String::new(),
                backup: false,
            }),
        );
    }
}

fn home_heading(ui: &mut egui::Ui, p: &theme::Palette, title: &str) {
    ui.add(
        egui::Label::new(
            egui::RichText::new(title)
                .font(theme::semibold(20.0))
                .color(p.text),
        )
        .wrap()
        .selectable(false),
    );
}

fn account_button(
    ui: &mut egui::Ui,
    p: &theme::Palette,
    icon: Icon,
    label: &str,
) -> egui::Response {
    service_button(ui, p, icon, label, 0.0)
}

fn service_button(
    ui: &mut egui::Ui,
    p: &theme::Palette,
    icon: Icon,
    label: &str,
    width: f32,
) -> egui::Response {
    let tint = menu_icon_color(p, icon);
    if theme::studio::Finish::current(ui) == theme::studio::Finish::Glass {
        let text = ui.painter().layout_no_wrap(label.to_owned(), theme::medium(13.), p.text);
        let (rect, response) = ui.allocate_exact_size(egui::vec2(width.max(text.size().x + 46.), 30.), egui::Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label));
        let base = if response.hovered() { p.surface_hover } else { p.surface };
        theme::studio::lens(ui, rect, 15., base, base.lerp_to_gamma(tint, 0.12));
        let left = rect.center().x - (text.size().x + 22.) * 0.5;
        icon.image(tint, 16.).paint_at(ui, egui::Rect::from_center_size(egui::pos2(left+8.,rect.center().y), egui::Vec2::splat(16.)));
        ui.painter().galley(egui::pos2(left+22.,rect.center().y-text.size().y*0.5), text, p.text);
        return response;
    }
    ui.add(
        egui::Button::image_and_text(
            icon.image(tint, 16.0),
            egui::RichText::new(label).size(13.0).color(p.text),
        )
        .min_size(egui::vec2(width, 30.0))
        .fill(p.surface)
        .corner_radius(MENU_CONTROL_RADIUS),
    )
}

const MENU_RADIUS: u8 = 20;
const MENU_CONTROL_RADIUS: u8 = 12;

fn menu_icon_color(p: &theme::Palette, icon: Icon) -> egui::Color32 {
    match icon {
        Icon::YouTubeBrand => egui::Color32::from_rgb(231, 66, 75),
        Icon::SoundCloudBrand => egui::Color32::from_rgb(255, 104, 35),
        Icon::SpotifyBrand => egui::Color32::from_rgb(29, 171, 90),
        _ => p.accent,
    }
}

fn menu_header(ui: &mut egui::Ui, p: &theme::Palette, title: &str, icon: Icon) {
    let tint = menu_icon_color(p, icon);
    let font = theme::bold(if ui.available_width() < 350.0 {
        19.0
    } else {
        21.0
    });
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(34.0), egui::Sense::hover());
        ui.painter()
            .rect_filled(rect, MENU_CONTROL_RADIUS, tint.gamma_multiply(0.13));
        theme::paint_icon(ui, icon, rect, 18.0, tint);
        ui.add_space(6.0);
        ui.add(egui::Label::new(egui::RichText::new(title).font(font).color(p.text)).wrap());
    });
}

fn playlist_actions(app: &mut App, ui: &mut egui::Ui) {
    let p = app.palette;
    home_heading(ui, &p, "Your music, your playlists");
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(10.0, 10.0);
        if theme::soft_button(ui, &p, Some(Icon::Plus), "Create playlist", true).clicked() {
            send(
                app,
                Edit::Show(Dialog::New {
                    name: String::new(),
                    backup: app.music_accounts[0].connected,
                }),
            );
        }
    });
    ui.add_space(8.0);
    ui.separator();
    ui.add_space(8.0);
    ui.label(
        egui::RichText::new(format!(
            "File backup · {} playlists · {} songs · Metadata only",
            app.addons.collections.len(),
            app.addons
                .collections
                .iter()
                .map(|c| c.tracks.len())
                .sum::<usize>()
        ))
        .size(12.0)
        .color(p.secondary),
    );
    ui.horizontal_wrapped(|ui| {
        if theme::soft_button(ui, &p, Some(Icon::Copy), "Export backup", false).clicked() {
            send(app, Edit::Export);
        }
        if theme::pill_button(ui, &p, "Import backup", false).clicked() {
            send(app, Edit::Restore);
        }
    });
    ui.add_space(8.0);
    for pending in app
        .personal
        .tasks
        .values()
        .filter(|p| !p.fingerprint.starts_with("stats-"))
    {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(&pending.message);
        });
    }
    if let Some(message) = &app.personal.message {
        ui.add_space(6.0);
        ui.add(egui::Label::new(egui::RichText::new(message).color(p.secondary)).wrap());
    }
}
pub fn controls(app: &mut App, ui: &mut egui::Ui, source: &str) {
    let p = app.palette;
    let Some(list) = app.addons.collections.iter().find(|c| c.source == source) else {
        return;
    };
    let title = list.title.clone();
    let cover = list.image.clone().unwrap_or_default();
    ui.horizontal_wrapped(|ui| {
        if app.source_collection(source).is_some_and(|list| !list.tracks.is_empty()) && theme::pill_button(ui, &p, "Add playlist to queue", false).clicked()
            && let Some(list) = app.source_collection(source)
        {
            let songs = list.tracks.iter().map(|track| (track.uri.clone(), track.title.clone())).collect();
            app.actions.push(Action::QueueMany { songs });
        }

        if theme::pill_button(ui, &p, "Share to phone · QR", false).clicked() {send(app,Edit::PhoneShare{source:source.into(),revoke:false});}
        if theme::pill_button(ui, &p, "Edit details", false).clicked() {
            send(
                app,
                Edit::Show(Dialog::Rename {
                    source: source.into(),
                    name: title,
                    cover,
                }),
            );
        }
        let busy = app
            .personal
            .tasks
            .values()
            .any(|p| p.source.as_deref() == Some(source) && p.backup);
        // Allocate on the wrapping row itself. A nested enabled UI can expand
        // the entire playlist past the right edge before it wraps.
        let can_save = app.music_accounts[0].connected && app.personal.scope.is_some() && !busy;
        if ui.add_enabled(can_save, |ui: &mut egui::Ui| {
            theme::pill_button(ui, &p, if busy { "Saving…" } else { "Save to YouTube" }, false)
        }).on_hover_text("Add missing songs to the existing copy, or recreate a removed copy. Existing YouTube songs are kept.").clicked() {
            send(app, Edit::SaveBackup(source.into()));
        }
        if theme::pill_button(ui, &p, "Remove local copy", false).clicked() {
            send(app, Edit::Show(Dialog::Delete(source.into())));
        }
        let offline_busy = app.personal.tasks.values().any(|p| p.fingerprint.starts_with("offline-"));
        if ui.add_enabled(!offline_busy, |ui: &mut egui::Ui| {
            theme::pill_button(ui, &p, "Download offline", false)
        }).clicked() {
            send(app, Edit::OfflineEstimate(source.into()));
        }
    });
    if let Some(plan) = app
        .personal
        .offline_plan
        .as_ref()
        .filter(|plan| plan.source == source)
    {
        let estimate = format!(
            "{} · {} of {} songs · {}",
            plan.title,
            plan.matched,
            plan.total,
            crate::storage::size_label(plan.bytes)
        );
        ui.horizontal_wrapped(|ui| {
            ui.label(estimate);
            if theme::pill_button(ui, &p, "Save offline", true).clicked() {
                send(app, Edit::OfflineSave(source.into()));
            }
            if theme::pill_button(ui, &p, "Cancel", false).clicked() {
                send(app, Edit::OfflineCancel);
            }
        });
    }
    if let Some(task) = app.personal.tasks.values().find(|task| {
        task.source.as_deref() == Some(source) && task.fingerprint.starts_with("offline-")
    }) {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(&task.message);
        });
    }
    if let Some(report) = app
        .personal
        .message
        .as_deref()
        .and_then(|message| message.strip_prefix("Skipped songs: "))
    {
        ui.collapsing("Import report", |ui| {
            ui.label(report);
        });
    }
    if let Some(pending) = app
        .personal
        .tasks
        .values()
        .find(|task| task.backup && task.source.as_deref() == Some(source))
    {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.small(&pending.message);
        });
    }
    if let Some(report) = app.personal.backups.get(source)
        && let Some(error) = &report.message
    {
        ui.small(error);
    }
    ui.add_space(10.0);
}
pub fn menu(app: &mut App, ui: &mut egui::Ui, source: &str, name: &str) {
    if super::widgets::menu_item(ui, &app.palette, Some(Icon::Copy), "Share to phone · QR") {
        app.actions.push(Action::Personal(
            crate::personal_library::Action::PhoneShare {
                source: source.into(),
                revoke: false,
            },
        ));
    }

    let p = app.palette;
    if super::widgets::menu_item(ui, &p, Some(Icon::Play), "Open playlist") {
        app.actions
            .push(Action::Open(Page::LocalCollection(source.into())));
    }
    if super::widgets::menu_item(ui, &p, Some(Icon::Minus), "Remove offline download") {
        send(app, Edit::OfflineRemove(source.into()));
    }
    if app.source_collection(source).is_some()
        && super::widgets::menu_item(ui, &p, Some(Icon::Pencil), "Edit playlist details")
    {
        let cover = app
            .source_collection(source)
            .and_then(|list| list.image.clone())
            .unwrap_or_default();
        send(
            app,
            Edit::Show(Dialog::Rename {
                source: source.into(),
                name: name.into(),
                cover,
            }),
        );
    }
    if app.music_accounts[0].connected
        && super::widgets::menu_item(ui, &p, Some(Icon::ListPlus), "Save to YouTube")
    {
        send(app, Edit::SaveBackup(source.into()));
    }
    super::widgets::playlist_visibility_menu(ui, app, source);
    if super::widgets::menu_item(ui, &p, Some(Icon::Trash), "Remove local copy") {
        send(app, Edit::Show(Dialog::Delete(source.into())));
    }
}
pub fn song_menu(
    ui: &mut egui::Ui,
    app: &mut App,
    items: &[crate::api::models::PlayableItem],
    context: Option<&crate::model::RowContext>,
) {
    let tracks: Vec<_> = items
        .iter()
        .filter_map(|i| {
            if let crate::api::models::PlayableItem::Track(t) = i {
                Some(crate::playlist_tools::local_track(t))
            } else {
                None
            }
        })
        .collect();
    if tracks.is_empty() {
        return;
    }
    let lists: Vec<_> = app
        .addons
        .collections
        .iter()
        .filter(|c| {
            library::owned(&c.source)
                || library::spotify_id(&c.source).is_some()
                || crate::addons::playlist_url(&c.source).is_ok()
        })
        .map(|c| (c.source.clone(), c.title.clone()))
        .collect();
    let palette = app.palette;
    super::widgets::menu_submenu(
        ui,
        &palette,
        Some(Icon::ListPlus),
        "Add to Vibefy playlist",
        |ui| {
            for (source, title) in lists {
                if super::widgets::menu_item(ui, &app.palette, None, &title) {
                    send(
                        app,
                        Edit::Add {
                            source,
                            tracks: tracks.clone(),
                        },
                    );
                    ui.close();
                }
            }
            if super::widgets::menu_item(ui, &app.palette, Some(Icon::Plus), "Create playlist…") {
                send(app, Edit::CreateFrom(tracks.clone()));
                ui.close();
            }
        },
    );
    if let Some(
        crate::model::RowContext::Context { uri, .. }
        | crate::model::RowContext::View {
            context_uri: uri, ..
        },
    ) = context
        && let Some(Page::LocalCollection(source)) = Page::decode(uri)
        && source.starts_with(crate::recommendations::PREFIX)
        && tracks.len() == 1
        && super::widgets::menu_item(ui, &palette, Some(Icon::Minus), "Not interested")
    {
        app.personal.recommendations.hide_song(&tracks[0]);
        ui.close();
    }
    if let Some(
        crate::model::RowContext::Context { uri, .. }
        | crate::model::RowContext::View {
            context_uri: uri, ..
        },
    ) = context
        && let Some(Page::LocalCollection(source)) = Page::decode(uri)
        && app.source_collection(&source).is_some()
        && tracks.len() == 1
    {
        let remote = crate::addons::playlist_url(&source).is_ok()
            || app
                .personal
                .backups
                .get(&source)
                .is_some_and(|report| !report.remote.is_empty());
        let song = &tracks[0].uri;
        if (song.starts_with("spotify:track:") || song.starts_with("vibefy:youtube:"))
            && super::widgets::menu_item(
                ui,
                &palette,
                Some(Icon::AudioLines),
                "Report wrong match & retry",
            )
        {
            send(app, Edit::ReportMatch(source.clone(), song.clone()));
            ui.close();
        }
        if super::widgets::menu_item(ui, &palette, Some(Icon::Refresh), "Reload song") {
            send(app, Edit::ReloadSong(source.clone(), song.clone()));
            ui.close();
        }
        if let Some(list) = app.source_collection(&source)
            && let Some(index) = list.tracks.iter().position(|t| &t.uri == song)
        {
            let len = list.tracks.len();
            for (down, label) in [
                (false, "Move up in playlist"),
                (true, "Move down in playlist"),
            ] {
                if ((down && index + 1 < len) || (!down && index > 0))
                    && super::widgets::menu_item(ui, &palette, None, label)
                {
                    send(
                        app,
                        Edit::MoveSong {
                            source: source.clone(),
                            uri: song.clone(),
                            from: index,
                            to: if down { index + 1 } else { index - 1 },
                        },
                    );
                    ui.close();
                }
            }
        }
        let label = if remote {
            "Remove from playlist and source"
        } else {
            "Remove from this playlist"
        };
        if super::widgets::menu_item(ui, &app.palette, Some(Icon::Minus), label) {
            send(
                app,
                Edit::Remove {
                    source: source.clone(),
                    uri: tracks[0].uri.clone(),
                    local_only: false,
                },
            );
            ui.close();
        }
        // Public imports can be edited locally. For synced copies a local-only
        // removal would be undone by the next synchronization.
        if remote
            && !app.settings.playlist_backups.contains_key(&source)
            && super::widgets::menu_item(
                ui,
                &app.palette,
                Some(Icon::Minus),
                "Remove from Vibefy copy",
            )
        {
            send(
                app,
                Edit::Remove {
                    source,
                    uri: tracks[0].uri.clone(),
                    local_only: true,
                },
            );
            ui.close();
        }
    }
}
pub fn dialog(app: &mut App, ctx: &egui::Context) {
    if app.personal.stats_open {
        listening_stats_dialog(app, ctx);
        return;
    }
    let Some(mut dialog) = app.personal.dialog.clone() else {
        return;
    };
    let p = app.palette;
    let mut action = None;
    let width = (ctx.content_rect().width() - 72.0).clamp(200.0, 420.0);
    let frame = egui::Frame::new()
        .fill(p.panel)
        .stroke(egui::Stroke::new(1.0, p.outline))
        .corner_radius(MENU_RADIUS)
        .inner_margin(16.0);
    let response=egui::Modal::new(egui::Id::new("personal-playlist-dialog")).frame(frame).show(ctx,|ui| {
        ui.set_width(width); ui.set_max_height((ctx.content_rect().height()-120.0).max(180.0)); ui.spacing_mut().item_spacing.y=10.0;
        let (primary,enabled)=egui::ScrollArea::vertical().id_salt("playlist-dialog-scroll").max_height((ctx.content_rect().height()-220.0).max(100.0)).show(ui,|ui| {
            let (title,icon)=match &dialog {
                Dialog::SoundCloud(_)=>("Import SoundCloud playlist",Icon::SoundCloudBrand),
                Dialog::YouTube=>("YouTube",Icon::YouTubeBrand),
                Dialog::New{..}=>("Create playlist",Icon::Music),
                Dialog::Import{youtube:true,..}=>("Import YouTube playlist",Icon::YouTubeBrand),
                Dialog::Import{..}=>("Import Spotify playlist",Icon::SpotifyBrand),
                Dialog::Rename{..}=>("Edit playlist",Icon::Pencil),
                Dialog::Delete(..)=>("Remove local playlist?",Icon::Trash),
            };
            menu_header(ui, &p, title, icon);
            ui.add_space(6.0);
            let (primary,enabled)=match &mut dialog {
                Dialog::YouTube => {
                    let yt = crate::music_accounts::Provider::YouTubeMusic;
                    let connected = app.music_accounts[0].connected;
                    if connected {
                        ui.small("CONNECTED ACCOUNT");
                        super::music_accounts::manage_youtube(app, ui);
                    } else if app.music_accounts[0].busy {
                        ui.horizontal(|ui| { ui.spinner(); ui.label("Connecting to YouTube…"); });
                        if ui.button("Cancel connection").clicked() { super::music_accounts::cancel(app, yt); }
                    } else if account_button(ui,&p,Icon::YouTubeBrand,"Connect YouTube").clicked(){
                        super::music_accounts::send(app,yt,crate::music_accounts::Action::Connect);
                    }
                    if let Some(message) = &app.music_accounts[0].message { ui.small(message); }
                    if account_button(ui,&p,Icon::ListPlus,"Import playlist by link").clicked(){
                        action=Some(Edit::Show(Dialog::Import{youtube:true,url:String::new(),backup:false}));
                    }
                    if connected {
                        ui.separator(); ui.strong("Your YouTube playlists");
                        let selection_id = egui::Id::new("youtube-import-selection");
                        let mut selected = ui.ctx().data_mut(|data| data.get_temp::<std::collections::BTreeSet<String>>(selection_id)).unwrap_or_default();
                        egui::ScrollArea::vertical().id_salt("youtube-playlist-picker").max_height(240.0).show(ui, |ui| {
                            for list in &app.music_accounts[0].playlists {
                                if crate::music_accounts::excluded_youtube_playlist(&list.id) { continue; }
                                let id=list.id.strip_prefix("VL").unwrap_or(&list.id);
                                let saved=app.source_collection(&format!("https://www.youtube.com/playlist?list={id}")).is_some();
                                let mut checked=selected.contains(&list.id);
                                let label=if saved {format!("{} · Imported",list.title)} else {list.title.clone()};
                                if checked_option(ui,&p,&mut checked,&label).changed() {
                                    if checked {selected.insert(list.id.clone());} else {selected.remove(&list.id);}
                                }
                            }
                        });
                        if ui.add_enabled(!selected.is_empty() && !app.music_accounts[0].busy,
                            egui::Button::new(format!("Import selected ({})",selected.len()))).clicked() {
                            let lists=app.music_accounts[0].playlists.iter().filter(|p|selected.contains(&p.id)).cloned().collect();
                            super::music_accounts::send(app,yt,crate::music_accounts::Action::ImportMany(lists));
                            selected.clear();
                        }
                        ui.ctx().data_mut(|data| data.insert_temp(selection_id, selected));
                        if let Some(scope)=app.personal.scope.as_ref() {
                            ui.separator();
                            ui.collapsing("Sync Vibefy playlists to YouTube", |ui| {
                                ui.small("Keep an unlisted YouTube copy updated with new songs.");
                                for collection in app.addons.collections.iter().filter(|c|library::owned(&c.source)) {
                                    let mut enabled=app.settings.playlist_backups.get(&collection.source)==Some(scope);
                                    if ui.checkbox(&mut enabled,&collection.title).changed() {
                                        action=Some(if enabled { Edit::SaveBackup(collection.source.clone()) } else { Edit::StopBackup(collection.source.clone()) });
                                    }
                                }
                            });
                        }
                    }
                    ("Done",true)
                }
                Dialog::New{name,backup}=>{
                    playlist_preview(ui,app,if name.trim().is_empty(){"Your new playlist"}else{name.trim()},"Vibefy playlist · This device");
                    ui.label(egui::RichText::new("PLAYLIST NAME").size(10.5).strong().color(p.secondary));
                    text_field(ui,&p,name,"e.g. Late night drive",100);
                    ui.label(egui::RichText::new("Add songs from search with Add to Vibefy playlist.").size(12.0).color(p.secondary));
                    backup_option(app,ui,backup);
                    ("Create playlist",crate::playlist_tools::valid_title(name))
                }
                Dialog::SoundCloud(url)=>{
                    ui.label(egui::RichText::new("Import a public SoundCloud playlist. Your original stays unchanged.").color(p.secondary));
                    ui.label(egui::RichText::new("PLAYLIST LINK").size(10.5).strong().color(p.secondary));
                    text_field(ui,&p,url,"https://soundcloud.com/artist/sets/playlist",500);
                    let valid=crate::addons::soundcloud_set_url(url).is_some();
                    if !valid && !url.trim().is_empty(){ui.colored_label(p.warning,"Use the full public link containing /sets/.");}
                    let busy=app.personal.tasks.values().any(|t|!t.backup);
                    if busy {ui.spinner();}
                    ("Import playlist", valid&&!busy)
                }
                Dialog::Import{youtube,url,backup}=>{
                    ui.label(egui::RichText::new(if *youtube{"Add the songs from a YouTube playlist to your library."}else{"Bring a public Spotify playlist into Vibefy. No Spotify login needed."}).color(p.secondary));
                    egui::Frame::new().fill(p.accent.gamma_multiply(0.07)).stroke(egui::Stroke::new(1.0,p.accent.gamma_multiply(0.2))).corner_radius(MENU_CONTROL_RADIUS).inner_margin(12.0).show(ui,|ui| {
                        ui.label(egui::RichText::new(if *youtube{"Public or unlisted playlist link"}else{"Public Spotify playlists only"}).strong().color(p.text));
                        ui.add(egui::Label::new(egui::RichText::new(if *youtube{"Connect YouTube to import a private playlist."}else{"Set the playlist to public in Spotify, then paste its link."}).size(12.0).color(p.secondary)).wrap());
                    });
                    ui.label(egui::RichText::new("PLAYLIST LINK").size(10.5).strong().color(p.secondary));
                    text_field(ui,&p,url,if *youtube{"https://www.youtube.com/playlist?list=…"}else{"https://open.spotify.com/playlist/…"},1000);
                    let valid=if *youtube{crate::addons::playlist_url(url).is_ok()}else{library::spotify_id(url).is_some()};
                    if !url.trim().is_empty()&&!valid {ui.label(egui::RichText::new("Paste a complete playlist link from the selected service.").size(12.0).color(p.warning));}
                    backup_option(app,ui,backup);
                    ui.label(egui::RichText::new("The original playlist stays unchanged.").size(11.5).color(p.secondary));
                    let busy=app.personal.tasks.values().any(|p|!p.backup);
                    if busy {ui.horizontal(|ui|{ui.add(egui::Spinner::new().size(16.0));ui.label("Importing playlist… You can close this window.");});}
                    ("Import playlist",valid&&!busy)
                }
                Dialog::Rename{source,name,cover}=>{
                    let subtitle=app.source_collection(source).map(|c|format!("{} songs",c.tracks.len())).unwrap_or_default();
                    playlist_preview(ui,app,if name.trim().is_empty(){"Playlist name"}else{name.trim()},&subtitle);
                    ui.label(egui::RichText::new("PLAYLIST NAME").size(10.5).strong().color(p.secondary));
                    text_field(ui,&p,name,"Playlist name",100);
                    ui.label(egui::RichText::new("PLAYLIST COVER").size(10.5).strong().color(p.secondary));
                    if theme::pill_button(ui,&p,"Choose image from PC",false).clicked() {
                        action = Some(Edit::Cover(source.clone(), false));
                    }
                    ui.small("JPG, PNG or WebP · Uploaded to your account. Anyone with the artwork link can view it.");
                    if crate::library_covers::valid(cover) {
                        if ui.button("Remove cover").clicked() { action = Some(Edit::Cover(source.clone(), true)); }
                        if ui.button("Copy artwork link").clicked() { ui.ctx().copy_text(cover.clone()); }
                    } else { text_field(ui,&p,cover,"Optional artwork URL",600); }
                    let valid_cover=cover.trim().is_empty()||crate::addons::safe_art_url(cover.trim());
                    if !valid_cover {ui.small("Use a direct HTTPS link from a supported artwork host.");}
                    ("Save details",crate::playlist_tools::valid_title(name)&&valid_cover)
                }
                Dialog::Delete(source)=>{
                    if let Some(c)=app.source_collection(source){playlist_preview(ui,app,&c.title,&format!("{} songs",c.tracks.len()));}
                    ui.label("Remove this playlist from Vibefy on this device? Spotify playlists, YouTube copies and exported backup files are kept.");
                    ("Remove local copy",true)
                }
            };
            if let Some(message)=&app.personal.message {ui.add(egui::Label::new(egui::RichText::new(message).color(p.secondary).size(12.0)).wrap());}
            (primary,enabled)
        }).inner;
            ui.add_space(6.0); ui.separator(); ui.add_space(6.0);
            ui.horizontal(|ui| {
                if !matches!(dialog,Dialog::YouTube) && dialog_button(ui,&p,"Cancel",false,true,86.0).clicked(){action=Some(Edit::Close);}
                let room=ui.available_width();
                if dialog_button(ui,&p,primary,true,enabled,room).clicked(){
                    action=Some(match &dialog {
                        Dialog::SoundCloud(url)=>Edit::ImportSoundCloud(url.clone()),
                        Dialog::YouTube=>Edit::Close,
                        Dialog::New{name,backup}=>Edit::Create{name:name.clone(),backup:*backup},
                        Dialog::Import{youtube,url,backup}=>Edit::Import{youtube:*youtube,url:url.clone(),backup:*backup},
                        Dialog::Rename{source,name,cover}=>Edit::Rename{source:source.clone(),name:name.clone(),cover:cover.clone()},
                        Dialog::Delete(source)=>Edit::Delete(source.clone()),
                    });
                }
            });
    });
    app.personal.dialog = Some(dialog);
    if response.should_close() {
        action = Some(Edit::Close);
    }
    if let Some(action) = action {
        send(app, action);
    }
}

fn listening_stats_dialog(app: &mut App, ctx: &egui::Context) {
    let p = app.palette;
    let mut close = false;
    let response = egui::Modal::new(egui::Id::new("listening-stats"))
        .frame(
            egui::Frame::new()
                .fill(p.panel)
                .stroke(egui::Stroke::new(1.0, p.outline))
                .corner_radius(MENU_RADIUS)
                .inner_margin(16.0),
        )
        .show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 72.0).clamp(200.0, 380.0));
            menu_header(ui, &p, "Listening stats", Icon::AudioLines);
            ui.add_space(10.0);
            let stats = app
                .personal
                .stats
                .as_ref()
                .filter(|(scope, _)| app.personal.scope.as_ref() == Some(scope))
                .filter(|_| app.personal.observed == Some(app.music_accounts_serial[0]));
            if !app.music_accounts[0].connected {
                ui.label("Connect YouTube to see your private listening stats.");
            } else if let Some((_, Ok(stats))) = stats {
                let cloud = app.personal.stats_cloud.as_ref();
                let minutes =
                    cloud.map_or(stats.milliseconds / 60_000, |totals| totals.seconds / 60);
                let values = [
                    (
                        "Time listened",
                        format!("{} hr {} min", minutes / 60, minutes % 60),
                    ),
                    (
                        "Most played playlist",
                        cloud
                            .map_or_else(
                                || crate::listening_stats::Stats::top(&stats.playlists),
                                |data| data.playlist.as_deref().unwrap_or("—"),
                            )
                            .into(),
                    ),
                    (
                        "Most played song",
                        cloud
                            .map_or_else(
                                || crate::listening_stats::Stats::top(&stats.tracks),
                                |data| data.track.as_deref().unwrap_or("—"),
                            )
                            .into(),
                    ),
                    (
                        "Most played artist",
                        cloud
                            .map_or_else(
                                || crate::listening_stats::Stats::top(&stats.artists),
                                |data| data.artist.as_deref().unwrap_or("—"),
                            )
                            .into(),
                    ),
                    (
                        "Plays",
                        cloud.map_or(stats.plays, |data| data.plays).to_string(),
                    ),
                    (
                        "Unique songs",
                        cloud
                            .map_or(stats.tracks.len(), |data| data.songs)
                            .to_string(),
                    ),
                    (
                        "Playlists listened to",
                        cloud
                            .map_or(stats.playlists.len(), |data| data.playlists)
                            .to_string(),
                    ),
                ];
                let (time_label, time) = &values[0];
                egui::Frame::new()
                    .fill(p.accent.gamma_multiply(0.13))
                    .inner_margin(12)
                    .corner_radius(MENU_CONTROL_RADIUS)
                    .show(ui, |ui| {
                        ui.set_min_width((ui.available_width() - 2.0).max(0.0));
                        ui.small(*time_label);
                        theme::text(ui, time, theme::bold(26.0), p.text);
                    });
                for (label, value) in &values[1..4] {
                    ui.add_space(3.0);
                    ui.small(*label);
                    ui.label(egui::RichText::new(value).strong().color(p.text));
                }
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    for (label, value) in &values[4..] {
                        egui::Frame::new()
                            .fill(p.surface)
                            .corner_radius(8)
                            .inner_margin(7)
                            .show(ui, |ui| {
                                ui.vertical(|ui| {
                                    ui.strong(value);
                                    ui.small(*label);
                                });
                            });
                    }
                });
                ui.add_space(6.0);
                if let Some(status) = &app.personal.stats_status {
                    ui.label(status);
                }
                if cloud.is_some() {
                    theme::text(
                        ui,
                        "Synced across devices",
                        theme::regular(12.0),
                        p.secondary,
                    );
                } else if app.personal.stats_google_ready {
                    if app.personal.stats_status.is_none() {
                        ui.label("Syncing listening stats…");
                    }
                } else if app.stats_request_pending() {
                    ui.label("Checking sync status…");
                } else {
                    ui.small(
                        "Manage Google access in the YouTube menu to sync your listening stats.",
                    );
                    if let Some(message) = &app.music_accounts[0].message {
                        ui.label(message);
                    }
                }
            } else if let Some((_, Err(error))) = stats {
                ui.label(error);
            } else {
                ui.label(if app.music_accounts[0].busy {
                    "Finish signing in with Google in your browser."
                } else {
                    "Waiting for YouTube account verification."
                });
                if let Some(error) = app.music_accounts[0]
                    .message
                    .as_deref()
                    .or(app.personal.message.as_deref())
                {
                    ui.label(error);
                }
            }
            ui.add_space(12.0);
            close = theme::pill_button(ui, &p, "Close", false).clicked();
        });
    if close || response.should_close() {
        send(app, Edit::CloseStats);
    }
}
fn playlist_preview(ui: &mut egui::Ui, app: &App, title: &str, subtitle: &str) {
    let p = app.palette;
    egui::Frame::new()
        .fill(p.surface)
        .corner_radius(MENU_CONTROL_RADIUS)
        .inner_margin(12.0)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) =
                    ui.allocate_exact_size(egui::Vec2::splat(58.0), egui::Sense::hover());
                ui.painter()
                    .rect_filled(rect, 9.0, super::blend(p.surface, p.accent, 0.16));
                theme::paint_icon(ui, Icon::Music, rect, 26.0, p.accent);
                ui.add_space(5.0);
                ui.vertical(|ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(title)
                                .font(theme::semibold(16.0))
                                .color(p.text),
                        )
                        .truncate(),
                    );
                    ui.label(egui::RichText::new(subtitle).size(11.5).color(p.secondary));
                });
            });
        });
}
fn text_field(ui: &mut egui::Ui, p: &theme::Palette, value: &mut String, hint: &str, limit: usize) {
    egui::Frame::new()
        .fill(p.surface)
        .stroke(egui::Stroke::new(1.0, p.outline))
        .corner_radius(MENU_CONTROL_RADIUS)
        .inner_margin(egui::Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::singleline(value)
                    .hint_text(hint)
                    .char_limit(limit)
                    .font(theme::regular(15.0))
                    .frame(egui::Frame::NONE)
                    .desired_width(ui.available_width()),
            );
        });
}
fn dialog_button(
    ui: &mut egui::Ui,
    p: &theme::Palette,
    label: &str,
    primary: bool,
    enabled: bool,
    width: f32,
) -> egui::Response {
    ui.add_enabled_ui(enabled, |ui| {
        let (rect, r) =
            ui.allocate_exact_size(egui::vec2(width.max(60.0), 42.0), egui::Sense::click());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
        let text = if !enabled {
            p.dim
        } else if primary {
            p.on_accent
        } else {
            p.text
        };
        let fill = if primary && enabled {
            if r.hovered() {
                p.accent_hover
            } else {
                p.accent
            }
        } else if r.hovered() {
            p.surface_hover
        } else {
            p.surface
        };
        if theme::studio::Finish::current(ui) == theme::studio::Finish::Glass {
            theme::studio::lens(ui, rect, MENU_CONTROL_RADIUS as f32, fill, fill.lerp_to_gamma(p.accent, 0.08));
        } else {
            ui.painter().rect_filled(rect, MENU_CONTROL_RADIUS, fill);
        }
        if !primary || !enabled {
            ui.painter().rect_stroke(
                rect,
                MENU_CONTROL_RADIUS,
                egui::Stroke::new(1.0, p.outline),
                egui::StrokeKind::Inside,
            );
        }
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            theme::semibold(13.0),
            text,
        );
        theme::focus_ring(ui, &r);
        r
    })
    .inner
}
fn backup_option(app: &App, ui: &mut egui::Ui, backup: &mut bool) {
    let p = app.palette;
    ui.add_space(4.0);
    if app.music_accounts[0].connected && app.personal.scope.is_some() {
        egui::Frame::new()
            .fill(if *backup {
                p.accent.gamma_multiply(0.06)
            } else {
                p.surface
            })
            .stroke(egui::Stroke::new(
                1.0,
                if *backup {
                    p.accent.gamma_multiply(0.35)
                } else {
                    p.outline
                },
            ))
            .corner_radius(MENU_CONTROL_RADIUS)
            .inner_margin(12.0)
            .show(ui, |ui| {
                ui.scope(|ui| {
                    let selected = *backup;
                    let style = ui.style_mut();
                    style.spacing.icon_width = 20.0;
                    style.spacing.icon_width_inner = 12.0;
                    style.visuals.override_text_color = Some(p.text);
                    for (visuals, border) in [
                        (&mut style.visuals.widgets.inactive, p.secondary),
                        (&mut style.visuals.widgets.hovered, p.accent),
                        (&mut style.visuals.widgets.active, p.accent),
                    ] {
                        visuals.corner_radius = egui::CornerRadius::same(4);
                        visuals.bg_fill = if selected { p.accent } else { p.window };
                        visuals.bg_stroke = egui::Stroke::new(1.5, border);
                        visuals.fg_stroke =
                            egui::Stroke::new(2.0, if selected { p.on_accent } else { p.text });
                    }
                    let response = ui.checkbox(backup, "Also save to my YouTube account");
                    theme::focus_ring(ui, &response);
                });
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(if *backup {
                            "Creates an unlisted copy. Anyone with its link can view it."
                        } else {
                            "Optional. Your complete playlist is always saved on this device."
                        })
                        .size(11.5)
                        .color(p.secondary),
                    )
                    .wrap(),
                );
            });
    } else {
        *backup = false;
    }
    ui.add(egui::Label::new(egui::RichText::new("Export backup on Home saves your playlists as a small file. Music files and account credentials are never included.").size(11.5).color(p.secondary)).wrap());
}

fn checked_option(
    ui: &mut egui::Ui,
    p: &theme::Palette,
    value: &mut bool,
    label: &str,
) -> egui::Response {
    ui.scope(|ui| {
        let selected = *value;
        let style = ui.style_mut();
        style.spacing.icon_width = 20.0;
        style.spacing.icon_width_inner = 12.0;
        for (visuals, border) in [
            (&mut style.visuals.widgets.inactive, p.secondary),
            (&mut style.visuals.widgets.hovered, p.accent),
            (&mut style.visuals.widgets.active, p.accent),
        ] {
            visuals.corner_radius = egui::CornerRadius::same(4);
            visuals.bg_fill = if selected { p.accent } else { p.window };
            visuals.bg_stroke = egui::Stroke::new(1.5, border);
            visuals.fg_stroke = egui::Stroke::new(2.0, if selected { p.on_accent } else { p.text });
        }
        let response = ui.checkbox(value, label);
        theme::focus_ring(ui, &response);
        response
    })
    .inner
}

fn phone_qr(ui: &mut egui::Ui, panel: &crate::playlist_share::Panel) {
    let id = egui::Id::new("vibefy-phone-qr-texture");
    let texture = ui
        .ctx()
        .data(|data| data.get_temp::<(String, egui::TextureHandle)>(id))
        .filter(|(url, _)| url == &panel.url)
        .map(|(_, texture)| texture)
        .unwrap_or_else(|| {
            let size = [panel.qr.width() as usize, panel.qr.height() as usize];
            let pixels = egui::ColorImage::from_rgba_unmultiplied(size, panel.qr.as_raw());
            let texture =
                ui.ctx()
                    .load_texture("vibefy-phone-qr", pixels, egui::TextureOptions::NEAREST);
            ui.ctx()
                .data_mut(|data| data.insert_temp(id, (panel.url.clone(), texture.clone())));
            texture
        });
    ui.vertical_centered(|ui| {
        egui::Frame::new()
            .fill(egui::Color32::from_rgb(5, 24, 35))
            .stroke(egui::Stroke::new(
                1.5,
                egui::Color32::from_rgb(32, 210, 185),
            ))
            .corner_radius(MENU_RADIUS)
            .inner_margin(12.0)
            .show(ui, |ui| {
                ui.add(
                    egui::Image::new((texture.id(), egui::Vec2::splat(244.0)))
                        .corner_radius(8)
                        .alt_text("Scan the Vibefy playlist QR code"),
                );
            });
    });
}

pub fn phone_dialog(app: &mut App, ctx: &egui::Context) {
    if !app.personal.phone_dialog {
        return;
    }
    let palette = app.palette;
    let panel = app.personal.phone_panel.clone();
    let busy = app
        .personal
        .tasks
        .values()
        .any(|task| task.fingerprint.starts_with("phone-"));
    let mut action = None;
    let response = egui::Modal::new(egui::Id::new("playlist-phone-share"))
        .frame(egui::Frame::new().fill(palette.panel)
            .stroke(egui::Stroke::new(1.0, palette.outline))
            .corner_radius(MENU_RADIUS).inner_margin(16.0))
        .show(ctx, |ui| {
            ui.set_width(350.0);
            theme::text(ui, "Your playlist, on your phone", theme::semibold(22.0), palette.text);
            ui.add_space(8.0);
            ui.label(egui::RichText::new(&app.personal.phone_status).color(palette.secondary));
            if busy {
                ui.spinner();
            }
            if let Some(panel) = &panel {
                ui.add_space(14.0);
                phone_qr(ui, panel);
                ui.add_space(10.0);
                ui.vertical_centered(|ui| {
                    ui.label(egui::RichText::new(&panel.title).strong().size(17.0));
                    ui.small(format!("{:.1} KiB · playlist information only · no audio",
                        panel.bytes as f32 / 1024.0));
                });
                ui.add_space(12.0);
                if panel.unresolved > 0 {
                    let pending = if panel.unresolved == 1 { "song still needs" } else { "songs still need" };
                    ui.small(format!("{} {pending} a recording match on your phone.", panel.unresolved));
                }
                ui.label("Anyone with this link can view the playlist. Desktop changes sync to your phone. Inactive links expire after 90 days.");
                ui.add_space(12.0);
                ui.horizontal_wrapped(|ui| {
                    if theme::pill_button(ui, &palette, "Copy playlist link", false).clicked() {
                        ctx.copy_text(panel.url.clone());
                    }
                    ui.add_enabled_ui(!busy, |ui| {
                        if theme::pill_button(ui, &palette, "Disable sharing", false).clicked() {
                            action = Some(Edit::PhoneShare { source: panel.source.clone(), revoke: true });
                        }
                    });
                });
            }
            ui.add_space(8.0);
            if theme::pill_button(ui, &palette, "Done", true).clicked() {
                action = Some(Edit::PhoneClose);
            }
        });
    if response.should_close() {
        action = Some(Edit::PhoneClose);
    }
    if let Some(action) = action {
        send(app, action);
    }
}
