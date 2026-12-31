//! The Settings page.

use egui::{Align, CornerRadius, Frame, Layout, Margin, Stroke, Vec2};

use crate::app::App;
use crate::i18n::{gettext, ngettext, pgettext};
use crate::model::{Action, Dialog};
use crate::settings::{LanguageChoice, ThemeChoice};
use crate::theme::{self, Icon, Palette};

use super::widgets;

const PLAYBACK_DIRTY_ID: &str = "playback-settings-dirty";
pub(crate) const PERSONAL_APP_FOCUS_ID: &str = "focus-personal-app-setup";
const SETTINGS_FILTER_ID: &str = "settings-filter";

/// Whether a settings row matches the filter query (case-insensitive).
/// An empty query matches everything, so the page reads exactly as
/// before when the search field is empty.
pub(crate) fn row_matches(needle: &str, title: &str, description: &str) -> bool {
    let needle = needle.trim().to_lowercase();
    if needle.is_empty() {
        return true;
    }
    title.to_lowercase().contains(&needle) || description.to_lowercase().contains(&needle)
}

/// Text shared by section selection and the rendered row. Conditional rows
/// participate only on the platforms and account states where they exist.
struct RowText<'a> {
    title: std::borrow::Cow<'a, str>,
    description: std::borrow::Cow<'a, str>,
    available: bool,
}

impl<'a> RowText<'a> {
    fn new(
        title: impl Into<std::borrow::Cow<'a, str>>,
        description: impl Into<std::borrow::Cow<'a, str>>,
    ) -> Self {
        Self {
            title: title.into(),
            description: description.into(),
            available: true,
        }
    }

    fn when(mut self, available: bool) -> Self {
        self.available = available;
        self
    }

    fn matches(&self, needle: &str, section: &str) -> bool {
        self.available
            && (needle.is_empty()
                || section.to_lowercase().contains(needle)
                || row_matches(needle, &self.title, &self.description))
    }
}

/// The guide to writing a palette file for the themes folder.
const THEMES_GUIDE_URL: &str = "https://spotifast.rocks/settings-and-files/#custom-themes";
/// Saving the equalizer as a named preset, and deleting the saved preset
/// that is in use (#702).
fn eq_preset_controls(app: &mut App, ui: &mut egui::Ui, current: Option<&str>) {
    let palette = app.palette;
    let locale = app.locale;
    let name_id = ui.make_persistent_id("eq-preset-name");
    let mut name = ui.data(|data| data.get_temp::<String>(name_id).unwrap_or_default());
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(8.0);
        let field = Frame::new()
            .fill(palette.surface)
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::symmetric(10, 6))
            .show(ui, |ui| {
                widgets::text_edit(
                    ui,
                    locale,
                    egui::TextEdit::singleline(&mut name)
                        .hint_text(gettext(locale, "Preset name"))
                        .font(theme::regular(14.0))
                        .frame(egui::Frame::NONE)
                        .desired_width(160.0),
                )
            })
            .inner;
        let entered = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
        let ready = !name.trim().is_empty();
        let saved = ui
            .add_enabled_ui(ready, |ui| {
                theme::soft_button(
                    ui,
                    &palette,
                    Some(Icon::Plus),
                    &gettext(locale, "Save preset"),
                    false,
                )
            })
            .inner
            .clicked();
        if ready && (saved || entered) {
            app.actions
                .push(Action::SaveEqPreset(name.trim().to_string()));
            name.clear();
        }
        if let Some(current) = current
            && theme::soft_button(
                ui,
                &palette,
                Some(Icon::Trash),
                // Translators: {name} is the name of an equalizer preset the user saved.
                &gettext(locale, "Delete “{name}”").replace("{name}", current),
                false,
            )
            .clicked()
        {
            app.actions
                .push(Action::DeleteEqPreset(current.to_string()));
        }
    });
    ui.data_mut(|data| data.insert_temp(name_id, name));
}

fn section_matches(needle: &str, title: &str, rows: &[RowText<'_>]) -> bool {
    let needle = needle.trim().to_lowercase();
    rows.iter().any(|row| row.matches(&needle, title))
}

fn filtered_row(
    ui: &mut egui::Ui,
    palette: &Palette,
    needle: &str,
    section: &str,
    row: &RowText<'_>,
    control: impl FnOnce(&mut egui::Ui),
) {
    if row.matches(needle, section) {
        widgets::setting_row(ui, palette, &row.title, &row.description, control);
    }
}

/// `filtered_row` for a control that needs `control_width` points.
fn filtered_row_sized(
    ui: &mut egui::Ui,
    palette: &Palette,
    needle: &str,
    section: &str,
    row: &RowText<'_>,
    control_width: f32,
    control: impl FnOnce(&mut egui::Ui),
) {
    if row.matches(needle, section) {
        widgets::setting_row_sized(
            ui,
            palette,
            &row.title,
            &row.description,
            control_width,
            control,
        );
    }
}

/// Fills a settings slider's rail up to the handle with the accent. The
/// rail keeps the theme's colours and rounding: egui carries that fill past
/// the handle's centre by the widgets' corner radius, so a pill radius here
/// would show the accent beyond the handle.
fn slider_rail_style(style: &mut egui::Style, palette: &Palette) {
    style.visuals.selection.bg_fill = palette.accent;
    style.visuals.slider_trailing_fill = true;
}

/// Shapes a settings slider's value box like the pill-shaped buttons in the
/// other settings rows.
fn slider_value_style(style: &mut egui::Style, palette: &Palette) {
    style.visuals.widgets.inactive.bg_fill = palette.surface;
    style.visuals.widgets.hovered.bg_fill = palette.surface_hover;
    style.visuals.widgets.active.bg_fill = palette.surface_active;
    let pill = CornerRadius::same(14);
    for widget in [
        &mut style.visuals.widgets.inactive,
        &mut style.visuals.widgets.hovered,
        &mut style.visuals.widgets.active,
        &mut style.visuals.widgets.open,
    ] {
        widget.corner_radius = pill;
    }
    style
        .text_styles
        .insert(egui::TextStyle::Button, theme::medium(13.0));
    style.spacing.button_padding = Vec2::new(12.0, 6.0);
}

/// A settings slider with its value box beside it, where egui's own slider
/// would put it. The two are drawn apart so each keeps its own rounding;
/// `slider` and `value` set up each part for `number` over `range`.
fn setting_slider<N: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    palette: &Palette,
    number: &mut N,
    range: std::ops::RangeInclusive<N>,
    slider: impl FnOnce(egui::Slider<'_>) -> egui::Slider<'_>,
    value: impl FnOnce(egui::DragValue<'_>) -> egui::DragValue<'_>,
) -> egui::Response {
    ui.horizontal(|ui| {
        let moved = ui
            .scope(|ui| {
                slider_rail_style(ui.style_mut(), palette);
                ui.add(slider(egui::Slider::new(number, range.clone())).show_value(false))
            })
            .inner;
        let typed = ui
            .scope(|ui| {
                slider_value_style(ui.style_mut(), palette);
                ui.add(value(egui::DragValue::new(number).range(range)))
            })
            .inner;
        moved | typed
    })
    .inner
}

/// Forget the search text, so a flow that lands on a specific row (like
/// the Personal App setup) always finds that row visible and focusable.
pub(crate) fn clear_search(ctx: &egui::Context) {
    ctx.data_mut(|data| data.remove::<String>(egui::Id::new(SETTINGS_FILTER_ID)));
}

/// A frame-rate dial: 30, 60, the screen's rate once known, the current rate
/// and Uncapped. Returns the rate a move lands on.
fn frame_rate_dial(
    ui: &mut egui::Ui,
    palette: &Palette,
    locale: crate::i18n::Locale,
    screen_hz: u32,
    fps: u32,
) -> Option<u32> {
    // The dial stops at the rates worth having and passes
    // through nothing in between, the way a gear lever does.
    let stops = crate::visual_rate::fps_stops(screen_hz, fps);
    let last = stops.len().saturating_sub(1);
    let mut at = stops.iter().position(|rate| *rate == fps).unwrap_or(1);
    let labels: Vec<String> = stops
        .iter()
        .map(|rate| crate::visual_rate::fps_label(locale, *rate, screen_hz))
        .collect();
    let shown = labels.clone();
    let typed = stops.clone();
    let changed = setting_slider(
        ui,
        palette,
        &mut at,
        0..=last,
        |slider| slider.step_by(1.0),
        // A drag moves one stop every twenty points.
        |value| {
            value
                .speed(0.05)
                .custom_formatter(move |value, _| {
                    shown
                        .get((value.round().max(0.0) as usize).min(shown.len() - 1))
                        .cloned()
                        .unwrap_or_default()
                })
                .custom_parser(move |text| {
                    // A rate typed in lands on the nearest stop, since
                    // the stops are all this dial can hold.
                    let text = text.trim().to_lowercase();
                    if text.starts_with("un") {
                        return Some(typed.len().saturating_sub(1) as f64);
                    }
                    let wanted: u32 = text
                        .trim_end_matches("fps")
                        .trim()
                        .split(',')
                        .next()?
                        .trim()
                        .parse()
                        .ok()?;
                    typed
                        .iter()
                        .enumerate()
                        .filter(|(_, rate)| **rate > 0)
                        .min_by_key(|(_, rate)| rate.abs_diff(wanted))
                        .map(|(index, _)| index as f64)
                })
        },
    )
    .changed();
    if changed {
        stops.get(at).copied()
    } else {
        None
    }
}

fn section(
    ui: &mut egui::Ui,
    palette: &Palette,
    title: &str,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    ui.add_space(6.);
    let searching = ui
        .data(|d| d.get_temp::<String>(egui::Id::new(SETTINGS_FILTER_ID)))
        .is_some_and(|s| !s.trim().is_empty());
    let id = ui.make_persistent_id(("category", title, searching));
    let mut open = ui
        .data(|d| d.get_temp::<bool>(id))
        .unwrap_or(searching || (cfg!(all(feature = "demo", not(test))) && title == "Themes"));
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(ui.available_width().min(802.), 52.),
        egui::Sense::click(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), title)
    });
    if response.clicked() {
        open = !open;
        ui.data_mut(|d| d.insert_temp(id, open));
    }
    let hover = response.hovered() || response.has_focus();
    let t = ui
        .ctx()
        .animate_bool_with_time(id.with("hover"), hover || open, 0.14);
    let p = ui.painter();
    let glass = theme::studio::Finish::current(ui) == theme::studio::Finish::Glass;
    let fill = palette.surface.lerp_to_gamma(palette.accent, t * 0.085);
    if glass {
        theme::studio::lens(
            ui,
            rect,
            14.,
            fill,
            fill.lerp_to_gamma(palette.accent, 0.22),
        );
    } else {
        p.rect_filled(rect, 14., fill);
        p.rect_stroke(
            rect,
            14.,
            Stroke::new(1., palette.outline.lerp_to_gamma(palette.accent, t * 0.35)),
            egui::StrokeKind::Inside,
        );
    }
    p.text(
        rect.left_center() + Vec2::new(18., 0.),
        egui::Align2::LEFT_CENTER,
        title,
        theme::semibold(16.),
        palette.text,
    );
    theme::paint_icon(
        ui,
        if open {
            Icon::ChevronUp
        } else {
            Icon::ChevronDown
        },
        egui::Rect::from_center_size(rect.right_center() - Vec2::new(24., 0.), Vec2::splat(18.)),
        17.,
        if open {
            palette.accent
        } else {
            palette.secondary
        },
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if !open {
        return;
    }
    ui.add_space(3.);
    Frame::new()
        .fill(palette.surface.gamma_multiply(if glass {
            0.48
        } else if palette.dark {
            0.7
        } else {
            1.0
        }))
        .stroke(Stroke::new(1.0, palette.outline))
        .corner_radius(CornerRadius::same(14))
        // Every row leaves 10 points below itself for the next one, so the
        // bottom margin is that much less than the top one (#1037).
        .inner_margin(Margin {
            left: 20,
            right: 20,
            top: 16,
            bottom: 6,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width().min(760.0));
            add_contents(ui);
        });
    ui.add_space(8.0);
}

