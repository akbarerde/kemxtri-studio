use gpui_kit::component::theme::{Theme, ThemeMode};
use gpui_kit::{App, Hsla, SharedString, px, rgba};

/// Font families resolved from the registered bundled faces.
#[derive(Clone)]
pub struct Fonts {
    pub sans: SharedString,
    pub mono: SharedString,
    pub heading: SharedString,
}

impl Fonts {
    /// Picks the bundled Geist / Geist Mono / Bricolage faces by family name.
    pub fn pick(cx: &App) -> Self {
        let names = cx.text_system().all_font_names();
        let find = |pred: &dyn Fn(&str) -> bool| {
            names
                .iter()
                .find(|name| pred(&name.to_lowercase()))
                .cloned()
        };
        let mono = find(&|l| l.contains("geist") && l.contains("mono"))
            .unwrap_or_else(|| "Consolas".into());
        let sans = find(&|l| l.contains("geist") && !l.contains("mono"))
            .unwrap_or_else(|| ".SystemUIFont".into());
        let heading = find(&|l| l.contains("bricolage")).unwrap_or_else(|| sans.clone());
        Self {
            sans: sans.into(),
            mono: mono.into(),
            heading: heading.into(),
        }
    }
}

/// Applies the KEMXTRI zinc design tokens (docs/DESIGN.md) to the global theme.
pub fn apply(cx: &mut App, fonts: &Fonts, dark: bool) {
    fn c(hex: u32) -> Hsla {
        rgba(hex).into()
    }
    Theme::update(cx, |theme| {
        theme.font_family = fonts.sans.clone();
        theme.mono_font_family = fonts.mono.clone();
        theme.mono_font_size = px(14.);
        theme.radius = px(10.);
        theme.radius_lg = px(16.);
        theme.mode = if dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        };

        if dark {
            theme.background = c(0x18181b);
            theme.foreground = c(0xfafafa);
            theme.primary = c(0xe4e4e7);
            theme.primary_foreground = c(0x27272a);
            theme.primary_hover = c(0xd4d4d8);
            theme.primary_active = c(0xd4d4d8);
            theme.secondary = c(0x27272a);
            theme.secondary_foreground = c(0xfafafa);
            theme.secondary_hover = c(0x3f3f46);
            theme.muted = c(0x27272a);
            theme.muted_foreground = c(0xa1a1aa);
            theme.accent = c(0x27272a);
            theme.accent_foreground = c(0xfafafa);
            theme.border = Hsla {
                h: 0.,
                s: 0.,
                l: 1.,
                a: 0.1,
            };
            theme.input = Hsla {
                h: 0.,
                s: 0.,
                l: 1.,
                a: 0.15,
            };
            theme.ring = c(0x71717a);
            theme.caret = c(0xfafafa);
            theme.popover = c(0x27272a);
            theme.popover_foreground = c(0xfafafa);
            theme.danger = c(0xf87171);
            theme.danger_foreground = c(0xf87171);
            theme.danger_hover = c(0xfca5a5);
            theme.danger_active = c(0xf87171);
            theme.link = c(0xe4e4e7);
            theme.selection = c(0x3f3f46);
            theme.skeleton = c(0x27272a);
            theme.sidebar = c(0x27272a);
            theme.sidebar_foreground = c(0xfafafa);
            theme.sidebar_accent = c(0x27272a);
            theme.sidebar_accent_foreground = c(0xfafafa);
            theme.sidebar_border = Hsla {
                h: 0.,
                s: 0.,
                l: 1.,
                a: 0.1,
            };
            // Preset quirk kept faithful: blue sidebar primary in dark (DESIGN.md Known Gaps).
            theme.sidebar_primary = c(0x4f46e5);
            theme.sidebar_primary_foreground = c(0xfafafa);
            theme.colors.list = c(0x18181b);
            theme.colors.list_active = c(0x27272a);
            theme.table = c(0x18181b);
            theme.table_head = c(0x27272a);
            theme.table_head_foreground = c(0xfafafa);
            theme.title_bar = c(0x18181b);
            theme.title_bar_border = Hsla {
                h: 0.,
                s: 0.,
                l: 1.,
                a: 0.1,
            };
            theme.scrollbar_thumb = c(0x52525b);
        } else {
            theme.background = c(0xffffff);
            theme.foreground = c(0x18181b);
            theme.primary = c(0x27272a);
            theme.primary_foreground = c(0xfafafa);
            theme.primary_hover = c(0x3f3f46);
            theme.primary_active = c(0x3f3f46);
            theme.secondary = c(0xf4f4f5);
            theme.secondary_foreground = c(0x18181b);
            theme.secondary_hover = c(0xe4e4e7);
            theme.muted = c(0xf4f4f5);
            theme.muted_foreground = c(0x71717a);
            theme.accent = c(0xf4f4f5);
            theme.accent_foreground = c(0x18181b);
            theme.border = c(0xe4e4e7);
            theme.input = c(0xe4e4e7);
            theme.ring = c(0xa1a1aa);
            theme.caret = c(0x18181b);
            theme.popover = c(0xffffff);
            theme.popover_foreground = c(0x18181b);
            theme.danger = c(0xdc2626);
            theme.danger_foreground = c(0xdc2626);
            theme.danger_hover = c(0xb91c1c);
            theme.danger_active = c(0x991b1b);
            theme.link = c(0x27272a);
            theme.selection = c(0xd4d4d8);
            theme.skeleton = c(0xf4f4f5);
            theme.sidebar = c(0xfafafa);
            theme.sidebar_foreground = c(0x18181b);
            theme.sidebar_accent = c(0xf4f4f5);
            theme.sidebar_accent_foreground = c(0x18181b);
            theme.sidebar_border = c(0xe4e4e7);
            theme.sidebar_primary = c(0x27272a);
            theme.sidebar_primary_foreground = c(0xfafafa);
            theme.colors.list = c(0xffffff);
            theme.colors.list_active = c(0xf4f4f5);
            theme.table = c(0xffffff);
            theme.table_head = c(0xf4f4f5);
            theme.table_head_foreground = c(0x18181b);
            theme.title_bar = c(0xffffff);
            theme.title_bar_border = c(0xe4e4e7);
            theme.scrollbar_thumb = c(0xa1a1aa);
        }

        theme.chart_1 = c(0xd4d4d8);
        theme.chart_2 = c(0x71717a);
        theme.chart_3 = c(0x52525b);
        theme.chart_4 = c(0x3f3f46);
        theme.chart_5 = c(0x27272a);
    });
}
