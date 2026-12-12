//! Native storefront console. The fixture and review state never touch Studio projects.
use super::*;
use gpui_kit::{
    AnyElement, ClickEvent, Div, PathBuilder, Stateful, WeakEntity, canvas, point, rgb,
};
mod actions;
mod board;
mod collections;
mod dialogs;
mod fulfilment;
mod lanyard;
mod overview;
mod pages;
mod panels;
mod photos;
mod profile;
mod receipt;
mod tables;

type Rows = HashMap<String, Vec<Vec<String>>>;
type Hit = gpui_kit::base::ObservedElement<Stateful<Div>>;
type Handler = dyn Fn(&mut Console, &mut Window, &mut Context<Console>);

pub(super) const STATUS_HEIGHT: Pixels = px(32.);
const NAV_HEIGHT: Pixels = px(48.);
const ASSISTANT_WIDTH: f32 = 360.;
const NAV: &[(&str, &str, &str)] = &[
    ("overview", "Overview", "house"),
    ("orders", "Orders", "clipboard-list"),
    ("orders/drafts", "Draft orders", "file-pen-line"),
    ("orders/abandoned", "Abandoned checkouts", "shopping-cart"),
    ("fulfilment", "Fulfilment", "square-kanban"),
    ("returns", "Returns", "rotate-ccw"),
    ("products", "Products", "shirt"),
    ("collections", "Collections", "layers"),
    ("inventory", "Inventory", "boxes"),
    ("customers", "Customers", "users"),
    ("reviews", "Reviews", "star"),
    ("discounts", "Discounts", "percent"),
    ("analytics", "Analytics", "chart-column"),
    ("payments", "Payments", "wallet"),
    ("channels", "Sales channels", "link-2"),
    ("team", "Team", "users"),
    ("settings", "Settings", "settings"),
    ("help", "Help", "circle-question-mark"),
    ("products/new", "New product", "shirt"),
];
const CHANNELS: [&str; 5] = [
    "Online store",
    "Instagram",
    "Facebook",
    "Point of sale",
    "Wholesale",
];
fn row() -> Div {
    div().flex().items_center()
}
fn col() -> Div {
    div().flex().flex_col().min_w_0()
}
fn space() -> Div {
    div().flex_1().min_w_0()
}
fn label(value: impl Into<SharedString>) -> Div {
    div().min_w_0().truncate().child(value.into())
}
fn strong(value: impl Into<SharedString>) -> Div {
    label(value).font_weight(FontWeight::SEMIBOLD)
}
#[derive(IntoElement)]
struct Glyph(SharedString, Pixels);
impl gpui_kit::RenderOnce for Glyph {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        svg()
            .path(self.0)
            .size(self.1)
            .flex_shrink_0()
            .text_color(window.text_style().color)
    }
}
fn display(value: impl Into<SharedString>) -> Div {
    strong(value).font_family(crate::theme::display_font())
}
fn icon(name: &str, size: f32) -> Glyph {
    Glyph(format!("icons/{name}.svg").into(), px(size))
}
fn id(s: impl Into<String>) -> SharedString {
    SharedString::from(s.into())
}
fn color(value: u32) -> Hsla {
    rgb(value).into()
}
fn num(value: &str) -> f64 {
    value
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.')
        .collect::<String>()
        .parse()
        .unwrap_or(0.)
}
fn name(s: &str) -> &str {
    s.lines().next().unwrap_or_default()
}
fn text(s: &str) -> SharedString {
    s.to_owned().into()
}
fn link(title: &str) -> (&'static str, &'static str, &'static str) {
    NAV.iter().copied().find(|r| r.0 == title).unwrap_or(NAV[0])
}

use crate::theme::{BERRY_FRAPPE, CARBON, LIGHT_YOUTH, MOONLIT_POOL, Palette};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Location {
    page: &'static str,
    detail: Option<usize>,
    channel: Option<&'static str>,
}