/// What the local files row says: the folder and how many songs it holds,
/// or what a folder is for.
fn local_files_detail(app: &App) -> String {
    let locale = app.locale;
    let Some(folder) = app.settings.local_files_folder() else {
        return gettext(
            locale,
            "Play the local files your playlists list from a folder on this computer.",
        )
        .into_owned();
    };
    let folder = folder.display().to_string();
    match &app.local_files {
        Some((_, uris)) => ngettext(
            locale,
            // Translators: {count} is a number of songs, {folder} a folder on this computer.
            "{count} song in {folder}",
            "{count} songs in {folder}",
            uris.len() as u32,
        )
        .replace("{count}", &uris.len().to_string())
        .replace("{folder}", &folder),
        // Translators: {folder} is a folder on this computer.
        None => gettext(locale, "Looking for songs in {folder}…").replace("{folder}", &folder),
    }
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let locale = app.locale;
    ui.add_space(8.0);
    theme::text(
        ui,
        gettext(locale, "Settings"),
        theme::bold(28.0),
        palette.text,
    );
    ui.add_space(4.0);
    let mut filter = ui
        .data(|data| data.get_temp::<String>(egui::Id::new(SETTINGS_FILTER_ID)))
        .unwrap_or_default();
    widgets::search_field(
        ui,
        &palette,
        app.locale,
        egui::Id::new("settings-search-field"),
        &mut filter,
        &gettext(locale, "Search settings"),
        ui.available_width().min(400.0),
    );
    let needle = filter.trim().to_lowercase();
    ui.data_mut(|data| data.insert_temp(egui::Id::new(SETTINGS_FILTER_ID), filter));
    ui.add_space(4.0);
    let dirty_id = egui::Id::new(PLAYBACK_DIRTY_ID);
    let mut playback_dirty = ui
        .data(|data| data.get_temp::<bool>(dirty_id))
        .unwrap_or(false);
    let mut changed = false;
    let mut any_visible = false;
    let appearance = gettext(locale, "Appearance");
    let theme_title = gettext(locale, "Theme");
    let theme_guide = gettext(locale, "How to make a theme");
    let themes_folder = gettext(locale, "Open themes folder");
    let accent_from_art = gettext(locale, "Colour from album art");
    let sidebar_compact = gettext(locale, "Compact library sidebar");
    let tracklist_compact = gettext(locale, "Compact track list");
    let middle_click = gettext(locale, "Middle-click autoscroll");
    let custom_titlebar = gettext(locale, "Custom title bar");
    let show_custom_titlebar = cfg!(target_os = "linux") || app.windows_controls_visible();
    let player_bar_vis = gettext(locale, "Player bar visualizer");
    let player_bar_vis_click = gettext(locale, "Click player bar to change visualizer");
    let appearance_rows = [
        RowText::new(theme_title.clone(), {
            let detail = theme::catalog_detail(
                &app.custom_themes,
                locale,
                app.settings.custom_theme.as_deref(),
            );
            if !detail.is_empty() {
                detail
            } else if app.custom_themes.follows_omarchy() {
                gettext(locale, "Follow system uses your Omarchy colours.")
            } else {
                gettext(
                    locale,
                    "Follow system uses your desktop's light or dark appearance.",
                )
            }
        }),
        RowText::new(
            gettext(locale, "Language"),
            gettext(
                locale,
                "System follows your computer's language. Untranslated text stays in English.",
            ),
        ),
        RowText::new(
            accent_from_art.clone(),
            gettext(
                locale,
                "Use the current cover's colour on pages and the player bar.",
            ),
        ),
        RowText::new(
            sidebar_compact.clone(),
            gettext(locale, "Show names without covers in the sidebar."),
        ),
        RowText::new(
            tracklist_compact.clone(),
            gettext(locale, "Show each track on one line without a cover."),
        ),
        RowText::new(
            gettext(locale, "Interface zoom"),
            super::keys::platform_shortcut(
                &gettext(
                    locale,
                    "Ctrl+Plus and Ctrl+Minus work anywhere; Ctrl+0 resets.",
                ),
                &gettext(
                    locale,
                    "Cmd+Plus and Cmd+Minus work anywhere; Cmd+0 resets.",
                ),
            )
            .to_owned(),
        ),
        RowText::new(
            middle_click.clone(),
            gettext(
                locale,
                "Middle-click a list, then move the pointer to scroll it. Off by default, because a middle click usually pastes on Linux.",
            ),
        )
        .when(cfg!(target_os = "linux")),
        RowText::new(
            custom_titlebar.clone(),
            gettext(
                locale,
                "Draw Vibefy's own title bar and window buttons instead of the desktop's.",
            ),
        )
        .when(show_custom_titlebar),
        RowText::new(
            player_bar_vis.clone(),
            gettext(
                locale,
                "Show the song moving behind the player bar's controls while it plays here.",
            ),
        ),
        RowText::new(
            player_bar_vis_click.clone(),
            gettext(locale, "Allow clicks on empty player bar space to cycle the visualizer."),
        ),
        RowText::new(
            gettext(locale, "Frame rate"),
            gettext(
                locale,
                "How often the player bar and mini player visualizers draw. Lower rates use fewer resources.",
            ),
        ),
    ];
    let studio = theme::studio::COLORS;
    let match_name = |name: &str| name.to_lowercase().contains(&needle);
    let show_finish =
        "interface layout buttons vibefy liquid glass element colors customize colors"
            .contains(&needle);
    let native_match = ThemeChoice::ALL
        .into_iter()
        .any(|c| match_name(&c.label(locale)))
        || app
            .custom_themes
            .picker_themes()
            .any(|t| match_name(&fastframe_theme::display_name(&t.filename)));
    if show_finish
        || section_matches(&needle, "Themes", &appearance_rows[..1])
        || native_match
        || studio.iter().any(|(name, _)| match_name(name))
    {
        any_visible = true;
        section(ui, &palette, "Themes", |ui| {
            let all = needle.is_empty() || "themes element colors".contains(&needle);
            if all || show_finish {
                ui.horizontal_wrapped(|ui| {
                    theme::text(ui, "Interface", theme::semibold(14.), palette.secondary);
                    for (finish, label) in theme::studio::Finish::OPTIONS {
                        if theme::soft_button(
                            ui,
                            &palette,
                            None,
                            label,
                            app.settings.button_finish == finish,
                        )
                        .clicked()
                        {
                            app.settings.button_finish = finish;
                            finish.install(ui.ctx());
                            let layout = finish.layout();
                            if layout.library_width > 0. {
                                app.settings.sidebar_width = layout.library_width;
                            }
                            changed = true;
                        }
                    }
                });
                ui.add_space(12.);
            }
            theme::text(
                ui,
                "Element colors",
                theme::semibold(14.),
                palette.secondary,
            );
            if all || show_finish {
                changed |= theme::studio::edit_colors(ui, &mut app.settings);
            }
            let columns = ((ui.available_width() + 8.) / 177.).floor().clamp(1., 4.) as usize;
            let width = ((ui.available_width() + 8.) / columns as f32 - 8.).max(60.);
            ui.spacing_mut().item_spacing = Vec2::splat(8.);
            ui.horizontal_wrapped(|ui| {
                let mut card = |name: &str, p: theme::Palette, selected: bool| -> bool {
                    if !all && !match_name(name) {
                        return false;
                    }
                    let (rect, res) =
                        ui.allocate_exact_size(Vec2::new(width, 62.), egui::Sense::click());
                    res.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), name)
                    });
                    if ui.is_rect_visible(rect) {
                        let painter = ui.painter();
                        if theme::studio::Finish::current(ui) == theme::studio::Finish::Glass {
                            theme::studio::lens(
                                ui,
                                rect,
                                14.,
                                p.panel,
                                p.panel.lerp_to_gamma(p.accent, 0.24),
                            );
                        } else {
                            painter.rect_filled(rect, 14., p.panel);
                        }
                        let edge = if selected || res.hovered() || res.has_focus() {
                            p.accent
                        } else {
                            p.outline
                        };
                        painter.rect_stroke(
                            rect,
                            14.,
                            Stroke::new(if selected { 2. } else { 1. }, edge),
                            egui::StrokeKind::Inside,
                        );
                        for (i, c) in [p.accent, p.secondary, p.text].into_iter().enumerate() {
                            painter.circle_filled(
                                rect.min + Vec2::new(18. + i as f32 * 17., 17.),
                                6.,
                                c,
                            );
                        }
                        if selected {
                            theme::paint_icon(
                                ui,
                                Icon::Check,
                                egui::Rect::from_center_size(
                                    rect.right_top() + Vec2::new(-18., 17.),
                                    Vec2::splat(16.),
                                ),
                                15.,
                                p.accent,
                            );
                        }
                        painter.text(
                            rect.left_bottom() + Vec2::new(12., -10.),
                            egui::Align2::LEFT_BOTTOM,
                            name,
                            theme::semibold(13.),
                            p.text,
                        );
                    }
                    res.on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                };
                for choice in ThemeChoice::ALL {
                    let p = match choice {
                        ThemeChoice::Dark => theme::Palette::dark(),
                        ThemeChoice::Light => theme::Palette::light(),
                        ThemeChoice::System if palette.dark => theme::Palette::dark(),
                        ThemeChoice::System => theme::Palette::light(),
                    };
                    if card(
                        &choice.label(locale),
                        p,
                        app.settings.custom_theme.is_none() && app.settings.theme == choice,
                    ) {
                        app.actions.push(Action::SetTheme(choice));
                    }
                }
                for entry in app.custom_themes.picker_themes() {
                    let name = fastframe_theme::display_name(&entry.filename);
                    if card(
                        &name,
                        entry.palette,
                        app.settings.custom_theme.as_ref() == Some(&entry.filename),
                    ) {
                        app.actions
                            .push(Action::SetCustomTheme(entry.filename.clone()));
                    }
                }
                for &(name, colors) in studio {
                    if name == "Obsidian Cyan" {
                        continue;
                    }
                    let filename = format!("Vibefy - {name}.json");
                    if card(
                        name,
                        theme::studio::palette(colors),
                        app.settings.custom_theme.as_ref() == Some(&filename),
                    ) {
                        app.actions.push(Action::SetCustomTheme(filename));
                    }
                }
            });
            if all {
                ui.horizontal_wrapped(|ui| {
                    if theme::soft_button(
                        ui,
                        &palette,
                        Some(Icon::ExternalLink),
                        &themes_folder,
                        false,
                    )
                    .clicked()
                    {
                        app.actions.push(Action::OpenThemesFolder);
                    }
                    if theme::soft_button(ui, &palette, Some(Icon::Globe), &theme_guide, false)
                        .clicked()
                    {
                        app.actions.push(Action::OpenUrl(THEMES_GUIDE_URL.into()));
                    }
                });
            }
            ui.add_space(10.);
        });
    }
    if crate::recommendations::available(app)
        && (needle.is_empty() || "recommendation privacy private listening".contains(&needle))
    {
        section(ui, &palette, "Privacy", |ui| {
            crate::recommendations::privacy(app, ui)
        });
        any_visible = true;
    }
    let open_folder = gettext(locale, "Open folder");

    let (status, detail, action) = match &app.local_playback {
        crate::backend::LocalPlayback::Ready { .. } => (
            pgettext(locale, "playback status", "Ready"),
            gettext(locale, "Local playback active (YouTube audio engine)."),
            None,
        ),
        crate::backend::LocalPlayback::Authorizing => (
            pgettext(locale, "playback status", "Setting up"),
            gettext(locale, "Finish authorizing in your browser."),
            None,
        ),
        crate::backend::LocalPlayback::Connecting => (
            pgettext(locale, "playback status", "Connecting"),
            gettext(locale, "Connecting audio engine…"),
            None,
        ),
        crate::backend::LocalPlayback::WaitingForNetwork => (
            pgettext(locale, "playback status", "Waiting for network"),
            gettext(
                locale,
                "Waiting for network connectivity to resume playback.",
            ),
            None,
        ),
        crate::backend::LocalPlayback::Failed(message) => (
            pgettext(locale, "playback status", "Unavailable"),
            message.clone().into(),
            Some(gettext(locale, "Try again")),
        ),
        crate::backend::LocalPlayback::Unavailable => (
            pgettext(locale, "playback status", "Not ready"),
            gettext(
                locale,
                "Audio playback requires yt-dlp installed and available in PATH.",
            ),
            Some(gettext(locale, "Initialize playback")),
        ),
    };
    let playback = gettext(locale, "Playback on this computer");
    let normalize_volume = gettext(locale, "Normalize volume");
    let autoplay = gettext(locale, "Smart Queue");
    let gapless = gettext(locale, "Gapless playback");
    let keep_playing = gettext(locale, "Keep music playing when the window closes");
    let update_checks = gettext(locale, "Automatic update checks");
    let audio_cache = gettext(locale, "Audio cache");
    let apply_playback = gettext(locale, "Apply and restart playback");
    let apply_playback_note = gettext(locale, "Restart local playback to apply these settings.");
    let download_updates = gettext(locale, "Download updates automatically");
    let show_in_dock = gettext(locale, "Show in Dock");
    let start_with_computer = gettext(locale, "Start with your computer");
    let start_choice = app.start_with_computer();
    let start_detail = start_with_computer_detail(
        locale,
        app.autostart,
        start_choice,
        app.settings.keep_playing_in_background,
    );
    let start_available = app
        .autostart
        .is_some_and(|state| state != fastframe_autostart::State::Unsupported);
    let playback_rows = [
        RowText::new(
            // Translators: {status} is a playback state such as Ready or Not set up.
            gettext(locale, "Status: {status}").replace("{status}", &status),
            detail,
        ),
        RowText::new(
            gettext(locale, "Device name"),
            gettext(locale, "Local playback device name."),
        ),
        RowText::new(
            gettext(locale, "Audio format"),
            gettext(locale, "Best available AAC audio (.m4a, with .mp4 fallback). File size depends on bitrate and duration."),
        ),
        RowText::new(
            normalize_volume.clone(),
            gettext(locale, "Keep loud and quiet tracks at a similar level."),
        ),
        RowText::new(
            autoplay.clone(),
            gettext(locale, "Autoplay up to 12 related songs from your mixes and playlists."),
        ),
        RowText::new(
            gapless.clone(),
            gettext(locale, "Play tracks without silence between them."),
        ),
        RowText::new(
            keep_playing.clone(),
            super::keys::platform_shortcut(
                &gettext(
                    locale,
                    "Vibefy hides to the system tray. Quit from the tray menu or with Ctrl+Q.",
                ),
                // macOS has a menu bar where the others have a tray (#1006).
                &gettext(
                    locale,
                    "Vibefy hides to the menu bar. Quit from its menu-bar icon or with Cmd+Q.",
                ),
            )
            .to_owned(),
        ),
        RowText::new(
            update_checks.clone(),
            gettext(locale, "Checks GitHub once a day. No personal data is sent."),
        ).when(crate::updates::source_allowed(&app.update_source)),
        RowText::new(
            gettext(locale, "Output buffer"),
            gettext(
                locale,
                "More buffering can prevent clicks on busy computers. Less buffering makes controls respond sooner.",
            ),
        )
        .when(cfg!(windows)),
        RowText::new(
            audio_cache.clone(),
            gettext(locale, "Save downloaded audio for later playback."),
        ),
        RowText::new(apply_playback.clone(), apply_playback_note.clone()).when(playback_dirty),
        RowText::new(gettext(locale, "Playback settings applied"), "").when(!playback_dirty),
        RowText::new(
            download_updates.clone(),
            gettext(
                locale,
                "Downloads in the background. You choose when to restart.",
            ),
        ).when(crate::updates::source_allowed(&app.update_source)),
        RowText::new(
            gettext(locale, "MacBook notch widget"),
            gettext(
                locale,
                "Show interactive Now Playing widget when hovering over the notch.",
            ),
        )
        .when(cfg!(target_os = "macos")),
        RowText::new(gettext(locale, "Local files"), local_files_detail(app)),
        RowText::new(
            show_in_dock.clone(),
            gettext(
                locale,
                "When off, Vibefy lives in the menu bar and leaves Cmd+Tab. Open it from its menu-bar icon.",
            ),
        )
        .when(cfg!(target_os = "macos")),
        // The macOS menu bar already draws its icon black or white to match.
        RowText::new(
            gettext(locale, "Tray icon"),
            gettext(locale, "White or black can match your panel or taskbar."),
        )
        .when(!cfg!(target_os = "macos")),
        RowText::new(start_with_computer.clone(), start_detail).when(start_available),
        RowText::new(
            gettext(locale, "Volume scroll step"),
            gettext(
                locale,
                "Volume percentage change per mouse wheel notch on the volume bar. Lower values make adjustments smoother.",
            ),
        ),
        RowText::new(
            gettext(locale, "Discord Rich Presence"),
            gettext(locale, "Share the current song, artist, artwork and progress with Discord Desktop. Pausing hides the activity."),
        ).when(cfg!(windows)),
        RowText::new("Crossfade", "Overlap prepared songs when the queue advances automatically."),
    ];
    if section_matches(&needle, &playback, &playback_rows) {
        any_visible = true;
        section(ui, &palette, &playback, |ui| {
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[0], |ui| {
                if let Some(label) = action {
                    if theme::pill_button(ui, &palette, &label, true).clicked() {
                        app.actions.push(Action::EnablePlayback);
                    }
                } else if app.local_ready
                    && theme::soft_button(
                        ui,
                        &palette,
                        Some(Icon::Refresh),
                        &gettext(locale, "Reconnect"),
                        false,
                    )
                    .clicked()
                {
                    app.actions.push(Action::RestartEngine);
                }
            });
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[1], |ui| {
                let response = Frame::new()
                    .fill(palette.surface)
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        widgets::text_edit(
                            ui,
                            locale,
                            egui::TextEdit::singleline(&mut app.settings.device_name)
                                .char_limit(32)
                                .font(theme::regular(14.0))
                                .frame(egui::Frame::NONE)
                                .desired_width(200.0),
                        )
                    })
                    .inner;
                if response.lost_focus()
                    && let Some(s) = &mut app.device_sync
                {
                    s.rename(&app.settings.device_name);
                }
                if response.changed() {
                    changed = true;
                    playback_dirty = true;
                }
            });
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[2], |ui| {
                ui.label(gettext(locale, "Automatic · AAC"));
            });
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[3], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &normalize_volume,
                    &mut app.settings.normalisation,
                )
                .changed()
                {
                    changed = true;
                    playback_dirty = true;
                }
            });
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[18], |ui| {
                if setting_slider(
                    ui,
                    &palette,
                    &mut app.settings.volume_scroll_step,
                    1..=20,
                    |slider| slider.step_by(1.0),
                    |value| value.speed(0.1).suffix("%"),
                )
                .changed()
                {
                    changed = true;
                    app.actions.push(Action::SettingsChanged);
                }
            });
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[4], |ui| {
                if widgets::switch(ui, &palette, &autoplay, &mut app.settings.autoplay).changed() {
                    changed = true;
                    playback_dirty = true;
                }
            });
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[20], |ui| {
                let slider = egui::Slider::new(&mut app.settings.crossfade_seconds, 0..=12)
                    .custom_formatter(|n, _| {
                        if n == 0. {
                            "Off".into()
                        } else {
                            format!("{n:.0} s")
                        }
                    });
                if ui.add(slider).changed() {
                    changed = true;
                    playback_dirty = true;
                }
            });
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[5], |ui| {
                if widgets::switch(ui, &palette, &gapless, &mut app.settings.gapless).changed() {
                    changed = true;
                    playback_dirty = true;
                }
            });
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[6], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &keep_playing,
                    &mut app.settings.keep_playing_in_background,
                )
                .changed()
                {
                    changed = true;
                }
            });
            #[cfg(windows)]
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[19], |ui| {
                let mut enabled = app.discord_presence.enabled;
                if widgets::switch(ui, &palette, "Discord Rich Presence", &mut enabled).changed()
                    && app
                        .discord_presence
                        .set_enabled(&app.dirs.config, enabled)
                        .is_err()
                {
                    app.toast_error("Could not save your Discord preference.");
                }
            });
            // Applied by the app's next pass (App::sync_dock_icon).
            #[cfg(target_os = "macos")]
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[15], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &show_in_dock,
                    &mut app.settings.mac_show_in_dock,
                )
                .changed()
                {
                    changed = true;
                }
            });
            {
                use crate::settings::TrayIcon;
                let choices = [
                    (TrayIcon::Colour, pgettext(locale, "tray icon", "Colour")),
                    (TrayIcon::White, pgettext(locale, "tray icon", "White")),
                    (TrayIcon::Black, pgettext(locale, "tray icon", "Black")),
                ];
                let choice_gap = 6.0;
                let choices_width = choices
                    .iter()
                    .map(|(_, label)| theme::soft_button_width(ui, label))
                    .sum::<f32>()
                    + choice_gap * (choices.len() - 1) as f32;
                filtered_row_sized(
                    ui,
                    &palette,
                    &needle,
                    &playback,
                    &playback_rows[16],
                    choices_width,
                    |ui| {
                        let mut choose = |ui: &mut egui::Ui, icon: TrayIcon, label: &str| {
                            if theme::soft_button(
                                ui,
                                &palette,
                                None,
                                label,
                                app.settings.tray_icon == icon,
                            )
                            .clicked()
                                && app.settings.tray_icon != icon
                            {
                                app.settings.tray_icon = icon;
                                changed = true;
                            }
                        };
                        if ui.available_width() >= choices_width {
                            // Laid right to left, so the last choice goes first.
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = choice_gap;
                                for (icon, label) in choices.iter().rev() {
                                    choose(ui, *icon, label);
                                }
                            });
                        } else {
                            ui.with_layout(Layout::top_down(Align::Max), |ui| {
                                ui.spacing_mut().item_spacing.y = choice_gap;
                                for (icon, label) in &choices {
                                    choose(ui, *icon, label);
                                }
                            });
                        }
                    },
                );
            }
            if start_available {
                start_with_computer_row(
                    app,
                    ui,
                    &palette,
                    &needle,
                    &playback,
                    &playback_rows[17],
                    start_choice,
                );
            }
            #[cfg(target_os = "macos")]
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[13], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &gettext(locale, "MacBook notch widget"),
                    &mut app.settings.mac_notch_widget,
                )
                .changed()
                {
                    changed = true;
                }
            });
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[7], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &update_checks,
                    &mut app.settings.check_for_updates,
                )
                .changed()
                {
                    changed = true;
                }
            });
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[12], |ui| {
                if widgets::switch(
                    ui,
                    &palette,
                    &download_updates,
                    &mut app.settings.download_updates_automatically,
                )
                .changed()
                {
                    changed = true;
                }
            });
            #[cfg(windows)]
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[8], |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let current = app.settings.audio_buffer_ms;
                    for ms in [50u32, 100, 200] {
                        let label = format!("{ms} ms");
                        if theme::soft_button(ui, &palette, None, &label, current == ms).clicked()
                            && current != ms
                        {
                            app.settings.audio_buffer_ms = ms;
                            changed = true;
                            playback_dirty = true;
                        }
                    }
                });
            });
            let choose_folder = gettext(locale, "Choose folder");
            let remove_folder = gettext(locale, "Remove");
            let has_folder = app.settings.local_files_folder().is_some();
            // Pill buttons are a little wider than soft ones; the open
            // button carries an icon. Narrow windows put them under the text.
            let pill_width = |label: &str| theme::soft_button_width(ui, label) + 16.0;
            let folder_controls_width = pill_width(&choose_folder)
                + if has_folder {
                    pill_width(&remove_folder)
                        + theme::soft_button_width(ui, &open_folder)
                        + 22.0
                        + 12.0
                } else {
                    0.0
                };
            filtered_row_sized(
                ui,
                &palette,
                &needle,
                &playback,
                &playback_rows[14],
                folder_controls_width,
                |ui| {
                    // The control area lays out right-to-left: add the rightmost item first.
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if has_folder {
                        if theme::pill_button(ui, &palette, &remove_folder, false).clicked() {
                            app.actions.push(Action::ForgetLocalFilesFolder);
                        }
                        if theme::soft_button(
                            ui,
                            &palette,
                            Some(Icon::ExternalLink),
                            &open_folder,
                            false,
                        )
                        .clicked()
                        {
                            app.actions.push(Action::OpenLocalFilesFolder);
                        }
                    }
                    if theme::pill_button(ui, &palette, &choose_folder, false).clicked() {
                        app.actions.push(Action::ChooseLocalFilesFolder);
                    }
                },
            );
            filtered_row(ui, &palette, &needle, &playback, &playback_rows[9], |ui| {
                // The control area lays out right-to-left: add the rightmost item first.
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if widgets::switch(ui, &palette, &audio_cache, &mut app.settings.audio_cache)
                        .changed()
                    {
                        changed = true;
                        playback_dirty = true;
                    }
                    if app.settings.audio_cache {
                        ui.add_space(6.0);
                        for (mb, label) in [(4096u64, "4 GB"), (1024, "1 GB"), (512, "512 MB")] {
                            if theme::soft_button(
                                ui,
                                &palette,
                                None,
                                label,
                                app.settings.audio_cache_mb == mb,
                            )
                            .clicked()
                                && app.settings.audio_cache_mb != mb
                            {
                                app.settings.audio_cache_mb = mb;
                                changed = true;
                                playback_dirty = true;
                            }
                        }
                    }
                });
            });
            ui.add_space(4.0);
            if playback_dirty
                || playback_rows[10].matches(&needle, &playback)
                || playback_rows[11].matches(&needle, &playback)
            {
                ui.horizontal(|ui| {
                    if playback_dirty {
                        if theme::pill_button(ui, &palette, &apply_playback, true).clicked() {
                            app.actions.push(Action::RestartEngine);
                            playback_dirty = false;
                        }
                        theme::subtle(ui, &palette, &apply_playback_note);
                    } else {
                        theme::subtle(ui, &palette, &gettext(locale, "Playback settings applied."));
                    }
                });
            }
        });
    }

    if section_matches(&needle, &appearance, &appearance_rows[1..]) {
        any_visible = true;
        section(ui, &palette, &appearance, |ui| {
            filtered_row(
                ui,
                &palette,
                &needle,
                &appearance,
                &appearance_rows[1],
                |ui| language_picker(app, ui),
            );
            filtered_row(
                ui,
                &palette,
                &needle,
                &appearance,
                &appearance_rows[2],
                |ui| {
                    if widgets::switch(
                        ui,
                        &palette,
                        &accent_from_art,
                        &mut app.settings.accent_from_art,
                    )
                    .changed()
                    {
                        changed = true;
                    }
                },
            );
            {
                use crate::settings::PlayerBarVis;
                let choices = [
                    (PlayerBarVis::Off, gettext(locale, "Off")),
                    (PlayerBarVis::Spectrum, gettext(locale, "Spectrum")),
                    (PlayerBarVis::Waveform, gettext(locale, "Waveform")),
                ];
                let choice_gap = 6.0;
                let choices_width = choices
                    .iter()
                    .map(|(_, label)| theme::soft_button_width(ui, label))
                    .sum::<f32>()
                    + choice_gap * (choices.len() - 1) as f32;
                filtered_row_sized(
                    ui,
                    &palette,
                    &needle,
                    &appearance,
                    &appearance_rows[8],
                    choices_width,
                    |ui| {
                        let mut choose = |ui: &mut egui::Ui, mode: PlayerBarVis, label: &str| {
                            if theme::soft_button(
                                ui,
                                &palette,
                                None,
                                label,
                                app.settings.player_bar_vis == mode,
                            )
                            .clicked()
                                && app.settings.player_bar_vis != mode
                            {
                                app.settings.player_bar_vis = mode;
                                changed = true;
                            }
                        };
                        if ui.available_width() >= choices_width {
                            // Laid right to left, so the last choice goes first.
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = choice_gap;
                                for (mode, label) in choices.iter().rev() {
                                    choose(ui, *mode, label);
                                }
                            });
                        } else {
                            ui.with_layout(Layout::top_down(Align::Max), |ui| {
                                ui.spacing_mut().item_spacing.y = choice_gap;
                                for (mode, label) in &choices {
                                    choose(ui, *mode, label);
                                }
                            });
                        }
                    },
                );
            }
            filtered_row(
                ui,
                &palette,
                &needle,
                &appearance,
                &appearance_rows[9],
                |ui| {
                    if widgets::switch(
                        ui,
                        &palette,
                        &player_bar_vis_click,
                        &mut app.settings.player_bar_vis_click,
                    )
                    .changed()
                    {
                        changed = true;
                    }
                },
            );
            filtered_row(
                ui,
                &palette,
                &needle,
                &appearance,
                &appearance_rows[10],
                |ui| {
                    if let Some(rate) = frame_rate_dial(
                        ui,
                        &palette,
                        locale,
                        app.visualiser_screen_hz(),
                        app.settings.visualizer_fps,
                    ) {
                        app.settings.visualizer_fps = rate;
                        changed = true;
                    }
                },
            );
            filtered_row(
                ui,
                &palette,
                &needle,
                &appearance,
                &appearance_rows[3],
                |ui| {
                    if widgets::switch(
                        ui,
                        &palette,
                        &sidebar_compact,
                        &mut app.settings.sidebar_compact,
                    )
                    .changed()
                    {
                        changed = true;
                    }
                },
            );
            filtered_row(
                ui,
                &palette,
                &needle,
                &appearance,
                &appearance_rows[4],
                |ui| {
                    if widgets::switch(
                        ui,
                        &palette,
                        &tracklist_compact,
                        &mut app.settings.tracklist_compact,
                    )
                    .changed()
                    {
                        changed = true;
                    }
                },
            );
            filtered_row(
                ui,
                &palette,
                &needle,
                &appearance,
                &appearance_rows[5],
                |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let mut zoom = app.settings.zoom;
                        if theme::soft_button(ui, &palette, None, "+", false).clicked() {
                            zoom = (zoom + 0.1).min(2.5);
                        }
                        theme::text(
                            ui,
                            format!("{:.0}%", zoom * 100.0),
                            theme::medium(13.5),
                            palette.text,
                        );
                        if theme::soft_button(ui, &palette, None, "-", false).clicked() {
                            zoom = (zoom - 0.1).max(0.5);
                        }
                        if (zoom - app.settings.zoom).abs() > 0.001 {
                            app.settings.zoom = zoom;
                            ui.ctx().set_zoom_factor(zoom);
                            app.mark_settings_dirty();
                        }
                    });
                },
            );
            if cfg!(target_os = "linux") {
                filtered_row(
                    ui,
                    &palette,
                    &needle,
                    &appearance,
                    &appearance_rows[6],
                    |ui| {
                        if widgets::switch(
                            ui,
                            &palette,
                            &middle_click,
                            &mut app.settings.middle_click_autoscroll,
                        )
                        .changed()
                        {
                            changed = true;
                        }
                    },
                );
            }
            if show_custom_titlebar {
                filtered_row(
                    ui,
                    &palette,
                    &needle,
                    &appearance,
                    &appearance_rows[7],
                    |ui| {
                        let mut custom = app.settings.custom_titlebar;
                        if widgets::switch(ui, &palette, &custom_titlebar, &mut custom).changed() {
                            app.actions.push(Action::SetCustomTitlebar(custom));
                        }
                    },
                );
            }
        });
    }

    let skins = gettext(locale, "Mini player");
    let always_on_top = gettext(locale, "Always on top");
    let show_in_taskbar = gettext(locale, "Show Winamp in taskbar");
    let skins_rows = [
        RowText::new(
            gettext(locale, "Mini player"),
            super::keys::platform_shortcut(
                &gettext(
                    locale,
                    "Vibefy in a classic Winamp style. Press Ctrl+M or click the Vibefy logo to return.",
                ),
                &gettext(
                    locale,
                    "Vibefy in a classic Winamp style. Press Cmd+Shift+M or click the Vibefy logo to return.",
                ),
            )
            .to_owned(),
        ),
        RowText::new(
            gettext(locale, "Size"),
            gettext(locale, "Whole-number scaling keeps skin pixels sharp."),
        ),
        RowText::new(
            always_on_top.clone(),
            if app.window_level_supported {
                gettext(locale, "Keep the Winamp window above everything else.")
            } else {
                crate::window::on_top_unavailable(locale)
            },
        ),
        RowText::new(
            gettext(locale, "Show in taskbar"),
            gettext(
                locale,
                "Keep a taskbar button for the mini player. The tray icon stays available when hidden.",
            ),
        )
        .when(app.taskbar_setting_visible()),
    ];
    if section_matches(&needle, &skins, &skins_rows) {
        any_visible = true;
        section(ui, &palette, &skins, |ui| {
            filtered_row(ui, &palette, &needle, &skins, &skins_rows[0], |ui| {
                if theme::pill_button(ui, &palette, &gettext(locale, "Switch to it"), true)
                    .clicked()
                {
                    app.actions.push(Action::ToggleWinampWindow);
                }
            });
            filtered_row(ui, &palette, &needle, &skins, &skins_rows[1], |ui| {
                let scale =
                    crate::winamp::WinampState::scale(&app.settings, ui.ctx().pixels_per_point());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for candidate in 1..=crate::winamp::MAX_SCALE {
                        let label = format!("{candidate}x");
                        if theme::soft_button(ui, &palette, None, &label, candidate == scale)
                            .clicked()
                            && candidate != scale
                        {
                            app.actions.push(Action::SetSkinScale(candidate as u8));
                        }
                    }
                });
            });
            filtered_row(ui, &palette, &needle, &skins, &skins_rows[2], |ui| {
                ui.add_enabled_ui(app.window_level_supported, |ui| {
                    let mut on_top = app.settings.winamp_on_top && app.window_level_supported;
                    if widgets::switch(ui, &palette, &always_on_top, &mut on_top).changed() {
                        app.actions.push(Action::ToggleWinampOnTop);
                    }
                });
            });
            if app.taskbar_setting_visible() {
                filtered_row(ui, &palette, &needle, &skins, &skins_rows[3], |ui| {
                    let mut visible = app.settings.winamp_show_taskbar;
                    let response = widgets::switch(ui, &palette, &show_in_taskbar, &mut visible);
                    if response.changed() {
                        app.actions.push(Action::SetWinampTaskbar(visible));
                    }
                    #[cfg(any(test, feature = "demo"))]
                    if app.demo_windows_controls {
                        let id = egui::Id::new("demo-winamp-taskbar-focus");
                        if !ui.data(|data| data.get_temp::<bool>(id)).unwrap_or(false) {
                            response.scroll_to_me(Some(Align::Center));
                            ui.data_mut(|data| data.insert_temp(id, true));
                        }
                    }
                });
            }
        });
    }

    let equalizer = gettext(locale, "Equalizer");
    let equalizer_rows = [
        RowText::new(
            equalizer.clone(),
            gettext(
                locale,
                "A ten-band equalizer for playback on this computer. It does not affect other devices.",
            ),
        ),
        RowText::new(
            format!(
                "{} {} {} dB",
                gettext(locale, "Presets"),
                // Translators: a search keyword for the equalizer's preamplifier slider.
                gettext(locale, "Preamp"),
                // Translators: a search keyword for the equalizer's frequency band sliders.
                gettext(locale, "Bands"),
            ),
            crate::eq::PRESETS
                .iter()
                .map(|preset| preset.name)
                .chain(
                    app.settings
                        .eq_user_presets
                        .iter()
                        .map(|preset| preset.name.as_str()),
                )
                .chain([
                    // Translators: a search keyword for saving equalizer presets.
                    gettext(locale, "Save preset").as_ref(),
                ])
                .collect::<Vec<_>>()
                .join(" "),
        ),
    ];
    if section_matches(&needle, &equalizer, &equalizer_rows) {
        any_visible = true;
        section(ui, &palette, &equalizer, |ui| {
            filtered_row(
                ui,
                &palette,
                &needle,
                &equalizer,
                &equalizer_rows[0],
                |ui| {
                    let mut on = app.settings.eq_on;
                    if widgets::switch(ui, &palette, &equalizer, &mut on).changed() {
                        app.actions.push(Action::ToggleEq);
                    }
                },
            );
            // The built-in presets, then the ones saved here (#702), which
            // carry their preamp too and are the current one when both match.
            let built_in = crate::eq::PRESETS.len();
            let user_presets = app.settings.eq_user_presets.clone();
            let names: Vec<(usize, &str)> = crate::eq::PRESETS
                .iter()
                .map(|preset| preset.name)
                .chain(user_presets.iter().map(|preset| preset.name.as_str()))
                .enumerate()
                .collect();
            let current_user = user_presets.iter().position(|preset| {
                preset.bands_db == app.settings.eq_bands_db
                    && preset.preamp_db == app.settings.eq_preamp_db
            });
            let current = current_user
                .map(|index| built_in + index)
                .or_else(|| {
                    crate::eq::PRESETS
                        .iter()
                        .position(|preset| preset.bands_db == app.settings.eq_bands_db)
                })
                .unwrap_or(usize::MAX);
            let eq_extra_visible = equalizer_rows[1].matches(&needle, &equalizer);
            if eq_extra_visible {
                if let Some(picked) = widgets::chips(ui, &palette, &names, current) {
                    app.actions.push(match picked.checked_sub(built_in) {
                        Some(user) => Action::ApplyUserEqPreset(user_presets[user].name.clone()),
                        None => Action::ApplyEqPreset(picked),
                    });
                }
                ui.add_space(8.0);
                eq_preset_controls(
                    app,
                    ui,
                    current_user.map(|index| user_presets[index].name.as_str()),
                );
                ui.add_space(10.0);
                eq_curve(ui, &palette, &crate::app::eq_settings(&app.settings));
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    let on = app.settings.eq_on;
                    let mut preamp = app.settings.eq_preamp_db;
                    if eq_slider(
                        ui,
                        &palette,
                        // Translators: short label under the equalizer's preamplifier slider.
                        &pgettext(locale, "equalizer", "Pre"),
                        &mut preamp,
                        on,
                    ) {
                        app.actions.push(Action::SetEqPreamp(preamp));
                    }
                    for (band, hz) in crate::eq::BANDS.iter().enumerate() {
                        let mut gain = app.settings.eq_bands_db[band];
                        if eq_slider(ui, &palette, &hertz(*hz), &mut gain, on) {
                            app.actions.push(Action::SetEqBand(band, gain));
                        }
                    }
                });
            }
        });
    }

    let diagnostics = "Playback diagnostics";
    let diagnostic_rows = [RowText::new(
        "Generate report",
        "audio slow loading playback diagnostics logs issues errors GitHub",
    )];
    if section_matches(&needle, diagnostics, &diagnostic_rows) {
        any_visible = true;
        section(ui, &palette, diagnostics, |ui| {
            use crate::playback_report::{self, Report};
            let id = ui.id().with("playback-report");
            let mut preview = ui.data(|d| d.get_temp::<Option<Report>>(id));
            ui.label("Last 7 playback attempts on this device. Cleared when Vibefy exits.");
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                let label = if preview.is_some() {
                    "Refresh report"
                } else {
                    "Generate report"
                };
                if theme::soft_button(ui, &palette, Some(Icon::AudioLines), label, false).clicked()
                {
                    preview = Some(Report::snapshot());
                    ui.data_mut(|d| d.insert_temp(id, preview.clone()));
                }
                if preview.is_some()
                    && theme::soft_button(ui, &palette, None, "Clear diagnostics", false).clicked()
                {
                    playback_report::clear();
                    preview = None;
                    ui.data_mut(|d| d.remove::<Option<Report>>(id));
                }
            });
            match preview {
                Some(Some(report)) => {
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new(report.text()).monospace().size(12.0));
                    ui.label("Only timing, status and technical codes are included. GitHub opens a draft. Your GitHub username and report will be public if you submit it.");
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        if theme::soft_button(ui, &palette, None, "Review on GitHub ↗", false)
                            .clicked()
                        {
                            app.actions.push(Action::OpenUrl(report.github_url()));
                        }
                        if theme::soft_button(ui, &palette, None, "Copy report", false).clicked() {
                            ui.ctx().copy_text(report.text().to_owned());
                        }
                    });
                }
                Some(None) => {
                    ui.label("Play a track on this device, then refresh the report.");
                }
                None => {}
            }
        });
    }

    let storage = gettext(locale, "Storage");
    let storage_rows = [RowText::new(
        "Cache and disk space",
        "Storage audio artwork lyrics library cache clear free space history sign-in",
    )];
    if section_matches(&needle, &storage, &storage_rows) {
        any_visible = true;
        section(ui, &palette, &storage, |ui| {
            let total = app.cache_usage.as_ref().map(|usage| usage.total());
            ui.horizontal_wrapped(|ui| {
                theme::text(ui,format!("Cache · {}",total.map_or_else(||"Calculating…".into(),crate::storage::size_label)),theme::semibold(16.0),palette.text);
                ui.add_enabled_ui(!app.cache_busy,|ui| {
                    if theme::soft_button(ui,&palette,Some(Icon::Trash),"Clear all cache",false).on_hover_text("Remove downloaded audio, artwork, lyrics and library snapshots. Keep sign-in, settings and history.").clicked() {
                        app.actions.push(Action::MaintainCache(Some(crate::storage::CacheKind::All)));
                    }
                });
                if theme::soft_button(ui,&palette,Some(Icon::CircleAlert),"Clear all app data",false).clicked() {
                    app.actions.push(Action::ShowDialog(crate::model::Dialog::ConfirmResetAppData));
                }
            });
            if total.is_some_and(|bytes| bytes >= crate::storage::ADVISORY_BYTES) {
                ui.colored_label(
                    palette.warning,
                    "Cache exceeds 2 GB. Clearing it is recommended to free disk space.",
                );
            }
            ui.label(egui::RichText::new("Cache is safe to remove. Songs and lyrics may need to download again. Sign-in, settings, history and sync adjustments are kept.").color(palette.secondary));
            ui.add_space(8.0);
            for (kind, title, detail, button) in [
                (
                    crate::storage::CacheKind::Artwork,
                    "Artwork cache",
                    app.dirs.art_cache_dir().display().to_string(),
                    "Clear artwork",
                ),
                (
                    crate::storage::CacheKind::Audio,
                    "Audio cache",
                    app.dirs.audio_cache_dir().display().to_string(),
                    "Clear audio",
                ),
                (
                    crate::storage::CacheKind::Lyrics,
                    "Lyrics cache",
                    app.dirs.lyrics_cache_dir().display().to_string(),
                    "Clear lyrics",
                ),
                (
                    crate::storage::CacheKind::Library,
                    "Library cache",
                    "Temporary playlist, Home and Liked Songs snapshots".into(),
                    "Clear library",
                ),
            ] {
                let size = app.cache_usage.as_ref().map_or_else(
                    || "…".into(),
                    |usage| crate::storage::size_label(usage.bytes(kind)),
                );
                let row = RowText::new(format!("{title} · {size}"), detail);
                filtered_row(ui, &palette, "", &storage, &row, |ui| {
                    ui.add_enabled_ui(!app.cache_busy, |ui| {
                        if theme::soft_button(ui, &palette, Some(Icon::Trash), button, false)
                            .clicked()
                        {
                            app.actions.push(Action::MaintainCache(Some(kind)));
                        }
                    });
                });
            }
            let row = RowText::new(
                gettext(locale, "Play history"),
                format!(
                    "Stored in {}. Kept when clearing cache.",
                    app.dirs.history_file().display()
                ),
            );
            filtered_row(ui, &palette, "", &storage, &row, |ui| {
                if theme::soft_button(ui, &palette, Some(Icon::Trash), "Clear history", false)
                    .clicked()
                {
                    app.actions.push(Action::ClearPlayHistory);
                }
            });
            ui.label(egui::RichText::new("Sign-in is kept in the protected credential store. Cache advisory: 2 GB, at most once per day.").color(palette.secondary));
        });
    }

    let about = gettext(locale, "About");
    let about_rows = [RowText::new(
        format!("Vibefy {}", env!("CARGO_PKG_VERSION")),
        "Vibefy native music player Spotify library YouTube audio Spicy Lyrics equalizer Rust egui",
    )];
    if section_matches(&needle, &about, &about_rows) {
        any_visible = true;
        section(ui, &palette, &about, |ui| {
            ui.horizontal(|ui| {
                let (logo, _) = ui.allocate_exact_size(Vec2::splat(48.0), egui::Sense::hover());
                theme::logo(ui, logo.center(), 48.0);
                ui.vertical(|ui| {
                    theme::text(
                        ui,
                        format!("Vibefy {}", env!("CARGO_PKG_VERSION")),
                        theme::semibold(18.0),
                        palette.text,
                    );
                    ui.label(
                        egui::RichText::new("Native desktop music player").color(palette.secondary),
                    );
                });
            });
            ui.add_space(10.0);
            ui.label("Your Spotify library and playlists, music search and audio playback, unified Spicy Lyrics, built-in Listen Together and a ten-band equalizer.");
            ui.label(egui::RichText::new("Built with Rust and egui. Availability and audio quality depend on the source. Not affiliated with Spotify or YouTube.").color(palette.secondary));
            ui.add_space(8.0);
            credit_link(
                &mut app.actions,
                ui,
                &palette,
                "YouTube Music metadata & session protocol · ytmusicapi (MIT)",
                "https://github.com/sigma67/ytmusicapi",
            );
            credit_link(
                &mut app.actions,
                ui,
                &palette,
                "YouTube sign-in · YTubic functional reference (independent implementation)",
                "https://github.com/NUber-dev/YTubic",
            );
            credit_link(
                &mut app.actions,
                ui,
                &palette,
                "Sign-in window · Microsoft WebView2 / webview2-com (MIT bindings)",
                "https://github.com/wravery/webview2-rs",
            );
            credit_link(
                &mut app.actions,
                ui,
                &palette,
                "Listen Together · inspiration & source",
                "https://github.com/Kyzenkms/spicetify-jam",
            );
            if theme::soft_button(
                ui,
                &palette,
                Some(Icon::Info),
                &gettext(locale, "Keyboard shortcuts"),
                false,
            )
            .clicked()
            {
                app.actions.push(Action::ShowDialog(Dialog::Shortcuts));
            }
            if theme::soft_button(
                ui,
                &palette,
                Some(Icon::Heart),
                "Support Vibefy · Buy me a coffee",
                false,
            )
            .clicked()
            {
                app.actions
                    .push(Action::OpenUrl("https://buymeacoffee.com/spinti".into()));
            }
        });
    }
    let credits = "Credits & open source";
    let credits_rows = [RowText::new(
        "Spotifast",
        "About credits Carmine Paolino MIT interface Rust egui fastframe yt-dlp whisper.cpp LRCLIB",
    )];
    if section_matches(&needle, credits, &credits_rows) {
        any_visible = true;
        section(ui, &palette, credits, |ui| {
            ui.horizontal(|ui| {
                theme::spotifast_logo(ui, 44.0);
                ui.vertical(|ui| {
                    theme::text(
                        ui,
                        "Built on Spotifast",
                        theme::semibold(16.0),
                        palette.text,
                    );
                    ui.label(
                        egui::RichText::new("Original project · base version 0.14.2")
                            .color(palette.secondary),
                    );
                });
            });
            ui.add_space(8.0);
            ui.label("Vibefy is a modified version of Spotifast by Carmine Paolino and its contributors. Its original interface, layout, accessibility, library views, settings and desktop foundation come from their work. The classic mini player is inherited from Spotifast, with Vibefy branding, colors and return-button redesign.");
            ui.label("Copyright (c) 2026 Carmine Paolino. MIT License. The complete original notice is included in LICENSE_SPOTIFAST.txt.");
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                credit_link(
                    &mut app.actions,
                    ui,
                    &palette,
                    "Spotifast · GitHub",
                    "https://github.com/crmne/spotifast",
                );
                credit_link(
                    &mut app.actions,
                    ui,
                    &palette,
                    "Carmine Paolino",
                    widgets::AUTHOR_URL,
                );
                credit_link(
                    &mut app.actions,
                    ui,
                    &palette,
                    "MIT license",
                    "https://github.com/crmne/spotifast/blob/main/LICENSE",
                );
            });
            ui.add_space(10.0);
            ui.label(egui::RichText::new("Also built with Rust, egui/eframe, fastframe, Symphonia, rodio and their open-source dependencies. Music, artwork and lyric rights remain with their owners.").color(palette.secondary));
            ui.horizontal_wrapped(|ui| {
                credit_link(
                    &mut app.actions,
                    ui,
                    &palette,
                    "yt-dlp",
                    "https://github.com/yt-dlp/yt-dlp",
                );
                credit_link(
                    &mut app.actions,
                    ui,
                    &palette,
                    "whisper.cpp",
                    "https://github.com/ggml-org/whisper.cpp",
                );
                credit_link(
                    &mut app.actions,
                    ui,
                    &palette,
                    "LRCLIB",
                    "https://lrclib.net",
                );
            });
        });
    }
    let mods = "Mods";
    let mods_rows = [RowText::new(
        "Spicy Lyrics · More Lyrics · Track Peek",
        "About Mods Spicetify extensions Spikerko Kamiloo13 Grason Chan Track Peek lyrics",
    )];
    if section_matches(&needle, mods, &mods_rows) {
        any_visible = true;
        section(ui, &palette, mods, |ui| {
            ui.label(
                "Spicetify inspirations and provider integrations, adapted natively for Vibefy.",
            );
            ui.add_space(8.0);
            theme::text(ui, "Spicy Lyrics", theme::semibold(15.0), palette.text);
            ui.label("By Spikerko. Inspired the advanced lyrics view and its appearance controls. Original provider and community contributor credits remain attached to their lyrics.");
            ui.horizontal_wrapped(|ui| {
                credit_link(
                    &mut app.actions,
                    ui,
                    &palette,
                    "Spicy Lyrics · GitHub",
                    "https://github.com/Spikerko/spicy-lyrics",
                );
                credit_link(
                    &mut app.actions,
                    ui,
                    &palette,
                    "Spicy Lyrics website",
                    "https://spicylyrics.org/",
                );
            });
            ui.add_space(12.0);
            theme::text(ui, "More Lyrics", theme::semibold(15.0), palette.text);
            ui.label("By Kamiloo13. Supplies an additional lyrics-provider fallback through the native Vibefy adapter.");
            credit_link(
                &mut app.actions,
                ui,
                &palette,
                "More Lyrics · GitHub",
                "https://github.com/Kamiloo13/spicetify-extensions/tree/main/extensions/more-lyrics",
            );
            ui.add_space(12.0);
            theme::text(ui, "SoundVisualizer", theme::semibold(15.0), palette.text);
            ui.label("Includes effects adapted from CaYatur (Çağan Turgut / CaYaDev), MIT. Eight additional Studio scenes react to live audio.");
            credit_link(
                &mut app.actions,
                ui,
                &palette,
                "SoundVisualizer · GitHub",
                "https://github.com/CaYatur/SoundVisualizer",
            );
            ui.add_space(12.0);
            theme::text(ui, "Track Peek", theme::semibold(15.0), palette.text);
            ui.label("Inspired by Spotify Spice by Grason Chan (MIT). Native adjacent-track cards and on-demand audio previews.");
            credit_link(
                &mut app.actions,
                ui,
                &palette,
                "Track Peek · GitHub",
                "https://github.com/grasonchan/spotify-spice",
            );
        });
    }

    if !needle.is_empty() && !any_visible {
        widgets::empty_state(
            ui,
            &palette,
            Icon::Search,
            // Translators: {query} is the text typed into the settings search field.
            &gettext(locale, "No settings for “{query}”").replace("{query}", &needle),
            &gettext(locale, "Try fewer words, or check the spelling."),
        );
    }

    ui.data_mut(|data| data.insert_temp(dirty_id, playback_dirty));

    if changed {
        app.actions.push(Action::SettingsChanged);
    }
}

