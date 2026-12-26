//! The Spotify Connect device picker.

use egui::{Align, CornerRadius, Layout, Rect, Sense, pos2, vec2};
use fastframe_audio::DeviceInfo;

use crate::api::models::Device;
use crate::app::App;
use crate::i18n::gettext;
use crate::model::Action;
use crate::theme::{self, Icon};

pub const BUTTON_RECT_ID: &str = "devices-button-rect";

enum OutputRow {
    Device(Device),
    Receiver(crate::zeroconf::Receiver),
}

impl OutputRow {
    /// Spotify's transfer identity, used to keep the active output first.
    fn identity(&self) -> Option<&str> {
        match self {
            Self::Device(device) => device.id.as_deref(),
            Self::Receiver(receiver) => receiver.device_id.as_deref(),
        }
    }

    /// The display label used only after selection history ties.
    fn name(&self) -> &str {
        match self {
            Self::Device(device) => &device.name,
            Self::Receiver(receiver) => &receiver.name,
        }
    }

    /// A stable UI identity even while nearby rows are inserted or reordered.
    fn widget_key(&self) -> String {
        match self {
            Self::Device(device) => format!("connect:{:?}:{}", device.id, device.name),
            Self::Receiver(receiver) => format!(
                "receiver:{}:{}:{}",
                receiver.cast, receiver.address, receiver.port
            ),
        }
    }

    /// Cast preference identity is distinct from its name-derived transfer ID.
    fn preference_key(&self) -> Option<String> {
        match self {
            Self::Device(device) => device.id.clone(),
            Self::Receiver(receiver) => receiver.preference_key(),
        }
    }
}

/// Active output first, then account-scoped frequency, recency and stable ties.
fn rank_outputs(
    rows: &mut [OutputRow],
    history: &crate::device_history::DeviceHistory,
    account: Option<&str>,
    active: Option<&str>,
) {
    rows.sort_by_cached_key(|row| {
        (
            row.identity().is_none_or(|id| Some(id) != active),
            history.rank(account, row.preference_key().as_deref()),
            row.name().to_lowercase(),
            row.widget_key(),
        )
    });
}

fn receiver_is_listed(receiver: &crate::zeroconf::Receiver, devices: &[Device]) -> bool {
    devices
        .iter()
        .any(|device| match receiver.device_id.as_deref() {
            Some(id) => device.id.as_deref() == Some(id),
            None => device.name == receiver.name,
        })
}

fn name_devices(devices: &mut [Device], receivers: &[crate::zeroconf::Receiver]) {
    for device in devices {
        if device.id.is_some()
            && let Some(receiver) = receivers
                .iter()
                .find(|receiver| receiver.device_id == device.id)
        {
            device.name.clone_from(&receiver.name);
        }
    }
}

pub fn device_icon(kind: &str) -> Icon {
    match kind.to_ascii_lowercase().as_str() {
        "computer" => Icon::Laptop,
        "smartphone" => Icon::Smartphone,
        "tablet" => Icon::Tablet,
        "tv" => Icon::Tv,
        "game_console" => Icon::Gamepad,
        "automobile" => Icon::Car,
        "cast_video" | "cast_audio" | "castaudio" | "castvideo" => Icon::Cast,
        "smartwatch" => Icon::Watch,
        "avr" | "stb" | "audio_dongle" => Icon::Monitor,
        _ => Icon::Speaker,
    }
}

