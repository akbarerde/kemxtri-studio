use gpui_kit::component::theme::{Theme, ThemeMode};
use gpui_kit::{App, Hsla, SharedString, px, rgb};

pub(crate) fn tabular_numbers() -> gpui_kit::FontFeatures {
    static FEATURES: std::sync::LazyLock<gpui_kit::FontFeatures> = std::sync::LazyLock::new(|| {
        gpui_kit::FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]))
    });
    FEATURES.clone()
}

pub(crate) const RADIUS: gpui_kit::Pixels = px(8.);

pub const BODY: &str = "Geist";
pub const MONO: &str = "Geist Mono";
const DISPLAY: &str = "Bricolage Grotesque";
static DISPLAY_FACE: std::sync::OnceLock<SharedString> = std::sync::OnceLock::new();

pub fn init_fonts(cx: &App) {
    // DirectWrite may expose the optical size and weight in the family name.
    let names = cx.text_system().all_font_names();
    let face = names
        .iter()
        .filter(|n| n.starts_with(DISPLAY))
        .min_by_key(|n| n.len());
    let display =
        DISPLAY_FACE.get_or_init(|| face.cloned().unwrap_or_else(|| DISPLAY.into()).into());
    eprintln!("FONTS display={display} sans={BODY} mono={MONO}");
}

pub fn display_font() -> SharedString {
    DISPLAY_FACE
        .get()
        .cloned()
        .unwrap_or_else(|| DISPLAY.into())
}

// KEMXTRI brand swatches and the Carbon scale, from 50 to 900.
pub(crate) const MOONLIT_POOL: u32 = 0x205a61;
pub(crate) const BERRY_FRAPPE: u32 = 0xb3a1c6;
pub(crate) const LIGHT_YOUTH: u32 = 0xead7d5;
pub(crate) const CARBON: [u32; 10] = [
    0xf8f7f4, 0xf2f0eb, 0xd3d0c9, 0xb4b0a7, 0x9a958a, 0x7b7870, 0x5c5b56, 0x3d3d3c, 0x1e2022,
    0x121314,
];

#[derive(Clone, Copy)]
pub(crate) struct Palette {
    pub bg: Hsla,
    pub fg: Hsla,
    pub muted: Hsla,
    pub soft: Hsla,
    pub card: Hsla,
    pub line: Hsla,
    pub side: Hsla,
    pub primary: Hsla,
    pub on_primary: Hsla,
    pub accent: Hsla,
    pub comparison: Hsla,
    pub highlight: Hsla,
    pub green: Hsla,
    pub red: Hsla,
    pub orange: Hsla,
}
impl Palette {
    pub fn new(dark: bool) -> Self {
        let pair = |d, l| Hsla::from(rgb(if dark { d } else { l }));
        let c = CARBON;
        Self {
            bg: pair(c[9], c[0]),
            fg: pair(c[0], c[9]),
            muted: pair(c[3], c[6]),
            soft: pair(c[7], c[1]),
            card: pair(c[8], c[0]),
            line: pair(c[7], c[2]),
            side: pair(c[9], c[1]),
            primary: pair(BERRY_FRAPPE, MOONLIT_POOL),
            on_primary: pair(c[9], LIGHT_YOUTH),
            accent: pair(BERRY_FRAPPE, MOONLIT_POOL),
            comparison: pair(LIGHT_YOUTH, BERRY_FRAPPE),
            highlight: pair(MOONLIT_POOL, LIGHT_YOUTH),
            green: pair(0x55ce8b, 0x106539),
            red: pair(0xff8585, 0xac2525),
            orange: pair(0xfbb650, 0x92400e),
        }
    }
}

/// Change GPUI's mode before applying the KEMXTRI semantic colors.
pub fn set_dark(cx: &mut App, dark: bool) {
    Theme::change(
        if dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        },
        None,
        cx,
    );
    Theme::update(cx, |t| {
        t.font_family = BODY.into();
        t.mono_font_family = MONO.into();
        t.font_size = px(16.);
        t.mono_font_size = px(14.);
        t.radius = RADIUS;
        t.radius_lg = RADIUS;

        let p = Palette::new(dark);
        let c = CARBON.map(|v| Hsla::from(rgb(v)));
        t.background = p.bg;
        t.foreground = p.fg;
        t.group_box = p.card;
        t.group_box_foreground = p.fg;
        t.popover = p.card;
        t.popover_foreground = p.fg;
        t.primary = p.primary;
        t.primary_foreground = p.on_primary;
        t.secondary = p.soft;
        t.secondary_foreground = p.fg;
        t.muted = t.secondary;
        t.muted_foreground = p.muted;
        t.accent = p.highlight;
        t.accent_foreground = p.fg;
        t.danger = p.red;
        t.border = p.line;
        t.input = if dark { c[6] } else { c[3] };
        t.ring = p.accent;
        t.sidebar = p.side;
        t.sidebar_foreground = p.fg;
        t.sidebar_primary = t.primary;
        t.sidebar_primary_foreground = t.primary_foreground;
        t.sidebar_accent = t.accent;
        t.sidebar_accent_foreground = t.accent_foreground;
        t.sidebar_border = t.border;
        [t.chart_1, t.chart_2, t.chart_3, t.chart_4, t.chart_5] =
            [p.accent, p.comparison, p.green, p.orange, p.muted];
        t.info = p.accent;
        t.success = p.green;
        t.warning = p.orange;
        t.success_foreground = p.bg;
        t.warning_foreground = p.bg;
        t.primary_hover = t.primary.opacity(0.94);
        t.primary_active = t.primary.opacity(0.90);
        t.secondary_hover = if dark { c[6] } else { c[2] };
        t.secondary_active = t.secondary_hover;
        t.danger_foreground = p.bg;
        t.danger_hover = t.danger.opacity(0.9);
        t.danger_active = t.danger.opacity(0.8);
        // GPUI Kit buttons read their own tokens, independent of primary and secondary.
        t.button = p.card;
        t.button_foreground = p.fg;
        t.button_hover = p.soft;
        t.button_active = p.highlight;
        t.button_primary = t.primary;
        t.button_primary_foreground = t.primary_foreground;
        t.button_primary_hover = t.primary_hover;
        t.button_primary_active = t.primary_active;
        t.button_secondary = t.secondary;
        t.button_secondary_foreground = t.secondary_foreground;
        t.button_secondary_hover = t.secondary_hover;
        t.button_secondary_active = t.secondary_active;
        t.button_danger = t.danger;
        t.button_danger_foreground = t.danger_foreground;
        t.button_danger_hover = t.danger_hover;
        t.button_danger_active = t.danger_active;
        t.tab_bar = p.bg;
        t.tab_bar_segmented = p.soft;
        t.tab_foreground = p.muted;
        t.tab_active = p.highlight;
        t.tab_active_foreground = p.fg;
        t.table_row_border = p.line;
        t.table_hover = p.soft;
        t.table_active = p.highlight;
        t.caret = p.accent;
        t.link = p.accent;
        t.selection = p.highlight;
        t.skeleton = t.muted;
        t.colors.list = t.background;
        t.list_hover = t.accent;
        t.list_active = t.accent;
        t.table = t.background;
        t.table_head = t.muted;
        t.table_head_foreground = t.foreground;
        t.title_bar = t.background;
        t.title_bar_border = t.border;
        t.scrollbar_thumb = t.ring;
    });
}