/// The choices for starting with the computer, left to right when side by
/// side and top to bottom in a column.
fn start_with_computer_choices(
    locale: crate::i18n::Locale,
) -> [(
    Option<fastframe_autostart::Start>,
    std::borrow::Cow<'static, str>,
); 3] {
    use fastframe_autostart::Start;
    [
        (None, pgettext(locale, "start with your computer", "Off")),
        (Some(Start::Window), gettext(locale, "With the window")),
        (
            Some(Start::Hidden),
            if cfg!(target_os = "macos") {
                gettext(locale, "In the menu bar")
            } else {
                gettext(locale, "In the tray")
            },
        ),
    ]
}

/// What the row says under its title: how to finish a registration the
/// system holds for approval, why a start in the tray opens the window
/// while nothing keeps Spotifast there, or what the choices do.
fn start_with_computer_detail(
    locale: crate::i18n::Locale,
    state: Option<fastframe_autostart::State>,
    choice: Option<fastframe_autostart::Start>,
    keeps_running: bool,
) -> std::borrow::Cow<'static, str> {
    use fastframe_autostart::{Start, State};
    if matches!(state, Some(State::NeedsApproval(_))) && choice.is_some() {
        gettext(
            locale,
            "Allow Vibefy in System Settings, General, Login Items.",
        )
    } else if choice == Some(Start::Hidden) && !keeps_running {
        if cfg!(target_os = "macos") {
            gettext(
                locale,
                "Starting in the menu bar needs Keep music playing when the window closes. Until then, the window opens.",
            )
        } else {
            gettext(
                locale,
                "Starting in the tray needs Keep music playing when the window closes. Until then, the window opens.",
            )
        }
    } else if cfg!(target_os = "macos") {
        gettext(
            locale,
            "Open Vibefy when you log in, with its window or in the menu bar.",
        )
    } else {
        gettext(
            locale,
            "Open Vibefy when you log in, with its window or in the tray.",
        )
    }
}