/// A row offering to authorize local playback on this computer.
fn enable_playback_row(app: &mut App, ui: &mut egui::Ui) {
    use egui::{Rect, Sense, Vec2, pos2, vec2};
    let palette = app.palette;
    let authorizing = matches!(
        app.local_playback,
        crate::backend::LocalPlayback::Authorizing
            | crate::backend::LocalPlayback::Connecting
            | crate::backend::LocalPlayback::WaitingForNetwork
    );
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click());
    if response.hovered() && !authorizing {
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(6), palette.surface_hover);
    }
    let icon_rect =
        Rect::from_center_size(pos2(rect.left() + 24.0, rect.center().y), Vec2::splat(22.0));
    Icon::Laptop
        .image(palette.text, 22.0)
        .paint_at(ui, icon_rect);
    let painter = ui.painter().with_clip_rect(rect);
    painter.text(
        pos2(rect.left() + 48.0, rect.center().y - 9.0),
        egui::Align2::LEFT_CENTER,
        // Translators: {name} is the name this computer uses in Spotify Connect.
        gettext(app.locale, "{name} (this computer - YouTube)")
            .replace("{name}", &app.settings.device_name),
        theme::medium(14.0),
        palette.text,
    );
    painter.text(
        pos2(rect.left() + 48.0, rect.center().y + 10.0),
        egui::Align2::LEFT_CENTER,
        if authorizing {
            gettext(app.locale, "Setting upâ€¦")
        } else {
            gettext(app.locale, "Enable YouTube playback")
        },
        theme::regular(12.0),
        palette.accent,
    );
    if authorizing {
        let mut spin = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(Rect::from_center_size(
                    pos2(rect.right() - 18.0, rect.center().y),
                    Vec2::splat(20.0),
                ))
                .layout(egui::Layout::centered_and_justified(
                    egui::Direction::LeftToRight,
                )),
        );
        theme::spinner(&mut spin, 16.0, palette.accent);
    }
    if response.clicked() && !authorizing {
        app.actions.push(Action::EnablePlayback);
    }
    ui.painter().hline(
        rect.x_range().shrink(6.0),
        rect.bottom(),
        egui::Stroke::new(1.0, palette.outline),
    );
    ui.add_space(4.0);
}

/// A receiver announced on the local network but not yet in the account.
/// Choosing it hands over the account, after which it behaves like any other
/// Spotify Connect device.
fn receiver_row(app: &mut App, ui: &mut egui::Ui, receiver: &crate::zeroconf::Receiver) {
    use egui::{Rect, Sense, Vec2, pos2, vec2};
    let palette = app.palette;
    let activating = app.activating_receiver.as_deref() == Some(receiver.name.as_str());
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click());
    if response.hovered() && !activating {
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(6), palette.surface_hover);
    }
    let icon_rect =
        Rect::from_center_size(pos2(rect.left() + 24.0, rect.center().y), Vec2::splat(22.0));
    let icon = if receiver.cast {
        Icon::Cast
    } else {
        Icon::Speaker
    };
    icon.image(palette.text, 22.0).paint_at(ui, icon_rect);
    let painter = ui.painter().with_clip_rect(rect);
    crate::bidi::paint_line(
        &painter,
        rect.left() + 48.0,
        rect.right() - 12.0,
        rect.center().y - 9.0,
        &receiver.name,
        theme::medium(14.0),
        palette.text,
    );
    painter.text(
        pos2(rect.left() + 48.0, rect.center().y + 10.0),
        egui::Align2::LEFT_CENTER,
        if activating {
            gettext(app.locale, "Connectingâ€¦")
        } else {
            gettext(app.locale, "On your network, click to connect")
        },
        theme::regular(12.0),
        palette.secondary,
    );
    if activating {
        let mut spin = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(Rect::from_center_size(
                    pos2(rect.right() - 18.0, rect.center().y),
                    Vec2::splat(20.0),
                ))
                .layout(egui::Layout::centered_and_justified(
                    egui::Direction::LeftToRight,
                )),
        );
        theme::spinner(&mut spin, 16.0, palette.accent);
    }
    if response.clicked() && !activating {
        app.actions
            .push(Action::ActivateReceiver(Box::new(receiver.clone())));
    }
}

