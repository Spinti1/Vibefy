pub const PROCESS: &str = "vibefy.exe";

// Unpackaged SMTC sessions expose an executable name, sometimes a path.
pub fn is_vibefy(id: &str) -> bool {
    let name = id.rsplit(['/', '\\']).next().unwrap_or_default();
    name.eq_ignore_ascii_case(PROCESS) || name.eq_ignore_ascii_case("vibefy")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_player_only() {
        for id in ["vibefy.exe", "Vibefy", r"C:\Apps\Vibefy.EXE"] {
            assert!(is_vibefy(id));
        }
        for id in ["Spotify.exe", "NotVibefy.exe", "vibefy.exe.bak", "chrome.exe", ""] {
            assert!(!is_vibefy(id));
        }
    }
}