fn start_with_computer_row(
    app: &mut App,
    ui: &mut egui::Ui,
    palette: &Palette,
    needle: &str,
    section: &str,
    row: &RowText<'_>,
    current: Option<fastframe_autostart::Start>,
) {
    let choices = start_with_computer_choices(app.locale);
    let gap = 6.0;
    let width = choices
        .iter()
        .map(|(_, label)| theme::soft_button_width(ui, label))
        .sum::<f32>()
        + gap * (choices.len() - 1) as f32;
    filtered_row_sized(ui, palette, needle, section, row, width, |ui| {
        let mut choose =
            |ui: &mut egui::Ui, start: Option<fastframe_autostart::Start>, label: &str| {
                if theme::soft_button(ui, palette, None, label, current == start).clicked()
                    && current != start
                {
                    app.actions.push(Action::SetStartWithComputer(start));
                }
            };
        if ui.available_width() >= width {
            // Laid right to left, so the last choice goes first.
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (start, label) in choices.iter().rev() {
                    choose(ui, *start, label);
                }
            });
        } else {
            ui.with_layout(Layout::top_down(Align::Max), |ui| {
                ui.spacing_mut().item_spacing.y = gap;
                for (start, label) in &choices {
                    choose(ui, *start, label);
                }
            });
        }
    });
}