pub(super) struct Console {
    file: PathBuf,
    parent: WeakEntity<Shell>,
    this: WeakEntity<Self>,
    p: Palette,
    dark: bool,
    width: f32,
    reset_inputs: bool,
    cover: Option<Arc<Image>>,
    photos: HashMap<&'static str, Arc<Image>>,
    rows: Rows,
    details: HashMap<String, (String, Vec<String>)>,
    location: Location,
    history: Vec<Location>,
    forward: Vec<Location>,
    days: usize,
    filter: usize,
    page_no: usize,
    sort: Option<(usize, bool)>,
    selected: HashSet<usize>,
    hidden: HashSet<usize>,
    overlay: Option<String>,
    search: Entity<InputState>,
    query: Entity<InputState>,
    fields: Vec<Entity<InputState>>,
    _subs: Vec<Subscription>,
    toast: Option<String>,
    toggles: HashSet<String>,
    active: usize,
    store_name: String,
    root_focus: gpui_kit::FocusHandle,
    sidebar_open: bool,
    signed_out: bool,
    assistant: bool,
    question: Entity<InputState>,
    conversation: Vec<(String, String)>,
    last_search: String,
    highlight: usize,
    search_scope: usize,
    settings_scroll: gpui_kit::ScrollHandle,
    return_scroll: gpui_kit::ScrollHandle,
    chosen: HashSet<usize>,
    badge: Option<Entity<lanyard::Lanyard>>,
    board_state: board::BoardState,
    hovered: Option<ElementId>,
    activity_filter: usize,
    store_theme: ThemeChoice,
}
impl Console {
    pub(super) fn new(
        parent: WeakEntity<Shell>,
        file: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search =
            cx.new(|cx| InputState::new(window, cx).placeholder(Self::search_title("overview")));
        let question = cx
            .new(|cx| InputState::new(window, cx).placeholder("Ask about sales, stock, an order…"));
        let query = cx.new(|cx| InputState::new(window, cx));
        let fields: Vec<_> = (0..17)
            .map(|_| cx.new(|cx| InputState::new(window, cx)))
            .collect();
        let mut subs = vec![
            cx.subscribe_in(&question, window, |s, _, e: &InputEvent, w, cx| {
                if matches!(e, InputEvent::PressEnter { .. }) {
                    s.ask(None, w, cx);
                }
            }),
            cx.observe(&query, |s, _, cx| {
                s.page_no = 0;
                cx.notify()
            }),
            cx.subscribe(&search, |s, _, _: &InputEvent, cx| {
                let q = s.search.read(cx).value().to_string();
                if s.last_search == q {
                    return;
                }
                s.last_search = q;
                s.highlight = 0;
                if !s.last_search.is_empty() && s.overlay.is_none() {
                    s.overlay = Some("Search".into());
                }
                cx.notify()
            }),
        ];
        for field in &fields {
            subs.push(cx.subscribe(field, |_, _, _: &InputEvent, cx| cx.notify()));
        }
        let (rows, store_name, toggles) = Self::read_store(&file).unwrap_or_else(|_| {
            let mut rows = Self::seed();
            rows.insert("cards".into(), Self::sample_cards());
            (rows, "KEMXTRI".into(), HashSet::new())
        });
        Self {
            file,
            parent,
            this: cx.entity().downgrade(),
            p: Palette::new(true),
            dark: true,
            width: 1440.,
            reset_inputs: false,
            cover: None,
            photos: photos::load(),
            rows,
            details: serde_json::from_str(include_str!("../../assets/marlow/details.json"))
                .expect("order detail fixture"),
            location: Location {
                page: "overview",
                ..Default::default()
            },
            history: vec![],
            forward: vec![],
            days: 30,
            filter: 0,
            page_no: 0,
            sort: None,
            selected: HashSet::new(),
            hidden: HashSet::new(),
            overlay: None,
            search,
            query,
            fields,
            _subs: subs,
            toast: None,
            toggles,
            active: 0,
            store_name,
            root_focus: cx.focus_handle(),
            sidebar_open: true,
            signed_out: false,
            assistant: false,
            question,
            conversation: Vec::new(),
            last_search: String::new(),
            highlight: 0,
            search_scope: 0,
            settings_scroll: gpui_kit::ScrollHandle::new(),
            return_scroll: Default::default(),
            chosen: HashSet::new(),
            badge: None,
            board_state: Default::default(),
            hovered: None,
            activity_filter: 0,
            store_theme: ThemeChoice::System,
        }
    }
    fn sample_cards() -> Vec<Vec<String>> {
        vec![
            vec!["Visa".into(), "4242".into(), "08/28".into()],
            vec!["Mastercard".into(), "5100".into(), "12/26".into()],
        ]
    }
    fn seed() -> Rows {
        serde_json::from_str(include_str!("../../assets/marlow/store.json"))
            .expect("Marlow store fixture")
    }
    fn read_store(file: &Path) -> std::io::Result<(Rows, String, HashSet<String>)> {
        let (mut rows, mut store_name, toggles) =
            serde_json::from_slice::<(Rows, String, HashSet<String>)>(&std::fs::read(file)?)?;
        if !Self::valid(&rows) {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        if store_name == "Marlow Studio" || store_name == "Marlow" {
            store_name = "KEMXTRI".into();
        }
        for person in rows.get_mut("team").unwrap() {
            person[0] = person[0].replace("@marlowstudio.shop", "@kemxtri.com");
        }
        let owner = &mut rows.get_mut("team").unwrap()[0];
        if owner[0] == "Amara Okafor\namara@kemxtri.com" && owner[1] == "Owner" {
            owner[..2].clone_from_slice(&Self::seed()["team"][0][..2]);
        }
        rows.entry("cards".into())
            .or_insert_with(Self::sample_cards);
        Ok((rows, store_name, toggles))
    }

    fn refresh(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        w.focus(&self.root_focus, cx);
        match Self::read_store(&self.file) {
            Ok((rows, store_name, toggles)) => {
                // Preserve the current item and history when a table changes order.
                for loc in self
                    .history
                    .iter_mut()
                    .chain(&mut self.forward)
                    .chain(std::iter::once(&mut self.location))
                {
                    if let Some(ix) = loc.detail {
                        let key = usize::from(loc.page == "orders");
                        let id = &self.rows[loc.page][ix][key];
                        loc.detail = rows[loc.page].iter().position(|row| &row[key] == id);
                    }
                }
                self.rows = rows;
                self.store_name = store_name;
                self.toggles = toggles;
                self.selected.clear();
                if self.location.page == "returns" {
                    self.active = self.active.min(self.rows["returns"].len() - 1);
                }
            }
            // Before the first edit the demo exists only in memory.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => {
                self.announce(control_label("console.nav.refreshError").to_string(), cx);
                return;
            }
        }
        self.refresh_collections();
        self.announce(control_label("console.nav.refreshed").to_string(), cx);
    }

