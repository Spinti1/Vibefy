//! Spotifast's internals, exposed so diagnostics and tests can reach them.

pub mod account_cache;
pub mod addons;
pub mod api;
pub mod app;
mod offline_audio;
#[cfg(windows)]
mod discord_presence;
mod crossfade;
pub mod juice_catalog;
#[cfg(windows)]
mod game_radio;
#[cfg(windows)]
pub mod radio_tablet;
#[cfg(windows)]
mod radio_install;
#[cfg(target_os = "linux")]
pub mod appearance;
pub mod audio_match;
pub mod audio_only_mp4;
pub mod auth;
pub mod auto_sync;
pub mod autoscroll;
pub mod backend;
pub mod bidi;
pub mod cast;
pub mod credentials;
#[cfg(any(test, feature = "demo"))]
pub mod demo;
pub mod device_history;
pub mod emoji;
pub mod eq;
pub mod google_youtube;
pub mod history;
mod listening_stats;
mod recommendations;
pub mod nearby;
pub mod http;
pub mod i18n;
pub mod images;
pub mod jam;
pub mod liked;
pub mod limiter;
pub mod link;
pub mod local_tags;
pub mod lyrics;
#[cfg(target_os = "macos")]
pub mod mac_links;
#[cfg(target_os = "macos")]
pub mod mac_menu;
#[cfg(target_os = "macos")]
pub mod mac_notch;
#[cfg(target_os = "macos")]
pub mod mac_touchbar_crash_guard;
pub mod made_for_you;
pub mod mod_animation;
pub mod mod_packages;
pub mod mod_tempo;
pub mod model;
pub mod motion;
pub mod library_covers;
pub mod music;
#[path = "music/lookup.rs"]
pub mod music_lookup;
pub mod music_accounts;
pub mod music_session;
pub mod new_releases;
pub mod notch;
mod oauth_transport;
pub mod opener;
pub mod paths;
pub mod personal_library;
pub mod playlist_backup;

pub mod peek;
pub mod player;
mod progressive_audio;
mod recording_signal;
pub mod playlist_cover;
pub mod playlist_share;
pub mod playlist_outbox;
mod playlist_recovery;
pub mod playlist_tools;
mod playlist_visibility;
pub mod power;
pub mod prerelease;
pub mod public_spotify;
pub mod recording_match;
pub mod resample;
pub mod search;
pub mod session_reads;
pub mod settings;
pub mod single_instance;
pub mod sink;
pub mod skin;
pub mod sonos;
pub mod spicy_lyrics;
pub mod spotify_library;
pub mod spotify_match;
pub mod spotify_page;
pub mod spotify_sync;
pub mod storage;
pub mod system_fonts;
pub mod theme;
pub mod thumbbar;
mod title_similarity;
pub mod ui;
mod unreleased_world;
pub mod updates;
pub mod util;
pub mod vis;
pub mod visual_rate;
pub mod winamp;
pub mod window;
pub mod youtube_browser;
pub mod zeroconf;

pub mod visualizers;

pub mod backgrounds;

mod audio_health;
mod device_sync;