/// A band's frequency the short way: 60, 170, 1K, 16K.
/// The interface language: System first, then each language by its own name,
/// so a reader can find theirs whatever language the app is showing.
/// Follow system's palette for light or dark mode: Spotifast's own, or a
/// palette file of that base.
fn credit_link(
    actions: &mut Vec<Action>,
    ui: &mut egui::Ui,
    palette: &Palette,
    label: &str,
    url: &str,
) {
    if theme::soft_button(ui, palette, Some(Icon::Globe), label, false)
        .on_hover_text(format!("Open in browser: {url}"))
        .clicked()
    {
        actions.push(Action::OpenUrl(url.to_owned()));
    }
}

fn language_picker(app: &mut App, ui: &mut egui::Ui) {
    let locale = app.locale;
    let system = pgettext(locale, "language", "System");
    let current = app.settings.language;
    let selected = match current {
        LanguageChoice::System => system.clone(),
        LanguageChoice::Locale(chosen) => chosen.native_name().into(),
    };
    let response = egui::ComboBox::from_id_salt("interface_language")
        .selected_text(selected.as_ref())
        .width(200.0_f32.min(ui.available_width()))
        // As many languages as a menu holds before it scrolls, not five.
        .height(1000.0)
        .show_ui(ui, |ui| {
            let choices = std::iter::once((LanguageChoice::System, system.clone())).chain(
                crate::i18n::LOCALES
                    .iter()
                    .map(|&each| (LanguageChoice::Locale(each), each.native_name().into())),
            );
            for (choice, label) in choices {
                if ui
                    .selectable_label(current == choice, label.as_ref())
                    .clicked()
                    && current != choice
                {
                    app.actions.push(Action::SetLanguage(choice));
                }
            }
        });
    let name = gettext(locale, "Language");
    response.response.widget_info(|| {
        let mut info =
            egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, ui.is_enabled(), name.as_ref());
        info.current_text_value = Some(selected.to_string());
        info
    });
}

