pub fn clean(raw: &str) -> String {
    let mut name = raw.trim();
    loop {
        let before = name;
        for tag in ["(cut)", "[cut]", "{cut}", " - cut", " – cut", " — cut", " cut"] {
            if let Some((head, tail)) = name.split_at_checked(name.len().saturating_sub(tag.len()))
                && tail.eq_ignore_ascii_case(tag) && !head.trim().is_empty() {
                name = head.trim_end();
            }
        }
        for tag in ["(cut)", "[cut]", "{cut}", "cut -", "cut:", "cut –"] {
            if let Some((head, tail)) = name.split_at_checked(tag.len())
                && head.eq_ignore_ascii_case(tag) && !tail.trim().is_empty() {
                name = tail.trim_start();
            }
        }
        if name == before { return name.to_owned(); }
    }
}

#[test]
fn strips_labels_only() {
    for s in ["Orbit [CUT]", "Orbit (Cut)", "Cut - Orbit", "Orbit – Cut", "Orbit Cut", "Orbit"] {
        assert_eq!(clean(s), "Orbit");
    }
    for s in ["Cut Me Off", "Cutthroat", "Scurtă", "Shortcut", "Cut"] {
        assert_eq!(clean(s), s);
    }
}