/// The name to show for the saved output: the listed device whose id it
/// is, or whose name an older build saved; otherwise what was saved.
fn saved_output_name<'a>(saved: &'a str, devices: &'a [DeviceInfo]) -> &'a str {
    devices
        .iter()
        .find(|device| device.id.as_str() == saved)
        .or_else(|| devices.iter().find(|device| device.name == saved))
        .map_or(saved, |device| device.name.as_str())
}

/// Where this computer plays: the system's default output or a device,
/// shown by name and saved by its id in `audio_device` (#963). Choosing one
/// restarts local playback on it. Listed only when asked, so the popup
/// opens at once; a saved device lists them once, for its name.
fn output_picker(app: &mut App, ui: &mut egui::Ui, show_separator: bool) {
    let palette = app.palette;
    let locale = app.locale;
    let open_id = ui.make_persistent_id("audio-output-open");
    let mut open = ui.data(|data| data.get_temp::<bool>(open_id).unwrap_or(true));
    if show_separator {
        super::widgets::menu_separator(ui, &palette);
    }
    let system_default = gettext(locale, "System default").into_owned();
    let label = gettext(locale, "Audio output");
    let current = app.settings.audio_device.clone();
    if matches!(app.output_devices, crate::model::Loadable::NotLoaded) {
        app.actions.push(Action::ListOutputDevices);
    }
    let listed = app.output_devices.get().map_or(&[][..], Vec::as_slice);
    let current_name = current
        .as_deref()
        .map(|saved| saved_output_name(saved, listed).to_string());
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label.as_ref()));
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(6), palette.surface_hover);
    }
    Icon::Volume2.image(palette.secondary, 18.0).paint_at(
        ui,
        Rect::from_center_size(
            pos2(rect.left() + 24.0, rect.center().y),
            egui::Vec2::splat(18.0),
        ),
    );
    let painter = ui.painter().with_clip_rect(rect);
    painter.text(
        pos2(rect.left() + 48.0, rect.center().y - 8.0),
        egui::Align2::LEFT_CENTER,
        label.as_ref(),
        theme::medium(13.0),
        palette.text,
    );
    crate::bidi::paint_line(
        &painter,
        rect.left() + 48.0,
        rect.right() - 36.0,
        rect.center().y + 9.0,
        current_name.as_deref().unwrap_or(&system_default),
        theme::regular(12.0),
        palette.secondary,
    );
    if open {
        Icon::ChevronUp
    } else {
        Icon::ChevronDown
    }
    .image(palette.secondary, 16.0)
    .paint_at(
        ui,
        Rect::from_center_size(
            pos2(rect.right() - 18.0, rect.center().y),
            egui::Vec2::splat(16.0),
        ),
    );
    if response.clicked() {
        open = !open;
        if open {
            app.actions.push(Action::ListOutputDevices);
        }
    }
    ui.data_mut(|data| data.insert_temp(open_id, open));
    if !open {
        return;
    }
    match &app.output_devices {
        crate::model::Loadable::Loaded(devices) => {
            // The saved device's row: by its id, or by the name an older
            // build saved.
            let chosen = current.as_deref().and_then(|saved| {
                devices
                    .iter()
                    .position(|device| device.id.as_str() == saved)
                    .or_else(|| devices.iter().position(|device| device.name == saved))
            });
            let mut choices: Vec<(Option<String>, String, bool)> =
                vec![(None, system_default.clone(), current.is_none())];
            choices.extend(devices.iter().enumerate().map(|(index, device)| {
                (
                    Some(device.id.as_str().to_string()),
                    device.name.clone(),
                    chosen == Some(index),
                )
            }));
            // A saved device that is unplugged stays listed, so the choice
            // shows and can be changed.
            if let Some(saved) = current.as_ref().filter(|_| chosen.is_none()) {
                choices.push((Some(saved.clone()), saved.clone(), true));
            }
            // As tall as its rows, up to six; the popup grows upwards from
            // the button, so the list asks for its height rather than taking
            // what last frame's popup left below it.
            let height = (choices.len() as f32 * 34.0).min(204.0);
            egui::ScrollArea::vertical()
                .id_salt("audio-outputs")
                .max_height(height)
                .min_scrolled_height(height)
                .show(ui, |ui| {
                    for (choice, name, selected) in choices {
                        if super::widgets::menu_item(
                            ui,
                            &palette,
                            Some(if selected { Icon::Check } else { Icon::Speaker }),
                            &name,
                        ) && !selected
                        {
                            app.actions.push(Action::SetAudioDevice(choice));
                        }
                    }
                });
        }
        crate::model::Loadable::Failed(_) => {
            theme::subtle(
                ui,
                &palette,
                &gettext(locale, "Couldn't list this computer's audio outputs."),
            );
        }
        _ => {
            theme::subtle(ui, &palette, &gettext(locale, "Finding audio outputsâ€¦"));
        }
    }
}