fn hertz(hz: f32) -> String {
    if hz >= 1000.0 {
        format!("{}K", (hz / 1000.0).round() as u32)
    } else {
        format!("{}", hz.round() as u32)
    }
}

/// One vertical slider in the app's own style: the track filled from
/// 0 dB, the handle in the middle when flat, a double-click to put it
/// back there. Returns whether it moved.
fn eq_slider(ui: &mut egui::Ui, palette: &Palette, label: &str, value: &mut f32, on: bool) -> bool {
    use egui::{Rect, Stroke, pos2, vec2};
    let range = crate::eq::RANGE_DB;
    ui.vertical(|ui| {
        let (rect, response) =
            ui.allocate_exact_size(vec2(30.0, 118.0), egui::Sense::click_and_drag());
        let track = Rect::from_center_size(rect.center(), vec2(4.0, rect.height() - 20.0));
        let y_of = |db: f32| track.bottom() - (db + range) / (2.0 * range) * track.height();
        let mut changed = false;
        if response.double_clicked() {
            *value = 0.0;
            changed = true;
        } else if (response.dragged() || response.clicked())
            && let Some(pos) = response.interact_pointer_pos()
        {
            let db = (track.bottom() - pos.y) / track.height() * 2.0 * range - range;
            let db = (db.clamp(-range, range) * 10.0).round() / 10.0;
            if db != *value {
                *value = db;
                changed = true;
            }
        }
        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            painter.rect_filled(track, 2.0, palette.surface_active);
            let fill = if on { palette.accent } else { palette.dim };
            let (top, bottom) = (y_of(value.max(0.0)), y_of(value.min(0.0)));
            painter.rect_filled(
                Rect::from_min_max(pos2(track.left(), top), pos2(track.right(), bottom)),
                2.0,
                fill,
            );
            painter.hline(
                (track.left() - 3.0)..=(track.right() + 3.0),
                y_of(0.0),
                Stroke::new(1.0, palette.dim),
            );
            let handle = pos2(track.center().x, y_of(*value));
            painter.circle_filled(handle, 7.0, palette.text);
            if response.hovered() || response.dragged() {
                painter.text(
                    pos2(track.center().x, rect.top() + 2.0),
                    egui::Align2::CENTER_TOP,
                    format!("{value:+.1}"),
                    theme::regular(11.0),
                    palette.secondary,
                );
            }
        }
        theme::text(ui, label, theme::regular(11.5), palette.secondary);
        changed
    })
    .inner
}