    fn pending_navigation(&mut self, loc: Location, cx: &mut Context<Self>) {
        cx.spawn(async move |s, cx| {
            let _ = s.update(cx, |s, cx| {
                s.visit(loc, cx);
            });
        })
        .detach()
    }
    fn navigate_history(&mut self, forward: bool, w: &mut Window, cx: &mut Context<Self>) {
        let (from, to) = if forward {
            (&mut self.forward, &mut self.history)
        } else {
            (&mut self.history, &mut self.forward)
        };
        if let Some(loc) = from.pop() {
            to.push(self.location);
            w.focus(&self.root_focus, cx);
            self.show(loc, cx);
        }
    }
    fn visit(&mut self, loc: Location, cx: &mut Context<Self>) {
        if self.location != loc {
            self.history.push(self.location);
            self.forward.clear();
        }
        self.show(loc, cx);
    }
    fn show(&mut self, loc: Location, cx: &mut Context<Self>) {
        self.location = loc;
        if loc.page == "returns" {
            self.return_scroll.scroll_to_top_of_item(0);
        }
        if loc.page == "settings" {
            self.settings_scroll.scroll_to_top_of_item(0);
        }
        self.cover = None;
        self.overlay = None;
        self.highlight = 0;
        self.search_scope = 0;
        self.sort = None;
        self.selected.clear();
        self.hidden.clear();
        self.page_no = 0;
        self.filter = 0;
        self.active = 0;
        self.toast = None;
        self.reset_inputs = true;
        cx.notify();
    }
    fn go(&mut self, page: &'static str, cx: &mut Context<Self>) {
        self.visit(
            Location {
                page,
                ..Default::default()
            },
            cx,
        )
    }
    fn open(&mut self, key: &'static str, ix: usize, cx: &mut Context<Self>) {
        self.visit(
            Location {
                page: key,
                detail: Some(ix),
                channel: None,
            },
            cx,
        )
    }
    fn announce(&mut self, message: impl Into<String>, cx: &mut Context<Self>) {
        self.overlay = None;
        let message = message.into();
        self.toast = Some(message.clone());
        cx.notify();
        cx.spawn(async move |weak, cx| {
            cx.background_executor().timer(Duration::from_secs(3)).await;
            let _ = weak.update(cx, |s, cx| {
                if s.toast.as_ref() == Some(&message) {
                    s.toast = None;
                    cx.notify()
                }
            });
        })
        .detach()
    }
    fn photo(&self, key: &str, w: f32, h: f32) -> AnyElement {
        if let Some(id) = key
            .strip_prefix("cover-")
            .and_then(|s| s.parse::<u64>().ok())
        {
            return img(self
                .file
                .with_file_name("marlow-covers")
                .join(id.to_string()))
            .object_fit(ObjectFit::Cover)
            .w(px(w))
            .h(px(h))
            .rounded(crate::theme::RADIUS)
            .flex_shrink_0()
            .into_any_element();
        }
        let key = key.trim_end_matches(".jpg");
        if let Some(im) = self.photos.get(key) {
            img(ImageSource::Image(im.clone()))
                .object_fit(ObjectFit::Cover)
                .rounded(
                    if key.starts_with("team-") || key.starts_with("customer-") {
                        px(w / 2.)
                    } else {
                        crate::theme::RADIUS
                    },
                )
                .w(px(w))
                .h(px(h))
                .flex_shrink_0()
                .into_any_element()
        } else {
            div().w(px(w)).h(px(h)).bg(self.p.soft).into_any_element()
        }
    }
    fn avatar(&self, key: &str, size: f32) -> Div {
        div()
            .size(px(size))
            .flex_shrink_0()
            .rounded_full()
            .overflow_hidden()
            .child(self.photo(key, size, size))
    }
    fn card(&self) -> Div {
        col()
            .bg(self.p.card)
            .rounded(crate::theme::RADIUS)
            .border_1()
            .border_color(self.p.line)
            .flex_shrink_0()
    }
    fn note(&self, s: impl Into<SharedString>) -> Div {
        label(s).text_size(px(12.)).text_color(self.p.muted)
    }
    fn line(&self) -> Div {
        div().h(px(1.)).w_full().bg(self.p.line).flex_shrink_0()
    }
    fn hit(
        &self,
        key: impl Into<ElementId>,
        title: impl Into<SharedString>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Hit {
        self.action_target(self.hover_row(key), title, action)
    }

    fn hover_row(&self, key: impl Into<ElementId>) -> Hit {
        let key = key.into();
        let hover_key = key.clone();
        let hover_weak = self.this.clone();
        let hovered = self.hovered.as_ref() == Some(&key);
        let hover = self.p.fg;
        row()
            .id(key)
            .test_support()
            .on_hover(move |over, _, cx| {
                let _ = hover_weak.update(cx, |s, cx| {
                    if *over {
                        s.hovered = Some(hover_key.clone())
                    } else if s.hovered.as_ref() == Some(&hover_key) {
                        s.hovered = None
                    } else {
                        return;
                    }
                    cx.notify();
                });
            })
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(crate::theme::RADIUS)
                    .with_spring(
                        "hover-ink",
                        motion::spring(if hovered { 1. } else { 0. }),
                        move |d, t| d.bg(hover.opacity((0.085 * t).clamp(0., 0.1))),
                    ),
            )
    }

