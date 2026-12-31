//! Native mapping of the bundled theme tokens. RGB for solid colours, RGBA for layers.
use super::{CustomTheme, Palette};
use egui::Color32;
// bg-top, bg-bottom, accent, text, muted, faint, ink, bg-glow, surface-bg, surface-border, button-active-bg, button-active-color, play-bg, play-color
#[rustfmt::skip]
pub const COLORS: &[(&str, [u32;14])] = &[
    ("From the song", [0x241c42, 0x0d0a1a, 0xc0adff, 0xf7f5ff, 0xb9b0d6, 0x8f87ab, 0x150f2b, 0x9a7cff47, 0xc0adff1f, 0xd8ccff24, 0xc0adff, 0x150f2b, 0xc0adff, 0x150f2b]),
    ("Obsidian Cyan", [0x0e1624, 0x06090f, 0x38e8ff, 0xeef6ff, 0x98aec4, 0x6c839c, 0x061018, 0x38e8ff33, 0x14223670, 0x78e0ff24, 0x38e8ff, 0x061018, 0x38e8ff, 0x061018]),
    ("Aurora", [0x0c2a2e, 0x0a0a1c, 0x6dffc0, 0xecfff6, 0xa3cdbf, 0x789d92, 0x04211a, 0x5cffb047, 0x8affd01f, 0xb59cff24, 0x6dffc0, 0x04211a, 0xb59cff, 0x04211a]),
    ("Catppuccin Mocha", [0x181825, 0x11111b, 0xcba6f7, 0xcdd6f4, 0xa6adc8, 0x7f849c, 0x11111b, 0xcba6f733, 0x45475a80, 0xcdd6f414, 0xcba6f7, 0x11111b, 0xcba6f7, 0x11111b]),
    ("Cherry Cola", [0x2c1014, 0x0f0506, 0xff6f86, 0xfff0f1, 0xd0a4a9, 0x9f777c, 0x24060b, 0xff3b5c47, 0xff96a41f, 0xffc4cb24, 0xff6f86, 0x24060b, 0xff6f86, 0x24060b]),
    ("Crimson Night", [0x1a0b10, 0x0c0508, 0xff4d6d, 0xfdf0f3, 0xc29ca5, 0x8f6b74, 0x16060b, 0xff4d6d38, 0x3a162275, 0xff829b1f, 0xff4d6d, 0x16060b, 0xff4d6d, 0x16060b]),
    ("Deep Sea", [0x062a3c, 0x030f1a, 0x4fe0d0, 0xe6fbff, 0x9cc3cd, 0x6d949f, 0x04202c, 0x3cdcd233, 0x78d7e61a, 0xaaebf51f, 0x4fe0d0, 0x04202c, 0x4fe0d0, 0x04202c]),
    ("Dracula", [0x282a36, 0x1b1c25, 0xbd93f9, 0xf8f8f2, 0xb4b9d2, 0x8088b0, 0x1b1c25, 0xbd93f933, 0x44475a99, 0xf8f8f214, 0xbd93f9, 0x1b1c25, 0x50fa7b, 0x1b1c25]),
    ("Ember", [0x2b1512, 0x120808, 0xff9b6a, 0xfff1ea, 0xd1aea1, 0x9c7b70, 0x1d0d0a, 0xff6e3c4d, 0xffaa821a, 0xffc8af1f, 0xff8a55, 0x1d0d0a, 0xffb48f, 0x1d0d0a]),
    ("Espresso", [0x2a1d16, 0x120b08, 0xe8b98a, 0xfbf3ea, 0xc9b09b, 0x9a8371, 0x22140b, 0xd9a06647, 0xe8c4a01f, 0xffe2c424, 0xe8b98a, 0x22140b, 0xe8b98a, 0x22140b]),
    ("Everforest", [0x2d353b, 0x232a2e, 0xa7c080, 0xd3c6aa, 0xa9b1a4, 0x859289, 0x232a2e, 0xa7c08024, 0x4f585e80, 0xd3c6aa14, 0xa7c080, 0x232a2e, 0xa7c080, 0x232a2e]),
    ("Gruvbox", [0x282828, 0x1d2021, 0xfabd2f, 0xebdbb2, 0xbdae93, 0x928374, 0x1d2021, 0xfe801929, 0x50494580, 0xebdbb214, 0xfabd2f, 0x1d2021, 0xfe8019, 0x1d2021]),
    ("Honey", [0x2e2008, 0x120c03, 0xffcb57, 0xfff8e6, 0xd2bd8f, 0xa08d63, 0x271a02, 0xffb92e47, 0xffd9821f, 0xffe9b824, 0xffcb57, 0x271a02, 0xffcb57, 0x271a02]),
    ("Ice", [0x10243a, 0x070d18, 0xa8e2ff, 0xf0f9ff, 0xa9c1d4, 0x7c94a8, 0x061a29, 0x8fd8ff47, 0xb8e6ff1f, 0xd8f2ff24, 0xa8e2ff, 0x061a29, 0xa8e2ff, 0x061a29]),
    ("Lavender", [0x261d3f, 0x0f0b1b, 0xccb2ff, 0xf8f4ff, 0xbbaed6, 0x9084ab, 0x1a0f33, 0xb58cff47, 0xd2bcff1f, 0xe4d6ff24, 0xccb2ff, 0x1a0f33, 0xccb2ff, 0x1a0f33]),
    ("Mint", [0x0f2b25, 0x061210, 0x7df5cb, 0xeffff9, 0xa2c9bb, 0x76998d, 0x04241a, 0x4effc047, 0x9affdc1f, 0xc8ffec24, 0x7df5cb, 0x04241a, 0x7df5cb, 0x04241a]),
    ("Nord", [0x2e3440, 0x242933, 0x88c0d0, 0xeceff4, 0xb8c2d3, 0x8b97ab, 0x2e3440, 0x88c0d029, 0x4c566a73, 0xd8dee914, 0x88c0d0, 0x2e3440, 0x88c0d0, 0x2e3440]),
    ("Rosé Pine", [0x1f1d2e, 0x191724, 0xebbcba, 0xe0def4, 0xa5a1bf, 0x7c7894, 0x191724, 0xeb6f9229, 0x403d528c, 0xe0def414, 0xebbcba, 0x191724, 0xeb6f92, 0x191724]),
    ("Sakura", [0x3a1d33, 0x180c18, 0xffa6c9, 0xfff0f6, 0xd6aec2, 0xa07c90, 0x2a1024, 0xff96c342, 0xffb4d21a, 0xffd2e41f, 0xff9cc3, 0x2a1024, 0xffc4da, 0x2a1024]),
    ("Synthwave", [0x2b1150, 0x0d0620, 0xff7ce0, 0xfdf0ff, 0xc3a6da, 0x957bab, 0x25052a, 0xff4fd847, 0xff9cec1f, 0x7df0ff24, 0xff7ce0, 0x25052a, 0x6ff0ff, 0x25052a]),
    ("Tokyo Night", [0x1a1b26, 0x13141c, 0x7aa2f7, 0xc0caf5, 0x9aa5ce, 0x737aa2, 0x13141c, 0x7aa2f733, 0x3b426180, 0xc0caf514, 0x7aa2f7, 0x13141c, 0xbb9af7, 0x13141c]),
    ("True Black", [0x000000, 0x000000, 0xffffff, 0xf4f4f4, 0xa6a6a6, 0x7d7d7d, 0x000000, 0, 0xffffff12, 0xffffff1a, 0xffffff, 0x000000, 0xffffff, 0x000000]),
    ("Midnight Gold", [0x16140f, 0x0a0906, 0xe6c068, 0xf7f1e3, 0xbfb49a, 0x89816e, 0x090805, 0xb98a2e42, 0xd2ba811a, 0xd2ba8124, 0xe6c068, 0x090805, 0xeacb83, 0x090805]),
    ("Blood Moon", [0x24100e, 0x0e0606, 0xff6a4d, 0xffece7, 0xcfa69e, 0x987670, 0x0d0505, 0xc4281c42, 0xe788761a, 0xe7887624, 0xff6a4d, 0x0d0505, 0xff856d, 0x0d0505]),
    ("Arctic Fox", [0x20262e, 0x12161b, 0xdfe9f2, 0xf4f8fb, 0xa9b7c4, 0x7d8994, 0x101418, 0x8fb2cc42, 0xc4d0db1a, 0xc4d0db24, 0xdfe9f2, 0x101418, 0xe5edf4, 0x101418]),
    ("Matcha", [0x1d2418, 0x0f130c, 0xb9d68a, 0xf2f6e8, 0xaebb9c, 0x808b72, 0x0e110b, 0x7fa65042, 0xb4c8931a, 0xb4c89324, 0xb9d68a, 0x0e110b, 0xc6dd9f, 0x0e110b]),
    ("Neon Tokyo", [0x17102a, 0x090614, 0xff4fa3, 0xf8efff, 0xb4a5d0, 0x82759b, 0x080512, 0x21d4fd42, 0xda7aba1a, 0xda7aba24, 0xff4fa3, 0x080512, 0xff6fb4, 0x080512]),
    ("Vaporwave", [0x2a1a3d, 0x140d24, 0x7df3e1, 0xfdf0ff, 0xc2aedb, 0x917fa8, 0x120c20, 0xff8ad842, 0xa0d0de1a, 0xa0d0de24, 0x7df3e1, 0x120c20, 0x94f5e6, 0x120c20]),
    ("Desert Dusk", [0x2c1d1c, 0x140d10, 0xf4a96b, 0xfff0e4, 0xccb0a2, 0x998177, 0x120c0e, 0xd3566a42, 0xe0ac861a, 0xe0ac8624, 0xf4a96b, 0x120c0e, 0xf6b886, 0x120c0e]),
    ("Emerald City", [0x0b2420, 0x05110f, 0x3fe0a8, 0xe6fbf4, 0x97c2b4, 0x6a8f85, 0x040f0e, 0x12a37c42, 0x6bd1ae1a, 0x6bd1ae24, 0x3fe0a8, 0x040f0e, 0x62e6b8, 0x040f0e]),
    ("Royal Velvet", [0x22123a, 0x10081e, 0xd9b45f, 0xf7efff, 0xbba9d6, 0x8a79a4, 0x0e071b, 0x8a4fe042, 0xcaae9a1a, 0xcaae9a24, 0xd9b45f, 0x0e071b, 0xe0c27c, 0x0e071b]),
    ("Graphite", [0x1c1c1e, 0x0f0f10, 0xd4d4d8, 0xf4f4f5, 0xa8a8b0, 0x7b7b81, 0x0e0e0e, 0x7a7a8242, 0xbebec41a, 0xbebec424, 0xd4d4d8, 0x0e0e0e, 0xdcdcdf, 0x0e0e0e]),
    ("Peach Fuzz", [0x2a1e1d, 0x151010, 0xffb8a0, 0xfff3ee, 0xcdb3ab, 0x99837e, 0x130e0e, 0xff8f7a42, 0xe6b6a61a, 0xe6b6a624, 0xffb8a0, 0x130e0e, 0xffc5b1, 0x130e0e]),
    ("Electric Blue", [0x0b1534, 0x050918, 0x5b9dff, 0xeaf1ff, 0x9fb0d8, 0x707ea4, 0x040816, 0x1f5bff42, 0x7da6ec1a, 0x7da6ec24, 0x5b9dff, 0x040816, 0x79afff, 0x040816]),
    ("Mango", [0x291c0c, 0x130d05, 0xffb52e, 0xfff6e6, 0xcdb68f, 0x998565, 0x110c04, 0xff7a1a42, 0xe6b65e1a, 0xe6b65e24, 0xffb52e, 0x110c04, 0xffc254, 0x110c04]),
    ("Forest Rain", [0x17211d, 0x0b110f, 0x8fcfa6, 0xeaf4ee, 0xa1b6aa, 0x75867d, 0x0a0f0e, 0x3f7a6242, 0x98c2a81a, 0x98c2a824, 0x8fcfa6, 0x0a0f0e, 0xa3d8b6, 0x0a0f0e]),
    ("Lilac Haze", [0x262334, 0x13111c, 0xc9b6ff, 0xf5f1ff, 0xb3abc9, 0x867f99, 0x110f19, 0x8f79d842, 0xbeb0e41a, 0xbeb0e424, 0xc9b6ff, 0x110f19, 0xd3c3ff, 0x110f19]),
    ("Copper", [0x1f2023, 0x101113, 0xe39a6c, 0xf7f0eb, 0xb8b0aa, 0x87827f, 0x0e0f11, 0xa85a3242, 0xcea58b1a, 0xcea58b24, 0xe39a6c, 0x0e0f11, 0xe8ac86, 0x0e0f11]),
    ("Lagoon", [0x0a2730, 0x051318, 0x54e0dc, 0xe8fbfb, 0x98bdc4, 0x6b8d95, 0x041116, 0x1a9cb042, 0x76ced01a, 0x76ced024, 0x54e0dc, 0x041116, 0x73e6e2, 0x041116]),
    ("Bubblegum", [0x2c1430, 0x150918, 0xff86cf, 0xfff0fa, 0xcfa8c8, 0x9b7997, 0x130816, 0x5aa8ff42, 0xe797cc1a, 0xe797cc24, 0xff86cf, 0x130816, 0xff9cd8, 0x130816]),
    ("Whisky", [0x241a12, 0x110c08, 0xe0a050, 0xf9eedf, 0xc0aa90, 0x8e7c68, 0x0f0b07, 0x8f4e1c42, 0xd0a5701a, 0xd0a57024, 0xe0a050, 0x0f0b07, 0xe6b170, 0x0f0b07]),
    ("Solar Flare", [0x1a0f14, 0x0a0608, 0xffd23f, 0xfff7e6, 0xc9b0a8, 0x917c79, 0x090507, 0xff3d2e42, 0xe4c1741a, 0xe4c17424, 0xffd23f, 0x090507, 0xffda62, 0x090507]),
    ("Ultraviolet", [0x180d33, 0x0a051a, 0xa988ff, 0xf2edff, 0xab9fd2, 0x7c709f, 0x090417, 0x5b1fff42, 0xaa94e81a, 0xaa94e824, 0xa988ff, 0x090417, 0xb89dff, 0x090417]),
    ("Steel Rose", [0x20242b, 0x111418, 0xe8a0b0, 0xf5f2f4, 0xadb1bc, 0x80848e, 0x0f1216, 0x8a6a8642, 0xcaa8b61a, 0xcaa8b624, 0xe8a0b0, 0x0f1216, 0xecb1be, 0x0f1216]),
    ("Toxic", [0x121a10, 0x080c07, 0xb4ff39, 0xf2fde6, 0xa5b898, 0x76856c, 0x070b06, 0x4fae1c42, 0xacdc681a, 0xacdc6824, 0xb4ff39, 0x070b06, 0xc2ff5d, 0x070b06]),
    ("Polar Night", [0x0f1a2b, 0x070c15, 0x7cf0c0, 0xeaf4fb, 0x9db2c8, 0x708196, 0x060b13, 0x5a7dff42, 0x8cd1c41a, 0x8cd1c424, 0x7cf0c0, 0x060b13, 0x94f3cb, 0x060b13]),
    ("Cotton Candy", [0x1f2340, 0x101224, 0x9bd0ff, 0xf4f4ff, 0xb0b4d4, 0x8286a5, 0x0e1020, 0xff9ed842, 0xa6c2ea1a, 0xa6c2ea24, 0x9bd0ff, 0x0e1020, 0xadd8ff, 0x0e1020]),
    ("Burgundy", [0x26101a, 0x12070c, 0xef8aa0, 0xfdeef2, 0xc7a3af, 0x93747f, 0x10060b, 0x8f1f4442, 0xdb96a81a, 0xdb96a824, 0xef8aa0, 0x10060b, 0xf29fb1, 0x10060b]),
    ("Carbon Lime", [0x141614, 0x090a09, 0xd2f34c, 0xf6f8ef, 0xacb2a2, 0x7b8075, 0x080908, 0x6f8f1e42, 0xbfd2771a, 0xbfd27724, 0xd2f34c, 0x080908, 0xdaf56c, 0x080908]),
    ("Old Paper", [0x25211a, 0x13110d, 0xe8d6a8, 0xf8f2e2, 0xbeb39a, 0x8d8471, 0x110f0c, 0xa88b5242, 0xd3c4a11a, 0xd3c4a124, 0xe8d6a8, 0x110f0c, 0xecddb8, 0x110f0c]),
    ("Blue Hour", [0x141d3a, 0x090e1f, 0xffc98a, 0xeef1ff, 0xa7b0d4, 0x7881a3, 0x080d1c, 0x4766d642, 0xd3bcaf1a, 0xd3bcaf24, 0xffc98a, 0x080d1c, 0xffd39f, 0x080d1c]),
    ("Coral Reef", [0x0c2436, 0x06121c, 0xff8f7d, 0xeef8fc, 0x9cb9c9, 0x6e899a, 0x051019, 0x1fb6c942, 0xcea4a31a, 0xcea4a324, 0xff8f7d, 0x051019, 0xffa394, 0x051019]),
    ("Neon Rain", [0x1b1830, 0x0c0b16, 0xff7ab8, 0xf5eefc, 0xb3a8c9, 0x83799b, 0x160f22, 0xff5aa038, 0x7864b438, 0xffffff14, 0xff7ab8, 0x160f22, 0xff7ab8, 0x160f22]),
];
fn layer(v: u32) -> Color32 {
    let [r, g, b, a] = v.to_be_bytes();
    Color32::from_rgba_unmultiplied(r, g, b, a)
}
pub fn tokens(file: Option<&str>) -> Option<&'static [u32; 14]> {
    let key = file?.strip_prefix("Vibefy - ")?.strip_suffix(".json")?;
    COLORS.iter().find(|(name, _)| *name == key).map(|(_, c)| c)
}
fn rgb(value: u32) -> Color32 {
    Color32::from_rgb((value >> 16) as u8, (value >> 8) as u8, value as u8)
}
pub fn palette(c: [u32; 14]) -> Palette {
    let [top, base, accent, text, muted, dim, ink, ..] = c;
    let (top, base, accent, text) = (rgb(top), rgb(base), rgb(accent), rgb(text));
    let lightness = |c: Color32| c.r() as u32 * 299 + c.g() as u32 * 587 + c.b() as u32 * 114;
    let dark = lightness(base) < lightness(text);
    let mut p = if dark {
        Palette::dark()
    } else {
        Palette::light()
    };
    p.window = base;
    p.panel = base.lerp_to_gamma(top, 0.68);
    p.surface = top.blend(layer(c[8]));
    p.overlay = p.surface;
    p.surface_hover = p.surface.lerp_to_gamma(accent, 0.14);
    p.surface_active = rgb(c[10]);
    p.outline = layer(c[9]);
    p.text = text;
    p.secondary = rgb(muted);
    p.dim = rgb(dim);
    p.accent = accent;
    p.accent_hover = accent.lerp_to_gamma(text, 0.14);
    p.on_accent = rgb(ink);
    p.tint = layer(c[7]);
    p
}
pub fn find(filename: &str) -> Option<CustomTheme> {
    let key = filename.strip_prefix("Vibefy - ")?.strip_suffix(".json")?;
    let (_, colors) = COLORS.iter().find(|(name, _)| *name == key)?;
    Some(CustomTheme {
        filename: filename.into(),
        palette: palette(*colors),
    })
}