/// The equalizer's response over the audible range, the bands marked on
/// it: the shape says what a row of numbers cannot.
fn eq_curve(ui: &mut egui::Ui, palette: &Palette, settings: &crate::eq::EqSettings) {
    use egui::{Shape, Stroke, pos2, vec2};
    let width = ui.available_width().min(720.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, 120.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, theme::RADIUS as f32, palette.surface);
    let plot = rect.shrink2(vec2(10.0, 12.0));
    let (low, high) = (20f32.log10(), 20_000f32.log10());
    let x_of = |hz: f32| plot.left() + (hz.log10() - low) / (high - low) * plot.width();
    let y_of = |db: f32| {
        plot.center().y
            - db.clamp(-crate::eq::RANGE_DB, crate::eq::RANGE_DB) / crate::eq::RANGE_DB
                * plot.height()
                / 2.0
    };
    for db in [-12.0, -6.0, 0.0, 6.0, 12.0] {
        let color = if db == 0.0 {
            palette.dim
        } else {
            palette.outline
        };
        painter.hline(plot.x_range(), y_of(db), Stroke::new(1.0, color));
    }
    for hz in crate::eq::BANDS {
        painter.vline(x_of(hz), plot.y_range(), Stroke::new(1.0, palette.outline));
    }
    let curve = settings.curve();
    let points: Vec<egui::Pos2> = (0..=240)
        .map(|step| {
            let t = step as f32 / 240.0;
            let hz = 10f32.powf(low + t * (high - low));
            pos2(plot.left() + t * plot.width(), y_of(curve.db_at(hz)))
        })
        .collect();
    let color = if settings.on {
        palette.accent
    } else {
        palette.dim
    };
    painter.add(Shape::line(points, Stroke::new(2.0, color)));
    for (hz, db) in crate::eq::BANDS.iter().zip(settings.bands_db) {
        painter.circle_filled(pos2(x_of(*hz), y_of(db + settings.preamp_db)), 3.0, color);
    }
}

#[cfg(test)]
mod tests {
    use super::{RowText, row_matches, section_matches};