pub fn popup(app: &mut App, ctx: &egui::Context) {
    if !app.show_devices {
        return;
    }
    let palette = app.palette;
    let locale = app.locale;
    let button = ctx
        .data(|data| data.get_temp::<Rect>(egui::Id::new(BUTTON_RECT_ID)))
        .unwrap_or_else(|| Rect::from_min_size(pos2(400.0, 400.0), vec2(0.0, 0.0)));
    let width = 320.0;
    let position = pos2(
        (button.right() - width).max(8.0),
        (button.top() - 12.0).max(8.0),
    );
    let area = egui::Area::new(egui::Id::new("devices-popup"))
        .order(egui::Order::Foreground)
        .fixed_pos(position)
        .pivot(egui::Align2::LEFT_BOTTOM)
        .show(ctx, |ui| {
            super::widgets::menu_frame(&palette).show(ui, |ui| {
                ui.set_width(width);
                ui.horizontal(|ui| {
                    ui.add_space(6.0);
                    theme::text(
                        ui,
                        gettext(locale, "Playback devices").as_ref(),
                        theme::bold(16.0),
                        palette.text,
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if app.devices_loading {
                            theme::spinner(ui, 16.0, palette.accent);
                        } else if theme::icon_button(
                            ui,
                            Icon::Refresh,
                            15.0,
                            palette.secondary,
                            palette.text,
                            &gettext(locale, "Refresh"),
                        )
                        .clicked()
                        {
                            app.actions.push(Action::RefreshDevices);
                        }
                    });
                });
                ui.add_space(4.0);
                let max_height = (position.y - ctx.content_rect().top() - 54.0).clamp(52.0, 525.0);
                crate::autoscroll::show(
                    ui,
                    egui::ScrollArea::vertical()
                        .id_salt("connect-device-list")
                        .min_scrolled_height(max_height)
                        .max_height(max_height),
                    egui::Vec2b::new(false, true),
                    |ui| {
                        let local_id = app.local_device_id.clone();
                        let mut devices: Vec<Device> = app.devices.clone();
                        let active_id = match app.target() {
                            crate::app::Target::Local => local_id.clone(),
                            crate::app::Target::Remote(id) => id,
                        };
                        // Spotify leaves a Sonos out of its list; it is offered from
                        // the network instead and driven over Connect.
                        for receiver in &app.receivers {
                            let listed = devices
                                .iter()
                                .any(|device| device.id.is_some() && device.id == receiver.device_id);
                            if !listed
                                && let Some(row) =
                                    crate::sonos::device_row(receiver, receiver.device_id == active_id)
                            {
                                devices.push(row);
                            }
                        }
                        name_devices(&mut devices, &app.receivers);
                        let mut seen = std::collections::HashSet::new();
                        devices
                            .retain(|device| device.id.as_ref().is_none_or(|id| seen.insert(id.clone())));

                        // Receivers on the network that Spotify has not listed yet.
                        // They are real speakers the user can see in the official
                        // client, so offering them here is the whole point.
                        let waiting: Vec<crate::zeroconf::Receiver> = app
                            .receivers
                            .iter()
                            .filter(|receiver| !receiver_is_listed(receiver, &devices))
                            .cloned()
                            .collect();

                        let mut rows: Vec<_> = devices
                            .into_iter()
                            .map(OutputRow::Device)
                            .chain(waiting.into_iter().map(OutputRow::Receiver))
                            .collect();
                        rank_outputs(
                            &mut rows,
                            &app.device_history,
                            app.user_id(),
                            active_id.as_deref(),
                        );

                        if !rows.is_empty() {
                            if !app.local_ready {
                                enable_playback_row(app, ui);
                            }

                            for row in &rows {
                                ui.push_id(row.widget_key(), |ui| {
                                    let OutputRow::Device(device) = row else {
                                        if let OutputRow::Receiver(receiver) = row {
                                            receiver_row(app, ui, receiver);
                                        }
                                        return;
                                    };
                                    let is_local = device.id.is_some() && device.id == local_id;
                                    let active = device.id.is_some() && device.id == active_id;
                                    let name = if is_local {
                                        gettext(locale, "{name} (this computer - YouTube)")
                                            .replace("{name}", &device.name)
                                    } else {
                                        device.name.clone()
                                    };
                                    let (rect, response) = ui.allocate_exact_size(
                                        vec2(ui.available_width(), 52.0),
                                        Sense::click(),
                                    );
                                    if response.hovered() {
                                        ui.painter().rect_filled(
                                            rect,
                                            CornerRadius::same(6),
                                            palette.surface_hover,
                                        );
                                    }
                                    let color = if active { palette.accent } else { palette.text };
                                    let icon_rect = Rect::from_center_size(
                                        pos2(rect.left() + 24.0, rect.center().y),
                                        egui::Vec2::splat(22.0),
                                    );
                                    device_icon(&device.kind)
                                        .image(color, 22.0)
                                        .paint_at(ui, icon_rect);
                                    let painter = ui.painter().with_clip_rect(rect);
                                    crate::bidi::paint_line(
                                        &painter,
                                        rect.left() + 48.0,
                                        rect.right() - 12.0,
                                        rect.center().y - 9.0,
                                        &name,
                                        theme::medium(14.0),
                                        color,
                                    );
                                    let status = if active {
                                        gettext(locale, "Listening on this device").into_owned()
                                    } else if device.is_restricted {
                                        gettext(locale, "Restricted").into_owned()
                                    } else if is_local {
                                        gettext(locale, "Play here").into_owned()
                                    } else {
                                        device.kind.replace('_', " ")
                                    };
                                    painter.text(
                                        pos2(rect.left() + 48.0, rect.center().y + 10.0),
                                        egui::Align2::LEFT_CENTER,
                                        status,
                                        theme::regular(12.0),
                                        if active {
                                            palette.accent
                                        } else {
                                            palette.secondary
                                        },
                                    );
                                    if active {
                                        let dot = pos2(rect.right() - 16.0, rect.center().y);
                                        ui.painter().circle_filled(dot, 4.0, palette.accent);
                                    }
                                    if response.clicked()
                                        && !active
                                        && let Some(id) = &device.id
                                    {
                                        app.actions.push(Action::Transfer(id.clone()));
                                    }
                                });
                            }
                        }
                        if app.local_ready {
                            output_picker(app, ui, !rows.is_empty());
                        }
                        ui.separator();
                        ui.strong("Vibefy Connect");
                        if app.device_sync.is_some() && ui.button("Disconnect").clicked() {
                            if let Some(session) = &mut app.device_sync {
                                session.disconnecting=Some(std::time::Instant::now());
                            }
                        }
                        let mut renamed = false;
                        if let Some(session) = &mut app.device_sync {
                            ui.horizontal(|ui| {
                                let edit=ui.add(egui::TextEdit::singleline(&mut session.name_input)
                                    .hint_text("This PC").char_limit(32).desired_width(140.));
                                if ui.small_button("Rename").clicked() || (edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
                                    session.rename(&session.name_input.clone());
                                    app.settings.device_name = session.name_input.clone();
                                    renamed = true;
                                }
                            });
                        }
                        if renamed { app.mark_settings_dirty(); }
                        if let Some(session) = &app.device_sync {
                            if session.snapshot().is_none() {
                                ui.small(session.status());
                            }
                            if session.needs_google() && ui.add_enabled(!app.music_accounts[0].busy,
                                egui::Button::new("Open YouTube account")).clicked()
                            {
                                app.actions.push(Action::Personal(crate::personal_library::Action::Show(crate::personal_library::Dialog::YouTube)));
                            }
                            if let Some(snapshot) = session.snapshot() {
                                let state = &snapshot.state;
                                let output = snapshot.devices.iter().find(|device| state.output.as_deref() == Some(&device.id));
                                let local = |device: &crate::device_sync::Device| {
                                    if device.id == session.id { format!("{} (this PC)",device.name) } else { device.name.clone() }
                                };
                                let offline = state.output.is_some() && output.is_none();
                                let message = if offline {
                                    "Previous playback device is offline.".into()
                                } else if let Some(handoff) = &state.handoff {
                                    let target = handoff["device"].as_str().and_then(|id| snapshot.devices.iter().find(|device| device.id == id));
                                    match target {
                                        Some(device) => format!("Moving playback to {}…", local(device)),
                                        None => "Waiting for playback to stop…".into(),
                                    }
                                } else if let Some(device) = output {
                                    let label = if state.playing { "Playing on" } else { "Playback set to" };
                                    format!("{label} {}", local(device))
                                } else {
                                    "Choose where to play.".into()
                                };
                                ui.label(message);
                                if offline && state.handoff.as_ref().is_some_and(|handoff| handoff["device"].is_null()) {
                                    let confirm = ui.id().with(("release-connect-output", &session.id, &state.output));
                                    if ui.data(|data| data.get_temp::<bool>(confirm).unwrap_or(false)) {
                                        ui.small("Confirm audio has stopped on that device.");
                                        if ui.button("Release device").clicked() {
                                            ui.data_mut(|data| data.remove::<bool>(confirm));
                                            session.send_at(state.revision, serde_json::json!({"action":"recover-output","confirmedStopped":true}));
                                        }
                                        if ui.button("Cancel").clicked() {
                                            ui.data_mut(|data| data.remove::<bool>(confirm));
                                        }
                                    } else if ui.button("Release offline device…").clicked() {
                                        ui.data_mut(|data| data.insert_temp(confirm, true));
                                    }
                                }
                                for device in snapshot.devices.iter().filter(|device| state.output.as_deref() != Some(&device.id)) {
                                    let label = format!("Switch to {}", local(device));
                                    if ui.add_enabled(!offline && state.handoff.is_none(), egui::Button::new(label))
                                        .on_hover_text("Move playback and keep your place")
                                        .clicked()
                                    {
                                        session.send_at(state.revision, serde_json::json!({"action":"transfer","device":device.id}));
                                    }
                                }
                                if snapshot.devices.len() == 1 && output.is_some() && state.handoff.is_none() {
                                    ui.small("No other devices online.");
                                }
                            }
                        } else if app.addons.jam.is_some() {
                            ui.small("End Jam to connect devices.");
                        } else if app.music_accounts[0].connected {
                            if ui.add_enabled(app.network_reachable && app.device_sync_account_ready, egui::Button::new("Connect")).clicked() {
                                app.connect_devices();
                            }
                        } else {
                            ui.small("Sign in with the same Google account on your devices.");
                        }
                    },
                );
            });
        });
    let popup_rect = area.response.rect;
    let clicked_outside = ctx.input(|input| {
        input.pointer.any_pressed()
            && input
                .pointer
                .interact_pos()
                .is_some_and(|pos| !popup_rect.contains(pos) && !button.contains(pos))
    });
    if clicked_outside {
        app.show_devices = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_then_frequent_outputs_rank_across_both_kinds_of_row() {
        let mut history = crate::device_history::DeviceHistory::default();
        let cast = crate::zeroconf::Receiver {
            name: "Z speaker".into(),
            device_id: Some("cast-id".into()),
            address: "192.0.2.1".parse().unwrap(),
            port: 8009,
            model: None,
            path: Some("/".into()),
            cast: true,
        };
        history.record("alice", &cast.preference_key().unwrap());
        let mut rows = vec![
            OutputRow::Device(Device {
                id: Some("unknown".into()),
                name: "A phone".into(),
                ..Default::default()
            }),
            OutputRow::Receiver(cast),
            OutputRow::Device(Device {
                id: Some("active".into()),
                name: "Current output".into(),
                ..Default::default()
            }),
        ];
        rank_outputs(&mut rows, &history, Some("alice"), Some("active"));
        assert_eq!(
            rows.iter().map(OutputRow::identity).collect::<Vec<_>>(),
            [Some("active"), Some("cast-id"), Some("unknown")]
        );
        rank_outputs(&mut rows, &history, Some("bob"), Some("active"));
        assert_eq!(
            rows.iter().map(OutputRow::identity).collect::<Vec<_>>(),
            [Some("active"), Some("unknown"), Some("cast-id")]
        );
    }

    #[test]
    fn a_same_named_cast_at_another_address_cannot_inherit_a_preference() {
        let speaker = crate::zeroconf::Receiver {
            name: "Z room".into(),
            device_id: Some("same-name-id".into()),
            address: "192.0.2.1".parse().unwrap(),
            port: 8009,
            model: None,
            path: Some("/".into()),
            cast: true,
        };
        let other = crate::zeroconf::Receiver {
            address: "192.0.2.2".parse().unwrap(),
            ..speaker.clone()
        };
        let mut history = crate::device_history::DeviceHistory::default();
        history.record("alice", &speaker.preference_key().unwrap());
        history.record("alice", "same-name-id");
        let mut rows = vec![
            OutputRow::Receiver(other),
            OutputRow::Device(Device {
                id: Some("phone".into()),
                name: "A phone".into(),
                ..Default::default()
            }),
            OutputRow::Receiver(speaker),
        ];
        rank_outputs(&mut rows, &history, Some("alice"), None);
        assert!(
            matches!(&rows[0], OutputRow::Receiver(row) if row.address == "192.0.2.1".parse::<std::net::IpAddr>().unwrap())
        );
        assert_eq!(rows[1].identity(), Some("phone"));
    }

    #[test]
    fn a_receivers_identity_matches_even_when_its_advertised_name_differs() {
        let receiver = crate::zeroconf::Receiver {
            name: "SpotifyConnect".into(),
            device_id: Some("living-room".into()),
            address: "127.0.0.1".parse().unwrap(),
            port: 80,
            model: None,
            path: Some("/".into()),
            cast: false,
        };
        let mut device = Device {
            id: Some("living-room".into()),
            name: "Living Room".into(),
            ..Default::default()
        };
        assert!(receiver_is_listed(&receiver, &[device.clone()]));
        let mut named = [Device {
            name: "unnamed".into(),
            ..device.clone()
        }];
        name_devices(&mut named, std::slice::from_ref(&receiver));
        assert_eq!(named[0].name, receiver.name);
        assert_eq!(
            named[0].id, device.id,
            "renaming preserves the transfer target"
        );
        device.id = Some("other-room".into());
        device.name = receiver.name.clone();
        assert!(
            !receiver_is_listed(&receiver, &[device]),
            "two identities may have the same name"
        );
    }
}
