pub const PROCESS: &str = "VibefyRadio.exe";

// Unpackaged SMTC sessions expose an executable name, sometimes a path.
pub fn is_vibefy(id: &str) -> bool {
    let name = id.rsplit(['/', '\\']).next().unwrap_or_default();
    name.eq_ignore_ascii_case(PROCESS) || name.eq_ignore_ascii_case("VibefyRadio")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_player_only() {
        for id in ["VibefyRadio.exe", "VibefyRadio", r"C:\Apps\VibefyRadio.EXE"] {
            assert!(is_vibefy(id));
        }
        for id in ["vibefy.exe", "Spotify.exe", "NotVibefy.exe", "VibefyRadio.exe.bak", "chrome.exe", ""] {
            assert!(!is_vibefy(id));
        }
    }
}