    /// macOS has a menu bar where Linux and Windows have a tray, and the
    /// start-up choices say so (#1006).
    #[test]
    fn starting_hidden_names_the_menu_bar_on_macos_and_the_tray_elsewhere() {
        use fastframe_autostart::{Start, State};
        let locale = crate::i18n::Locale::English;
        let [_, _, (_, hidden)] = super::start_with_computer_choices(locale);
        let texts = [
            hidden.into_owned(),
            super::start_with_computer_detail(
                locale,
                Some(State::On(Start::Hidden)),
                Some(Start::Hidden),
                false,
            )
            .into_owned(),
            super::start_with_computer_detail(locale, Some(State::Off), None, true).into_owned(),
        ];
        for text in texts {
            if cfg!(target_os = "macos") {
                assert!(
                    text.contains("menu bar") && !text.contains("tray"),
                    "{text}"
                );
            } else {
                assert!(
                    text.contains("tray") && !text.contains("menu bar"),
                    "{text}"
                );
            }
        }
    }

    /// Save preset saves the typed name, and the saved preset in use offers
    /// its Delete (#702).
    #[test]
    fn studio_settings_categories_select_and_search() {
        use crate::model::Action;
        use egui::accesskit::{Action as AccessibleAction, ActionRequest, TreeId};
        let root = std::env::temp_dir().join(format!(
            "studio-category-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        let mut app = crate::app::App::new(
            &crate::backend::Waker::default(),
            crate::paths::AppDirs {
                config: root.join("config"),
                state: root.join("state"),
                cache: root.join("cache"),
            },
            crate::settings::Settings::default(),
            crate::app::AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        crate::theme::install(&ctx);
        let frame = |app: &mut crate::app::App, events| {
            app.actions.clear();
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(960.0, 2400.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| super::show(app, ui),
            );
            output.textures_delta.clear();
            output.platform_output.accesskit_update.unwrap()
        };
        let click = |tree: &egui::accesskit::TreeUpdate, label: &str| {
            let (id, node) = tree
                .nodes
                .iter()
                .find(|(_, node)| node.label() == Some(label))
                .unwrap_or_else(|| panic!("missing {label}"));
            assert!(!node.is_disabled(), "{label} is enabled");
            vec![egui::Event::AccessKitActionRequest(ActionRequest {
                target_tree: TreeId::ROOT,
                target_node: *id,
                action: AccessibleAction::Click,
                data: None,
            })]
        };

        let closed = frame(&mut app, vec![]);
        assert!(
            !closed
                .nodes
                .iter()
                .any(|(_, n)| n.label() == Some("Aurora"))
        );
        let opened = frame(&mut app, click(&closed, "Themes"));
        for label in ["Dark", "Light", "Follow system", "Liquid Glass"] {
            assert!(
                opened.nodes.iter().any(|(_, n)| n.label() == Some(label)),
                "{label}"
            );
        }
        for label in [
            "Spotify",
            "Obsidian Cyan",
            "Night Drive",
            "Transparency",
            "Refraction",
            "Tinted",
        ] {
            assert!(
                !opened.nodes.iter().any(|(_, n)| n.label() == Some(label)),
                "{label}"
            );
        }
        let _ = frame(&mut app, click(&opened, "Aurora"));
        let choice = app
            .actions
            .drain(..)
            .find(|a| matches!(a, Action::SetCustomTheme(_)))
            .unwrap();
        app.apply(choice, &ctx);
        assert_eq!(
            app.settings.fixed_palette(),
            Some(
                crate::theme::studio::find("Vibefy - Aurora.json")
                    .unwrap()
                    .palette
            )
        );
        let themes = frame(&mut app, vec![]);
        let _ = frame(&mut app, click(&themes, "Liquid Glass"));
        assert_eq!(
            app.settings.button_finish,
            crate::theme::studio::Finish::Glass
        );
        assert_eq!(app.settings.sidebar_width, 304.);
        assert_eq!(
            app.settings.custom_theme.as_deref(),
            Some("Vibefy - Aurora.json")
        );
        let colors = crate::theme::studio::tokens(app.settings.custom_theme.as_deref()).unwrap();
        assert_eq!(colors[10], 0x6dffc0);
        assert_eq!(colors[12], 0xb59cff);
        let glass = frame(&mut app, vec![]);
        assert!(!glass.nodes.iter().any(|(_, n)| matches!(
            n.label(),
            Some("Clear" | "Tinted" | "Transparency" | "Blur" | "Edge highlights" | "Refraction")
        )));
        let _ = frame(&mut app, click(&glass, "Dark"));
        assert!(
            app.actions
                .iter()
                .any(|a| matches!(a, Action::SetTheme(crate::settings::ThemeChoice::Dark)))
        );
        ctx.data_mut(|d| {
            d.insert_temp(
                egui::Id::new(super::SETTINGS_FILTER_ID),
                String::from("cherry"),
            )
        });
        let results = frame(&mut app, vec![]);
        assert!(
            results
                .nodes
                .iter()
                .any(|(_, n)| n.label() == Some("Cherry Cola"))
        );
        assert!(
            !results
                .nodes
                .iter()
                .any(|(_, n)| n.label() == Some("Aurora"))
        );
    }
    #[test]
    fn equalizer_preset_controls_save_and_delete_by_name() {
        use crate::model::Action;
        use egui::accesskit::{Action as AccessibleAction, ActionRequest, TreeId};
        let root = std::env::temp_dir().join(format!(
            "spotifast-eq-presets-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        let mut app = crate::app::App::new(
            &crate::backend::Waker::default(),
            crate::paths::AppDirs {
                config: root.join("config"),
                state: root.join("state"),
                cache: root.join("cache"),
            },
            crate::settings::Settings::default(),
            crate::app::AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        crate::theme::install(&ctx);
        let frame = |app: &mut crate::app::App, current: Option<&str>, events| {
            app.actions.clear();
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(800.0, 400.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| super::eq_preset_controls(app, ui, current),
            );
            output.textures_delta.clear();
            output.platform_output.accesskit_update.unwrap()
        };
        let click = |tree: &egui::accesskit::TreeUpdate, label: &str| {
            let (id, node) = tree
                .nodes
                .iter()
                .find(|(_, node)| node.label() == Some(label))
                .unwrap_or_else(|| panic!("missing {label}"));
            assert!(!node.is_disabled(), "{label} is enabled");
            vec![egui::Event::AccessKitActionRequest(ActionRequest {
                target_tree: TreeId::ROOT,
                target_node: *id,
                action: AccessibleAction::Click,
                data: None,
            })]
        };
        let tree = frame(&mut app, None, vec![]);
        assert!(
            tree.nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Save preset") && node.is_disabled()),
            "nothing to save without a name"
        );
        assert!(
            !tree.nodes.iter().any(|(_, node)| node
                .label()
                .is_some_and(|label| label.starts_with("Delete"))),
            "a built-in preset cannot be deleted"
        );
        // Type into the field: focus it first, then send the text.
        let field = tree
            .nodes
            .iter()
            .find(|(_, node)| node.role() == egui::accesskit::Role::TextInput)
            .map(|(id, _)| *id)
            .expect("the name field");
        frame(
            &mut app,
            None,
            vec![egui::Event::AccessKitActionRequest(ActionRequest {
                target_tree: TreeId::ROOT,
                target_node: field,
                action: AccessibleAction::Focus,
                data: None,
            })],
        );
        frame(&mut app, None, vec![egui::Event::Text("AirPods".into())]);
        let tree = frame(&mut app, None, vec![]);
        frame(&mut app, None, click(&tree, "Save preset"));
        assert!(
            app.actions
                .iter()
                .any(|action| matches!(action, Action::SaveEqPreset(name) if name == "AirPods")),
            "{:?}",
            app.actions
        );
        let tree = frame(&mut app, Some("AirPods"), vec![]);
        frame(&mut app, Some("AirPods"), click(&tree, "Delete “AirPods”"));
        assert!(
            app.actions
                .iter()
                .any(|action| matches!(action, Action::DeleteEqPreset(name) if name == "AirPods"))
        );
        app.backend.shutdown();
    }

    #[test]
    fn empty_filter_matches_everything() {
        assert!(row_matches(
            "",
            "Normalize volume",
            "Keep loud tracks level"
        ));
        assert!(section_matches(
            "",
            "Playback on this computer",
            &[RowText::new("Status", "Spotify")]
        ));
    }

    #[test]
    fn row_matches_title_or_description_case_insensitively() {
        assert!(row_matches(
            "volume",
            "Normalize volume",
            "Keep loud tracks level"
        ));
        assert!(row_matches(
            "VOLUME",
            "Normalize volume",
            "Keep loud tracks level"
        ));
        assert!(row_matches(
            "quiet",
            "Normalize volume",
            "Keep loud and quiet tracks level"
        ));
        assert!(!row_matches(
            "theme",
            "Normalize volume",
            "Keep loud tracks level"
        ));
    }

    #[test]
    fn section_matches_title_or_any_row() {
        let rows = [
            RowText::new("Normalize volume", "Keep loud and quiet tracks level"),
            RowText::new("Autoplay", "Keep playing similar songs"),
        ];
        assert!(section_matches(
            "playback",
            "Playback on this computer",
            &rows
        ));
        assert!(section_matches(
            "autoplay",
            "Playback on this computer",
            &rows
        ));
        assert!(section_matches("quiet", "Playback on this computer", &rows));
        assert!(!section_matches(
            "theme",
            "Playback on this computer",
            &rows
        ));
    }

    #[test]
    fn the_slider_fill_stops_under_its_handle() {
        let ctx = egui::Context::default();
        let palette = crate::theme::Palette::dark();
        crate::theme::install(&ctx);
        crate::theme::apply(&ctx, &palette);
        let mut output = ctx.run_ui(Default::default(), |ui| {
            let mut style = (**ui.style()).clone();
            super::slider_rail_style(&mut style, &palette);
            // egui paints the accent fill this far past the handle's centre,
            // and the handle's radius is at least this for a slider of the
            // settings' height.
            let overshoot = f32::from(style.visuals.widgets.inactive.corner_radius.nw);
            let handle = style.spacing.interact_size.y / 2.5;
            assert!(overshoot < handle, "{overshoot} >= {handle}");

            super::slider_value_style(&mut style, &palette);
            assert_eq!(
                style.visuals.widgets.inactive.corner_radius,
                egui::CornerRadius::same(14)
            );
        });
        output.textures_delta.clear();
    }

    #[test]
    fn a_setting_slider_draws_its_rail_and_value_box() {
        let ctx = egui::Context::default();
        let palette = crate::theme::Palette::dark();
        crate::theme::install(&ctx);
        crate::theme::apply(&ctx, &palette);
        let mut value = 42u32;
        let mut output = ctx.run_ui(Default::default(), |ui| {
            let response =
                super::setting_slider(ui, &palette, &mut value, 2..=300, |s| s, |v| v.suffix(" s"));
            // The rail and the box sit side by side, so together they are
            // wider than the rail alone.
            assert!(response.rect.width() > ui.spacing().slider_width);
        });
        output.textures_delta.clear();
    }
}
