use gpui_kit::component::theme::{Theme, ThemeMode, ThemeToken, oklch};
use gpui_kit::{App, SharedString, px};

/// Font families for the desktop shell and fixed-width production data.
#[derive(Clone)]
pub struct Fonts {
    pub sans: SharedString,
    pub mono: SharedString,
}

impl Fonts {
    /// Use the bundled Geist UI face and the Windows monospace stack.
    pub fn pick(cx: &App) -> Self {
        let names = cx.text_system().all_font_names();
        let find = |pred: &dyn Fn(&str) -> bool| {
            names
                .iter()
                .find(|name| pred(&name.to_lowercase()))
                .cloned()
        };
        let mono = find(&|name| name == "consolas").unwrap_or_else(|| "Courier New".into());
        let sans = find(&|l| l.contains("geist") && !l.contains("mono"))
            .unwrap_or_else(|| ".SystemUIFont".into());
        Self {
            sans: sans.into(),
            mono: mono.into(),
        }
    }
}

/// shadcn/ui Nova bcivVNCa. Change mode before editing its resolved colors.
pub fn apply(cx: &mut App, fonts: &Fonts, dark: bool) {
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
        t.font_family = fonts.sans.clone();
        t.mono_font_family = fonts.mono.clone();
        t.font_size = px(16.);
        t.mono_font_size = px(14.);
        t.radius = px(8.);
        t.radius_lg = px(10.);

        let white = oklch(1., 0., 0.);
        let z50 = oklch(0.985, 0., 0.);
        let z100 = oklch(0.967, 0.001, 286.375);
        let z200 = oklch(0.92, 0.004, 286.32);
        let z300 = oklch(0.871, 0.006, 286.286);
        let z400 = oklch(0.705, 0.015, 286.067);
        let z500 = oklch(0.552, 0.016, 285.938);
        let z600 = oklch(0.442, 0.017, 285.786);
        let z700 = oklch(0.37, 0.013, 285.805);
        let z800 = oklch(0.274, 0.006, 286.033);
        let z900 = oklch(0.21, 0.006, 285.885);
        let z950 = oklch(0.141, 0.005, 285.823);

        t.background = if dark { z950 } else { white };
        t.foreground = if dark { z50 } else { z950 };
        t.group_box = if dark { z900 } else { white };
        t.group_box_foreground = t.foreground;
        t.popover = t.group_box;
        t.popover_foreground = t.foreground;
        t.primary = if dark { z200 } else { z900 };
        t.primary_foreground = if dark { z900 } else { z50 };
        t.secondary = if dark { z800 } else { z100 };
        t.secondary_foreground = if dark { z50 } else { z900 };
        t.muted = t.secondary;
        t.muted_foreground = if dark { z400 } else { z500 };
        t.accent = t.secondary;
        t.accent_foreground = t.secondary_foreground;
        t.danger = if dark {
            oklch(0.704, 0.191, 22.216)
        } else {
            oklch(0.577, 0.245, 27.325)
        };
        t.border = if dark { white.opacity(0.10) } else { z200 };
        t.input = if dark { white.opacity(0.15) } else { z200 };
        t.ring = if dark { z500 } else { z400 };
        t.sidebar = t.background;
        t.sidebar_foreground = t.foreground;
        t.sidebar_primary = if dark {
            oklch(0.488, 0.243, 264.376)
        } else {
            z900
        };
        t.sidebar_primary_foreground = z50;
        t.sidebar_accent = t.accent;
        // Kit uses the solid color for sidebar row hover and the background for selection.
        t.tokens.sidebar_accent =
            ThemeToken::new(t.sidebar_accent, gpui_kit::transparent_black().into());
        t.sidebar_accent_foreground = t.accent_foreground;
        t.sidebar_border = t.border;
        [t.chart_1, t.chart_2, t.chart_3, t.chart_4, t.chart_5] = [z300, z500, z600, z700, z800];

        t.primary_hover = t.primary.opacity(0.9);
        t.primary_active = t.primary.opacity(0.8);
        t.secondary_hover = if dark { z700 } else { z200 };
        t.secondary_active = t.secondary_hover;
        t.danger_foreground = if dark { z950 } else { white };
        t.danger_hover = t.danger.opacity(0.9);
        t.danger_active = t.danger.opacity(0.8);
        t.caret = t.foreground;
        t.link = t.primary;
        t.selection = if dark { z700 } else { z300 };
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

pub fn set_dark(cx: &mut App, dark: bool) {
    let theme = Theme::global(cx);
    let fonts = Fonts {
        sans: theme.font_family.clone(),
        mono: theme.mono_font_family.clone(),
    };
    apply(cx, &fonts, dark);
}