    fn action_target(
        &self,
        target: Hit,
        title: impl Into<SharedString>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Hit {
        let ring = self.p.accent;
        let weak = self.this.clone();
        let keyweak = weak.clone();
        let action: Rc<Handler> = Rc::new(action);
        let activate = action.clone();
        target
            .role(gpui_kit::Role::Button)
            .aria_label(title.into())
            .cursor_pointer()
            .tab_stop(true)
            .active(|b| b.opacity(0.78))
            .focus_visible(move |d| d.border_1().border_color(ring))
            .on_key_down(move |ev, w, cx| {
                if matches!(ev.keystroke.key.as_str(), "enter" | "space") {
                    cx.stop_propagation();
                    let _ = keyweak.update(cx, |s, cx| {
                        activate(s, w, cx);
                        cx.notify()
                    });
                }
            })
            .on_click(move |_: &ClickEvent, w, cx| {
                cx.stop_propagation();
                let _ = weak.update(cx, |s, cx| {
                    action(s, w, cx);
                    cx.notify()
                });
            })
    }
    fn btn(
        &self,
        key: impl Into<ElementId>,
        title: impl Into<SharedString>,
        glyph: &str,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Hit {
        let title = title.into();
        self.hit(key, title.clone(), action)
            .justify_center()
            .gap(px(6.))
            .px(px(10.))
            .h(px(32.))
            .rounded(crate::theme::RADIUS)
            .border_1()
            .border_color(self.p.line)
            .bg(self.p.card)
            .font_weight(FontWeight::MEDIUM)
            .flex_shrink_0()
            .when(!glyph.is_empty(), |d| d.child(icon(glyph, 16.)))
            .child(label(title))
    }
    fn primary(&self, button: Hit) -> Hit {
        let bg = self.p.primary;
        button.bg(bg).border_color(bg).text_color(self.p.on_primary)
    }
    fn pill(&self, s: &str) -> Div {
        let c = match s {
            "Active" | "Success" | "Succeeded" | "Open" | "Connected" | "In stock"
            | "Recovered" | "Sent" | "Paid" => self.p.green,
            "Unfulfilled" | "Low stock" | "Draft" | "Needs reply" | "At risk"
            | "Needs a decision" | "Needs attention" | "Not sent" | "Processing"
            | "Part refunded" | "Partially refunded" => self.p.orange,
            "Out of stock" | "Failed" | "Refunded" | "Returned" | "Off" => self.p.red,
            "Ready to ship" | "Packing" | "VIP" | "New" | "Invoice sent" => self.p.accent,
            _ => self.p.muted,
        };
        row()
            .flex_shrink_0()
            .rounded(crate::theme::RADIUS)
            .gap(px(5.))
            .px(px(6.))
            .h(px(19.))
            .text_size(px(11.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(c)
            .bg(c.opacity(0.13))
            .child(div().size(px(6.)).rounded_full().bg(c))
            .child(text(s))
    }
    fn heading(&self, title: impl Into<SharedString>, desc: impl Into<SharedString>) -> Div {
        self.heading_row(display(title).text_size(px(18.)).line_height(px(24.)), desc)
    }
    fn heading_row(&self, title: Div, desc: impl Into<SharedString>) -> Div {
        row()
            .w_full()
            .min_w_0()
            .min_h(px(44.))
            .flex_shrink_0()
            .gap_3()
            .child(
                col()
                    .flex_1()
                    .child(title.id("console-title").test_support())
                    .child(
                        self.note(desc)
                            .line_height(px(20.))
                            .id("console-subtitle")
                            .test_support(),
                    ),
            )
    }
    fn tabs(&self, items: Vec<(String, Option<usize>)>) -> Div {
        row()
            .border_b_1()
            .border_color(self.p.line)
            .gap(px(4.))
            .flex_shrink_0()
            .children(items.into_iter().enumerate().map(|(i, (title, count))| {
                let active = i == self.filter;
                self.hit(("marlow-tab", i), title.clone(), move |s, _, _| {
                    s.filter = i;
                    s.page_no = 0;
                    s.selected.clear();
                })
                .px(px(12.))
                .h(px(36.))
                .gap(px(6.))
                .text_color(if active { self.p.fg } else { self.p.muted })
                .when(active, |d| {
                    d.border_b_2()
                        .border_color(self.p.accent)
                        .font_weight(FontWeight::SEMIBOLD)
                })
                .child(title)
                .when_some(count, |d, n| {
                    d.child(
                        label(n.to_string())
                            .text_size(px(11.))
                            .line_height(px(18.))
                            .px(px(5.))
                            .rounded(crate::theme::RADIUS)
                            .bg(if active { self.p.fg } else { self.p.soft })
                            .text_color(if active { self.p.bg } else { self.p.muted }),
                    )
                })
            }))
    }
    fn filter_placeholder(&self) -> SharedString {
        control_label(match self.location.page {
            "orders" => "console.search.orders",
            "customers" => "console.search.customers",
            "inventory" => "console.search.inventory",
            "orders/drafts" => "console.search.drafts",
            "orders/abandoned" => "console.search.abandoned",
            "team" => "console.search.team",
            "discounts" => "console.search.discounts",
            "payments" => "console.search.payments",
            "products" => "console.search.products",
            "settings" => "console.search.settings",
            _ => "nav.searchPlaceholder",
        })
    }

    fn filter_box(&self, cx: &App) -> impl IntoElement + use<> {
        search_field(&self.query, self.filter_placeholder(), true, cx)
            .id("marlow-filter")
            .test_support()
            .w(px(260.))
    }
}
impl Console {
    pub(super) fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        if matches!(
            self.overlay.as_deref(),
            Some("Search" | "Profile" | "Account" | "Lanyard")
        ) {
            self.overlay = None;
        }
        self.sidebar_open = !self.sidebar_open;
        self.hovered = None;
        cx.notify();
    }
    fn sidebar_width(&self) -> f32 {
        if self.sidebar_open { SIDEBAR_WIDTH } else { 0. }
    }
    fn sidebar_button(&self) -> Hit {
        let (glyph, hint) = sidebar_toggle(self.sidebar_open);
        self.hit("console-sidebar-toggle", hint.clone(), |s, _, cx| {
            s.toggle_sidebar(cx)
        })
        .justify_center()
        .rounded(crate::theme::RADIUS)
        .size_8()
        .flex_shrink_0()
        .text_color(self.p.muted)
        .child(Icon::new(glyph).size_4())
        .tooltip(move |w, cx| Tooltip::new(hint.clone()).build(w, cx))
    }
    fn theme(&mut self, theme: ThemeChoice, w: &mut Window, cx: &mut Context<Self>) {
        let _ = self.parent.update(cx, |s, cx| s.set_theme(theme, w, cx));
        self.store_theme = theme;
        cx.notify()
    }
    fn side(&self) -> Div {
        let mut menu = col().gap(px(2.)).w_full();
        let mut shortcuts = col().gap(px(2.));
        for (ix, &(key, name, glyph)) in NAV[..18].iter().enumerate() {
            if ix == 1 || ix == 12 {
                if ix == 12 {
                    menu = menu.child(self.group("CHANNELS"));
                    for (j, channel) in CHANNELS.into_iter().enumerate() {
                        let count = self.rows["orders"]
                            .iter()
                            .filter(|r| {
                                r[4] == channel
                                    && matches!(r[7].as_str(), "Unfulfilled" | "Packing")
                            })
                            .count();
                        menu = menu.child(
                            self.hit(("channel", j), channel, move |s, _, cx| {
                                s.visit(
                                    Location {
                                        page: "orders",
                                        detail: None,
                                        channel: Some(channel),
                                    },
                                    cx,
                                )
                            })
                            .h_8()
                            .px(px(10.))
                            .gap(px(10.))
                            .rounded(crate::theme::RADIUS)
                            .when(self.location.channel == Some(channel), |r| {
                                r.bg(self.p.highlight).font_weight(FontWeight::MEDIUM)
                            })
                            .child(div().size(px(6.)).rounded_full().bg(self.p.accent))
                            .child(label(channel))
                            .child(space())
                            .when(count > 0, |r| {
                                r.child(
                                    self.note(count.to_string())
                                        .when(self.location.channel == Some(channel), |n| {
                                            n.text_color(self.p.fg)
                                        }),
                                )
                            }),
                        );
                    }
                }
                menu = menu.child(self.group(if ix == 1 { "STORE" } else { "MORE" }));
            }
            let active = self.location.page == key && self.location.channel.is_none();
            let count = match key {
                "orders" => self.rows["orders"]
                    .iter()
                    .filter(|r| r[7] == "Unfulfilled")
                    .count(),
                "returns" => (0..3)
                    .filter(|i| {
                        !self.toggles.contains(&format!("accept-{i}"))
                            && !self.toggles.contains(&format!("decline-{i}"))
                    })
                    .count(),
                "inventory" => self.rows["inventory"]
                    .iter()
                    .filter(|r| r[4] != "In stock")
                    .count(),
                _ => 0,
            };
            let title = if key == "help" {
                control_label("console.profile.help")
            } else {
                name.into()
            };
            let item = self
                .hit(
                    id(format!("marlow-{key}")),
                    title.clone(),
                    move |s, _, cx| s.go(key, cx),
                )
                .h_8()
                .gap_2()
                .px(px(10.))
                .rounded(crate::theme::RADIUS)
                .when(matches!(ix, 2 | 3 | 7), |d| d.ml(px(14.)).h(px(28.)))
                .when(active, |d| {
                    d.bg(self.p.highlight).font_weight(FontWeight::MEDIUM)
                })
                .child(icon(glyph, if matches!(ix, 2 | 3 | 7) { 14. } else { 16. }))
                .child(label(title))
                .child(space())
                .when(count > 0, |r| {
                    r.child(
                        self.note(count.to_string())
                            .when(active, |n| n.text_color(self.p.fg)),
                    )
                });
            if matches!(key, "settings" | "help") {
                shortcuts = shortcuts.child(item);
            } else {
                menu = menu.child(item);
            }
        }
        col()
            .w(px(SIDEBAR_WIDTH))
            .h_full()
            .flex_shrink_0()
            .bg(self.p.side)
            .border_r_1()
            .border_color(self.p.line)
            .child(
                col()
                    .flex_1()
                    .min_h_0()
                    .p_3()
                    .gap_3()
                    .child(
                        div()
                            .id("marlow-sections")
                            .overflow_y_scroll()
                            .min_h_0()
                            .flex_1()
                            .child(menu),
                    )
                    .child(
                        shortcuts.child(
                            self.hit(
                                "sidebar-search",
                                control_label("nav.searchPlaceholder"),
                                |s, w, cx| {
                                    w.focus(&s.search.focus_handle(cx), cx);
                                    s.popup("Search", w, cx);
                                },
                            )
                            .h_8()
                            .px(px(10.))
                            .gap_2()
                            .rounded(crate::theme::RADIUS)
                            .child(icon("search", 16.))
                            .child(control_label("nav.searchPlaceholder")),
                        ),
                    )
                    .child(self.profile_card()),
            )
    }
    fn group(&self, title: &'static str) -> Div {
        row()
            .h(px(22.))
            .mt(px(16.))
            .pl(px(10.))
            .text_size(px(11.))
            .text_color(self.p.muted)
            .child(title)
    }
    fn title_bar(&self, w: &Window, cx: &App) -> impl IntoElement {
        let shell = self.parent.upgrade().expect("Console belongs to its shell");
        let settings = self.this.clone();
        let actions = row()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .pr_1()
            .child(title_bar_brand(
                cx,
                self.sidebar_open,
                self.hit("marlow-home", "KEMXTRI home", |s, _, cx| {
                    s.go("overview", cx)
                })
                .h_8()
                .rounded(crate::theme::RADIUS)
                .child(brand_logo("console-wordmark", self.p.fg)),
                self.sidebar_button(),
            ))
            .child(
                space()
                    .h_full()
                    .window_control_area(WindowControlArea::Drag),
            )
            .child(
                self.hit("notifications", "Notifications", |s, w, cx| {
                    s.popup("Notifications", w, cx)
                })
                .size_8()
                .flex_shrink_0()
                .relative()
                .justify_center()
                .rounded(crate::theme::RADIUS)
                .child(icon("bell", 17.))
                .when(self.unread() > 0, |b| {
                    b.child(
                        row()
                            .absolute()
                            .top(px(-1.))
                            .right(px(-2.))
                            .rounded_full()
                            .size(px(16.))
                            .bg(self.p.primary)
                            .text_color(self.p.on_primary)
                            .text_size(px(10.))
                            .justify_center()
                            .child(self.unread().to_string()),
                    )
                }),
            )
            .child(appearance_menu(&shell, self.store_theme))
            .child(settings_button(move |cx| {
                let _ = settings.update(cx, |s, cx| s.go("settings", cx));
            }))
            .when(
                self.overlay
                    .as_deref()
                    .is_some_and(|k| !matches!(k, "Search" | "Lanyard")),
                |d| {
                    d.child(
                        div()
                            .absolute()
                            .inset_0()
                            .occlude()
                            .window_control_area(WindowControlArea::Drag),
                    )
                },
            );
        title_bar_frame(w, cx).child(actions).child(window_controls(
            w,
            cx,
            &shell.read(cx).tooltip,
            true,
        ))
    }

    fn search_title(page: &str) -> SharedString {
        format!(
            "{} {}",
            control_label("nav.searchPlaceholder"),
            link(page).1
        )
        .into()
    }

    fn parent_page(&self) -> Option<&'static str> {
        match self.location.page {
            "overview" => None,
            "orders/drafts" | "orders/abandoned" => Some("orders"),
            "products/new" => Some("products"),
            page if self.location.detail.is_some() || self.location.channel.is_some() => Some(page),
            _ => Some("overview"),
        }
    }

    fn go_up(&mut self, cx: &mut Context<Self>) {
        if let Some(page) = self.parent_page() {
            self.go(page, cx);
        }
    }

    fn breadcrumbs(&self, cx: &App) -> Div {
        let key = self.location.page;
        let parent = self.parent_page().filter(|page| *page != "overview");
        let title = if let Some(ix) = self.location.detail {
            let r = &self.rows[key][ix];
            if key == "orders" {
                r[1].as_str()
            } else {
                name(&r[0])
            }
        } else {
            self.location.channel.unwrap_or(link(key).1)
        };
        row()
            .flex_1()
            .min_w_0()
            .h_8()
            .gap_3()
            .pl_1()
            .pr_3()
            .rounded(crate::theme::RADIUS)
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().group_box)
            .overflow_hidden()
            .text_color(self.p.muted)
            .child(
                self.hit("console-home", control_label("nav.home"), |s, _, cx| {
                    s.go("overview", cx)
                })
                .size_7()
                .justify_center()
                .rounded(crate::theme::RADIUS)
                .tooltip(|w, cx| Tooltip::new(control_label("nav.home")).build(w, cx))
                .child(icon("house", 16.)),
            )
            .child(icon("chevron-right", 14.))
            .when_some(parent, |d, page| {
                let label = link(page).1;
                d.child(
                    self.hit("breadcrumb-up", label, move |s, _, cx| s.go(page, cx))
                        .h_8()
                        .flex_shrink_0()
                        .child(label),
                )
                .child(icon("chevron-right", 14.))
            })
            .child(
                strong(text(title))
                    .text_color(self.p.fg)
                    .id("breadcrumb-current")
                    .test_support()
                    .aria_label(text(title)),
            )
    }

    fn nav_bar(&self, cx: &App) -> Div {
        let up = self.this.clone();
        let reload = self.this.clone();
        let history = |forward| {
            let weak = self.this.clone();
            let (id, glyph, hint, stack) = if forward {
                (
                    "console-forward",
                    CatalogIcon::ArrowRight,
                    "nav.forward",
                    &self.forward,
                )
            } else {
                (
                    "console-back",
                    CatalogIcon::ArrowLeft,
                    "nav.back",
                    &self.history,
                )
            };
            nav_button(
                id,
                glyph,
                !stack.is_empty(),
                control_label(hint),
                move |w, cx| {
                    let _ = weak.update(cx, |s, cx| s.navigate_history(forward, w, cx));
                },
            )
        };
        row()
            .w_full()
            .h(NAV_HEIGHT)
            .relative()
            .flex_shrink_0()
            .px_3()
            .gap_2()
            .border_b_1()
            .border_color(self.p.line)
            .child(
                row()
                    .gap_3()
                    .flex_shrink_0()
                    .child(history(false))
                    .child(history(true))
                    .child(nav_button(
                        "console-up",
                        CatalogIcon::ArrowUp,
                        self.parent_page().is_some(),
                        control_label("console.nav.up"),
                        move |_, cx| {
                            let _ = up.update(cx, |s, cx| s.go_up(cx));
                        },
                    ))
                    .child(nav_button(
                        "console-refresh",
                        CatalogIcon::RotateCw,
                        true,
                        control_label("dashboard.table.refresh"),
                        move |w, cx| {
                            let _ = reload.update(cx, |s, cx| s.refresh(w, cx));
                        },
                    )),
            )
            .child(self.breadcrumbs(cx).id("console-path").test_support())
            .child(
                search_field(
                    &self.search,
                    Self::search_title(self.location.page),
                    false,
                    cx,
                )
                .id("marlow-search")
                .test_support()
                .w(px(260.))
                .flex_row_reverse()
                .flex_shrink_0()
                .on_mouse_down(MouseButton::Left, {
                    let weak = self.this.clone();
                    move |_, w, cx| {
                        let _ = weak.update(cx, |s, cx| {
                            s.overlay = Some("Search".into());
                            w.focus(&s.search.focus_handle(cx), cx);
                            cx.notify()
                        });
                    }
                }),
            )
            .when(
                self.overlay
                    .as_deref()
                    .is_some_and(|k| !matches!(k, "Search" | "Lanyard")),
                |d| d.child(div().absolute().inset_0().occlude()),
            )
    }
}
impl Render for Console {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.dark = cx.theme().is_dark();
        self.p = Palette::new(self.dark);
        self.store_theme = self
            .parent
            .read_with(cx, |p, _| p.theme)
            .unwrap_or_default();
        if let Some(accent) = self
            .toggles
            .iter()
            .find_map(|key| {
                key.strip_prefix("accent-")
                    .and_then(|v| v.parse::<usize>().ok())
            })
            .and_then(|i| panels::ACCENTS.get(i))
        {
            self.p.primary = color(*accent);
            self.p.on_primary = panels::accent_ink(*accent);
            if self.dark == (*accent != MOONLIT_POOL && *accent != CARBON[9]) {
                self.p.accent = color(*accent);
            }
        }
        if self.signed_out {
            return self.demo_login(w, cx).into_any_element();
        }
        let viewport: f32 = w.viewport_size().width.into();
        let docked = self.assistant && viewport >= 1260.;
        self.width = viewport - self.sidebar_width() - if docked { ASSISTANT_WIDTH } else { 0. };
        if self.reset_inputs {
            self.reset_inputs = false;
            let title = Self::search_title(self.location.page);
            self.search
                .update(cx, |input, cx| input.set_placeholder(title, w, cx));
            let placeholder = self.filter_placeholder();
            self.query
                .update(cx, |input, cx| input.set_placeholder(placeholder, w, cx));
            for input in [&self.search, &self.query] {
                input.update(cx, |v, cx| v.set_value("", w, cx));
            }
            if matches!(self.location.page, "products/new" | "settings")
                || (self.location.page == "products" && self.location.detail.is_some())
            {
                self.fill_fields(w, cx)
            }
        }
        if w.focused(cx).is_none() {
            w.focus(&self.root_focus, cx);
        }
        self.position_parcel(w, cx);
        let content = if self.toggles.contains("preview-empty")
            && !matches!(self.location.page, "settings" | "help")
        {
            col()
                .flex_1()
                .items_center()
                .justify_center()
                .gap_3()
                .child(icon(link(self.location.page).2, 32.))
                .child(
                    display(format!(
                        "No {} yet",
                        link(self.location.page).1.to_lowercase()
                    ))
                    .text_size(px(18.)),
                )
                .child(self.btn(
                    "exit-preview",
                    "Exit empty store preview",
                    "",
                    |s, _, cx| {
                        s.toggles.remove("preview-empty");
                        s.save(cx)
                    },
                ))
                .into_any_element()
        } else {
            match (self.location.page, self.location.detail) {
                ("overview", _) => self.overview(cx).into_any_element(),
                ("orders", Some(ix)) => self.order(ix, cx).into_any_element(),
                ("customers", Some(ix)) => self.customer(ix, cx).into_any_element(),
                ("products", Some(_)) | ("products/new", _) => self.editor(cx).into_any_element(),
                (
                    "orders" | "orders/drafts" | "orders/abandoned" | "customers" | "inventory"
                    | "discounts" | "team" | "payments",
                    _,
                ) => self.table(cx).into_any_element(),
                _ => self.other(cx).into_any_element(),
            }
        };
        col()
            .id("console-frame")
            .test_support()
            .track_focus(&self.root_focus)
            .relative()
            .size_full()
            .font_family(crate::theme::BODY)
            .text_size(px(13.))
            .line_height(px(20.))
            .bg(self.p.bg)
            .text_color(self.p.fg)
            .overflow_hidden()
            .capture_key_down(cx.listener(|s, ev: &gpui_kit::KeyDownEvent, w, cx| {
                if s.overlay.as_deref() != Some("Search")
                    || ev.keystroke.modifiers.alt
                    || !s.search.focus_handle(cx).is_focused(w)
                {
                    return;
                }
                match ev.keystroke.key.as_str() {
                    "up" | "down" => {
                        let n = s.hits(cx).len().max(1);
                        s.highlight = if ev.keystroke.key == "down" {
                            (s.highlight + 1) % n
                        } else {
                            (s.highlight + n - 1) % n
                        };
                    }
                    "enter" => {
                        if let Some((_, loc)) = s.hits(cx).get(s.highlight) {
                            s.activate_result(*loc, w, cx);
                        }
                    }
                    "escape" => {
                        s.overlay = None;
                        w.focus(&s.root_focus, cx);
                    }
                    _ => return,
                }
                cx.stop_propagation();
                cx.notify();
            }))
            .on_key_down(cx.listener(|s, ev: &gpui_kit::KeyDownEvent, w, cx| {
                let key = ev.keystroke.key.as_str();
                if s.overlay.is_none()
                    && s.location.page == "returns"
                    && !ev.keystroke.modifiers.control
                    && !s.question.focus_handle(cx).is_focused(w)
                {
                    match key {
                        "j" => {
                            s.active = (s.active + 1).min(s.rows["returns"].len().saturating_sub(1))
                        }
                        "k" => s.active = s.active.saturating_sub(1),
                        _ => {}
                    }
                    if matches!(key, "j" | "k") {
                        s.return_scroll.scroll_to_item(s.active);
                        cx.notify();
                    }
                }
                if key == "escape" && cx.stop_active_drag(w) {
                    cx.stop_propagation();
                    cx.notify();
                    return;
                }
                if key == "escape" {
                    if s.overlay.take().is_none() {
                        s.assistant = false;
                    }
                    w.blur(cx);
                    cx.notify()
                }
                if (ev.keystroke.modifiers.control
                    && key == "k"
                    && matches!(s.overlay.as_deref(), None | Some("Search")))
                    || (key == "/"
                        && s.overlay.is_none()
                        && !s
                            .fields
                            .iter()
                            .chain([&s.query, &s.search, &s.question])
                            .any(|v| v.focus_handle(cx).is_focused(w)))
                {
                    w.focus(&s.search.focus_handle(cx), cx);
                    s.overlay = Some("Search".into());
                    cx.notify();
                }
                if matches!(s.overlay.as_deref(), None | Some("Search")) {
                    match key {
                        "f5" => s.refresh(w, cx),
                        "up" if ev.keystroke.modifiers.alt => s.go_up(cx),
                        "left" | "right" if ev.keystroke.modifiers.alt => {
                            s.navigate_history(key == "right", w, cx)
                        }
                        _ => return,
                    }
                    cx.stop_propagation();
                }
            }))
            .child(self.title_bar(w, cx))
            .child(self.nav_bar(cx).id("console-nav").test_support())
            .child(
                row()
                    .id("marlow-console")
                    .test_support()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .when(self.sidebar_open, |d| {
                        d.child(
                            self.side()
                                .id("console-sidebar")
                                .test_support()
                                .with_animation("sidebar-in", motion::ease(160), |d, t| {
                                    d.relative()
                                        .left(px(-12. * (1. - t)))
                                        .opacity(0.55 + 0.45 * t)
                                }),
                        )
                    })
                    .when(docked, |d| d.child(self.assistant_panel()))
                    .child(
                        col()
                            .id("console-page")
                            .test_support()
                            .relative()
                            .h_full()
                            .flex_1()
                            .child(col().flex_1().min_h_0().child(content).with_animation(
                                id(format!(
                                    "page-enter-{}-{:?}-{}-{}-{}-{:?}-{}-{}-{}",
                                    self.location.page,
                                    self.location.detail,
                                    self.filter,
                                    self.page_no,
                                    self.days,
                                    self.sort,
                                    self.dark,
                                    self.toggles.contains("list"),
                                    self.sidebar_open
                                )),
                                motion::ease(160),
                                |d, t| d.opacity(0.68 + 0.32 * t),
                            )),
                    )
                    .when(self.assistant && !docked, |d| {
                        d.child(
                            div()
                                .absolute()
                                .left(px(self.sidebar_width()))
                                .top_0()
                                .bottom_0()
                                .occlude()
                                .shadow_lg()
                                .child(self.assistant_panel()),
                        )
                    })
                    .when_some(self.toast.as_ref(), |d, message| {
                        d.child(
                            self.card()
                                .absolute()
                                .bottom_5()
                                .left(relative(0.42))
                                .p_3()
                                .shadow_lg()
                                .child(message.clone())
                                .with_animation("toast-in", motion::settle(), |d, t| {
                                    d.bottom(px(20. * t)).opacity(t.clamp(0., 1.))
                                }),
                        )
                    })
                    .when_some(self.overlay.as_deref(), |d, overlay| match overlay {
                        "Lanyard" => d.children(self.badge.clone()),
                        "Profile" => d.child(self.profile_menu()),
                        _ => d.child(self.overlay_view(overlay, cx)),
                    }),
            )
            .into_any_element()
    }
}