#[test]
fn studio_palettes_are_distinct_and_resolve() {
    let mut names = std::collections::HashSet::new();
    for &(name, colors) in COLORS {
        assert!(names.insert(name));
        let p = find(&format!("Vibefy - {name}.json")).unwrap().palette;
        assert_eq!(p, palette(colors));
        assert_ne!(p.text, p.window);
        assert_ne!(p.on_accent, p.accent);
    }
    assert!(find("missing.json").is_none());
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Finish {
    #[default]
    #[serde(alias = "Night", alias = "Obsidian", alias = "Flat")]
    Classic,
    Glass,
}

impl Finish {
    pub const OPTIONS: [(Self, &'static str); 2] =
        [(Self::Classic, "Vibefy"), (Self::Glass, "Liquid Glass")];
    pub fn install(self, ctx: &egui::Context) {
        let key = egui::Id::new("studio-finish");
        ctx.data_mut(|d| {
            if d.get_temp::<Self>(key) != Some(self) {
                d.insert_temp(key, self);
            }
        });
    }
    pub fn current(ui: &egui::Ui) -> Self {
        ui.data(|d| d.get_temp::<Self>(egui::Id::new("studio-finish")))
            .unwrap_or_default()
    }
    pub fn radius(self, rect: egui::Rect) -> f32 {
        (rect.height() * 0.5).min(self.layout().button_radius)
    }
    pub fn paint(self, ui: &egui::Ui, rect: egui::Rect, a: Color32, b: Color32) {
        let p = ui.painter();
        match self {
            Self::Classic => super::paint_pill_gradient(p, rect, a, b),
            Self::Glass => lens(ui, rect, self.radius(rect), a, b),
        }
    }
}

pub fn tile(ui: &egui::Ui, rect: egui::Rect, radius: f32, accent: Color32, fill: Color32) {
    if Finish::current(ui) == Finish::Glass {
        let base = ui.visuals().widgets.inactive.bg_fill.to_opaque().blend(fill);
        lens(ui, rect, 16., base, base.lerp_to_gamma(accent, 0.09));
    } else {
        ui.painter().rect_filled(rect, radius, fill);
    }
}

/// Reuse the same optical surface for compact navigation and transport controls.
pub fn disc(ui: &egui::Ui, center: egui::Pos2, radius: f32, fill: Color32) {
    if Finish::current(ui) == Finish::Glass {
        let rect = egui::Rect::from_center_size(center, egui::Vec2::splat(2. * radius));
        let base = ui.visuals().widgets.inactive.bg_fill.to_opaque().blend(fill);
        lens(ui, rect, radius, base, base.lerp_to_gamma(ui.visuals().selection.bg_fill, 0.1));
    } else {
        ui.painter().circle_filled(center, radius, fill);
    }
}

/// A rounded lens with a narrow reflected edge and a broad moving highlight.
/// Geometry is bounded and only regenerated on normal egui repaints.
pub fn lens(ui: &egui::Ui, rect: egui::Rect, radius: f32, a: Color32, b: Color32) {
    if !ui.is_rect_visible(rect) || !rect.is_positive() {
        return;
    }
    let r = radius.min(rect.height() * 0.5).min(rect.width() * 0.5);
    let cursor = ui.ctx().pointer_hover_pos().unwrap_or(rect.left_top());
    let x = ((cursor.x - rect.left()) / rect.width()).clamp(0., 1.);
    let proximity = (1. - rect.distance_to_pos(cursor) / 130.).clamp(0., 1.);
    let light = 0.25 + (x - 0.25) * proximity;
    let bright = (a.r() as u32 * 299 + a.g() as u32 * 587 + a.b() as u32 * 114) > 145000;
    let p = ui.painter();
    p.rect_filled(rect, r, a.gamma_multiply(if bright { 0.72 } else { 0.51 }));
    let mut m = egui::Mesh::default();
    let cols = if rect.width() > 180. { 18 } else if rect.width() <= 44. { 4 } else { 8 };
    for j in 0..=14 {
        let v = (1. - (std::f32::consts::PI * j as f32 / 14.).cos()) * 0.5;
        let y = rect.height() * v;
        let dy = (r - y.min(rect.height() - y)).max(0.);
        let inset = r - (r * r - dy * dy).max(0.).sqrt();
        for i in 0..=cols {
            let u = i as f32 / cols as f32;
            let pos = egui::pos2(
                rect.left() + inset + u * (rect.width() - 2. * inset),
                rect.top() + y,
            );
            let d = (u - light) * 4.;
            let spec = 1. / (1. + d * d);
            let top = (1. - v).powi(5);
            let bottom = v.powi(8);
            let tint = a.lerp_to_gamma(b, u).to_opaque();
            let shine = (0.10 + 0.26 * spec) * top + 0.105 * bottom * (1. - spec);
            let c = tint
                .lerp_to_gamma(Color32::WHITE, shine)
                .lerp_to_gamma(Color32::BLACK, if bright { 0.075 * v } else { 0.04 * v });
            m.colored_vertex(pos, c.gamma_multiply(0.42 + 0.34 * (top + bottom)));
            if i > 0 && j > 0 {
                let k = m.vertices.len() as u32 - 1;
                let stride = cols as u32 + 1;
                m.add_triangle(k - stride - 1, k - stride, k);
                m.add_triangle(k - stride - 1, k, k - 1);
            }
        }
    }
    p.add(m);
    p.rect_stroke(
        rect,
        r,
        egui::Stroke::new(
            1.,
            if bright {
                Color32::from_black_alpha(42)
            } else {
                Color32::from_white_alpha(48)
            },
        ),
        egui::StrokeKind::Inside,
    );
    // A continuous rim avoids the abrupt half-circle seam on small controls.
    p.rect_stroke(
        rect.shrink(0.8),
        (r - 0.8).max(0.),
        egui::Stroke::new(1., Color32::from_white_alpha((16. + proximity * 38.) as u8)),
        egui::StrokeKind::Inside,
    );
}

#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub radius: f32,
    pub button_radius: f32,
    pub cover_radius: f32,
    pub gap: f32,
    pub library_width: f32,
    pub row_height: f32,
    pub cover_size: f32,
    pub cover_space: f32,
    pub blur: f32,
    pub glass_tint: f32,
    pub refraction: f32,
    pub edge_light: f32,
}
impl Finish {
    pub fn layout(self) -> Layout {
        match self {
            Self::Classic => Layout {
                radius: 8.,
                button_radius: 24.,
                cover_radius: 6.,
                gap: 0.,
                library_width: 0.,
                row_height: super::ROW_HEIGHT,
                cover_size: 148.,
                cover_space: 14.,
                blur: 0.,
                glass_tint: 0.,
                refraction: 0.,
                edge_light: 0.,
            },
            Self::Glass => Layout {
                radius: 26f32,
                button_radius: 24f32,
                cover_radius: 12f32,
                gap: 8f32,
                library_width: 304f32,
                row_height: 48f32,
                cover_size: 155f32,
                cover_space: 18f32,
                blur: 28f32,
                glass_tint: 0.22f32,
                refraction: 1f32,
                edge_light: 1f32,
            },
        }
    }
}
pub fn controls(ctx: &egui::Context, colors: Option<&[u32; 14]>) {
    let v = colors.map(|c| [rgb(c[10]), rgb(c[11]), rgb(c[12]), rgb(c[13])]);
    let key = egui::Id::new("studio-controls");
    ctx.data_mut(|d| {
        if d.get_temp::<[Color32; 4]>(key) != v {
            if let Some(colors) = v {
                d.insert_temp(key, colors);
            } else {
                d.remove::<[Color32; 4]>(key);
            }
        }
    });
}
pub fn control_colors(ui: &egui::Ui) -> Option<[Color32; 4]> {
    ui.data(|d| d.get_temp(egui::Id::new("studio-controls")))
}
#[test]
fn studio_dimensions_follow_embedded_definitions() {
    assert_eq!(Finish::Glass.layout().radius, 26.);
    for old in ["Night", "Obsidian", "Flat"] {
        assert_eq!(
            serde_json::from_value::<Finish>(serde_json::json!(old)).unwrap(),
            Finish::Classic
        );
    }
    assert_eq!(COLORS.len(), 53);
    assert_eq!(
        find("Vibefy - True Black.json").unwrap().palette.tint,
        Color32::TRANSPARENT
    );
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Glass {
    pub blur: f32,
    pub tint: f32,
    pub refraction: f32,
    pub light: f32,
}
impl Glass {
    pub fn for_layout(layout: Layout) -> Self {
        Self {
            blur: layout.blur,
            tint: layout.glass_tint,
            refraction: layout.refraction,
            light: layout.edge_light,
        }
    }
}

pub fn edit_colors(ui: &mut egui::Ui, settings: &mut crate::settings::Settings) -> bool {
    let Some(base) = tokens(settings.custom_theme.as_deref()) else {
        return false;
    };
    let mut edited = settings.studio_colors.unwrap_or(*base);
    let mut changed = false;
    ui.collapsing("Customize colors", |ui| {
        for (i, label) in [
            "Background top",
            "Background bottom",
            "Accent",
            "Text",
            "Muted text",
            "Icons",
            "Button text",
            "Glow",
            "Panels and cards",
            "Borders",
            "Active buttons",
            "Active button text",
            "Play button",
            "Play icon",
        ]
        .into_iter()
        .enumerate()
        {
            ui.horizontal(|ui| {
                if (7..=9).contains(&i) {
                    let mut rgba = edited[i].to_be_bytes();
                    if ui.color_edit_button_srgba_unmultiplied(&mut rgba).changed() {
                        edited[i] = u32::from_be_bytes(rgba);
                        changed = true;
                    }
                } else {
                    let [_, r, g, b] = edited[i].to_be_bytes();
                    let mut rgb = [r, g, b];
                    if ui.color_edit_button_srgb(&mut rgb).changed() {
                        edited[i] = u32::from_be_bytes([0, rgb[0], rgb[1], rgb[2]]);
                        changed = true;
                    }
                }
                ui.label(label);
            });
        }
        if ui.button("Reset colors").clicked() {
            edited = *base;
            changed = true;
        }
    });
    if changed {
        settings.studio_colors = (edited != *base).then_some(edited);
    }
    changed
}
