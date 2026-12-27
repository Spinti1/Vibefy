//! Spotifast desktop command.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod entrypoint;

fn main() -> eframe::Result<()> {
    #[cfg(windows)]
    if std::env::args().nth(1).as_deref() == Some("--radio-tablet") {
        return spotifast::radio_tablet::run(
            std::env::args()
                .nth(2)
                .and_then(|s| s.parse().ok())
                .unwrap_or(0),
        );
    }
    entrypoint::run()
}
