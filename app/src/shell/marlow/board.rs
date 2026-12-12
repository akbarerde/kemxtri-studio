use super::*;
use gpui_kit::{AnimationExt as _, CursorStyle, ScrollHandle};

const LANES: [&str; 4] = ["Unfulfilled", "Packing", "Ready to ship", "Shipped"];
const HEADER: f32 = 47.;
const GAP: f32 = 8.;
fn height(lane: usize) -> f32 {
    if lane == 0 { 137.375 } else { 139.375 }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Slot {
    lane: usize,
    position: usize,
}

#[derive(Default)]
pub(super) struct BoardState {
    pub(super) vertical: ScrollHandle,
    horizontal: ScrollHandle,
    moving: Option<usize>,
    target: Option<Slot>,
    pending_ship: Option<(usize, Slot)>,
}

#[derive(Clone, Copy)]
struct Parcel(usize);

struct DragCard {
    console: WeakEntity<Console>,
    ix: usize,
    lane: usize,
    width: f32,
}
impl Render for DragCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = self.width;
        let content = self
            .console
            .read_with(cx, |s, _| s.parcel_face(self.ix, self.lane, true))
            .unwrap_or_else(|_| div());
        div()
            .id("moving-order")
            .test_support()
            .w(px(width))
            .h(px(height(self.lane)))
            .font_family(crate::theme::BODY)
            .text_size(px(13.))
            .line_height(px(20.))
            .child(content)
            .with_animation("pick-up", motion::ease(150), move |card, t| {
                card.w(px(width * (1. + 0.03 * t)))
                    .top(px(-3. * t))
                    .left(px(-3. * t))
            })
    }
}
impl Console {
    fn lane_width(&self) -> f32 {
        ((self.width - 48. - 36.) / 4.).max(260.)
    }
    fn parcels(&self, lane: usize) -> Vec<usize> {
        let mut ids = self.rows["orders"]
            .iter()
            .enumerate()
            .filter(|(_, o)| o[7] == LANES[lane])
            .map(|(ix, _)| ix)
            .collect::<Vec<_>>();
        let newest = self.toggles.contains(&format!("newest-{lane}"));
        if !newest {
            ids.reverse()
        }
        if let Some(rank) = self.rows.get("board-order").and_then(|rows| rows.get(lane)) {
            ids.sort_by_key(|&ix| {
                rank.iter()
                    .position(|key| key == &self.rows["orders"][ix][1])
                    .map_or(if newest { 0 } else { usize::MAX }, |i| i + 1)
            });
        }
        ids
    }

    fn remember_slot(&mut self, ix: usize, slot: Slot) {
        let mut ids = self.parcels(slot.lane);
        ids.retain(|&v| v != ix);
        ids.insert(slot.position.min(ids.len()), ix);
        let keys = ids
            .into_iter()
            .map(|i| self.rows["orders"][i][1].clone())
            .collect();
        let lanes = self.rows.entry("board-order".into()).or_default();
        lanes.resize_with(4, Vec::new);
        lanes[slot.lane] = keys;
    }
    pub(super) fn finish_shipment(&mut self, ix: usize) {
        if let Some((order, slot)) = self.board_state.pending_ship.take()
            && order == ix
        {
            self.remember_slot(ix, slot)
        }
    }
    pub(super) fn cancel_shipment(&mut self) {
        self.board_state.pending_ship = None
    }
    fn place_parcel(&mut self, ix: usize, w: &mut Window, cx: &mut Context<Self>) {
        self.board_state.moving = None;
        let Some(slot) = self.board_state.target.take() else {
            cx.notify();
            return;
        };
        let status = LANES[slot.lane];
        let changed = self.rows["orders"][ix][7] != status;
        if changed && slot.lane == 3 {
            self.active = ix;
            self.popup("Ship order", w, cx);
            self.board_state.pending_ship = Some((ix, slot));
            return;
        }
        self.remember_slot(ix, slot);
        if changed {
            self.advance(ix, status, cx)
        } else {
            self.save(cx)
        }
    }

    pub(super) fn position_parcel(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !cx.has_active_drag() || self.location.page != "fulfilment" {
            self.board_state.moving = None;
            self.board_state.target = None;
            return;
        }
        let Some(ix) = self.board_state.moving else {
            return;
        };
        if cx.active_drag_cursor_style() != Some(CursorStyle::ClosedHand) {
            cx.set_active_drag_cursor_style(CursorStyle::ClosedHand, w);
        }
        let xscroll = &self.board_state.horizontal;
        let yscroll = &self.board_state.vertical;
        let bounds = xscroll.bounds();
        let page = yscroll.bounds();
        let mouse = w.mouse_position();
        let last = self.board_state.target.take();
        if !page.contains(&mouse) {
            return;
        }
        let edge = |d: Pixels| ((px(44.) - d) / 4.).clamp(px(0.), px(11.));
        let pan = |handle: &ScrollHandle, dx: Pixels, dy: Pixels| {
            let offset = handle.offset();
            let max = handle.max_offset();
            let next = point(
                (offset.x + dx).clamp(-max.x, px(0.)),
                (offset.y + dy).clamp(-max.y, px(0.)),
            );
            if next != offset {
                handle.set_offset(next);
                w.request_animation_frame();
            }
        };
        pan(
            xscroll,
            edge(mouse.x - bounds.left()) - edge(bounds.right() - mouse.x),
            px(0.),
        );
        pan(
            yscroll,
            px(0.),
            edge(mouse.y - page.top()) - edge(page.bottom() - mouse.y),
        );
        if !bounds.contains(&mouse) {
            return;
        }
        let x = f32::from(mouse.x - bounds.left() - xscroll.offset().x);
        let y = f32::from(mouse.y - bounds.top());
        let width = self.lane_width();
        let lane = (x / (width + 12.)).floor() as usize;
        if lane >= 4 || x % (width + 12.) > width {
            return;
        }
        let count = self.parcels(lane).into_iter().filter(|&v| v != ix).count();
        let step = height(lane) + GAP;
        // A placeholder occupies a real slot. Keep it until the pointer crosses its neighbour's centre.
        let mut slot = ((y - HEADER + step * 0.5) / step).floor() as usize;
        if let Some(prev) = last.filter(|v| v.lane == lane)
            && slot > prev.position
        {
            slot -= 1;
        }
        let extra = usize::from(last.is_some_and(|v| v.lane == lane));
        if y <= HEADER + (count + extra) as f32 * step + 64. {
            self.board_state.target = Some(Slot {
                lane,
                position: slot.min(count),
            });
        }
    }

    fn parcel_face(&self, ix: usize, i: usize, lifted: bool) -> Div {
        static CARDS: std::sync::LazyLock<HashMap<String, [String; 3]>> =
            std::sync::LazyLock::new(|| {
                serde_json::from_str(include_str!("../../../assets/marlow/packing.json")).unwrap()
            });

        let r = &self.rows["orders"][ix];
        let data = CARDS.get(&r[1]);
        let carrier = self.carrier(ix);
        let item = r[1].clone();
        let photo = data
            .map(|v| v[1].clone())
            .or_else(|| {
                self.rows
                    .get("order_items")?
                    .iter()
                    .find(|a| a[0] == item)
                    .and_then(|a| self.rows["products"].iter().find(|p| p[0] == a[1]))
                    .map(|p| p[5].clone())
            })
            .unwrap_or_default();
        let by = data.map_or("", |v| v[2].as_str());
        let placed = data.map_or("Placed just now", |v| v[0].as_str());

        col()
            .w_full()
            .h(px(height(i)))
            .flex_shrink_0()
            .p_3()
            .rounded(crate::theme::RADIUS)
            .text_color(self.p.fg)
            .when(lifted, |c| {
                c.bg(self.p.card)
                    .shadow_xl()
                    .border_1()
                    .border_color(self.p.muted.opacity(0.5))
            })
            .child(
                row()
                    .gap(px(6.))
                    .h(px(22.))
                    .child(self.photo(&photo, 28., 28.))
                    .child(self.note(text(carrier))),
            )
            .child(
                strong(format!("{} · {}", r[1], r[3]))
                    .mt(px(10.))
                    .line_height(px(17.875)),
            )
            .child(
                self.note(format!(
                    "{} {} · {} · {}",
                    r[5],
                    if r[5] == "1" { "item" } else { "items" },
                    r[8],
                    r[4]
                ))
                .mt_1()
                .line_height(px(16.5)),
            )
            .child(self.line().mt_3())
            .child(
                row()
                    .mt(px(10.))
                    .gap_1()
                    .w_full()
                    .text_size(px(12.))
                    .text_color(if i == 0 && placed.contains("Yesterday") {
                        self.p.orange
                    } else {
                        self.p.muted
                    })
                    .child(icon("calendar-days", 12.))
                    .child(label(text(placed)))
                    .child(space())
                    .when(!by.is_empty() && i > 0, |d| d.child(self.avatar(by, 22.))),
            )
    }

    fn parcel(&self, ix: usize, i: usize, index: usize) -> AnyElement {
        let weak = self.this.clone();
        let width = self.lane_width() - 22.;
        let position = index as f32 * (height(i) + GAP);
        let hovered = self.hovered == Some(("pack", ix).into());
        let ink = self.p.accent;
        let edge = self.p.line;
        let card = self
            .hit(
                ("pack", ix),
                self.rows["orders"][ix][1].clone(),
                move |s, w, cx| {
                    s.active = ix;
                    s.popup("Order summary", w, cx)
                },
            )
            .w_full()
            .flex_shrink_0()
            .h(px(height(i)))
            .rounded(crate::theme::RADIUS)
            .bg(self.p.card)
            .cursor(CursorStyle::OpenHand)
            .on_drag(Parcel(ix), move |_, _, _, cx| {
                let _ = weak.update(cx, |s, cx| {
                    s.board_state.moving = Some(ix);
                    s.board_state.target = Some(Slot {
                        lane: i,
                        position: index,
                    });
                    cx.notify()
                });
                cx.new(|_| DragCard {
                    console: weak.clone(),
                    ix,
                    lane: i,
                    width,
                })
            })
            .child(self.parcel_face(ix, i, false));
        div()
            .relative()
            .flex_shrink_0()
            .rounded(crate::theme::RADIUS)
            .border_1()
            .border_color(self.p.line)
            .when(hovered, |d| {
                d.shadow_md().border_color(edge.blend(ink.opacity(0.56)))
            })
            .m(px(-1.))
            .child(
                card.with_animation(("land", ix), motion::settle(), |card, t| {
                    card.top(px(-4. * (1. - t)))
                }),
            )
            .with_spring(
                ("parcel-position", ix),
                motion::spring(position),
                move |d, y| d.top(px(y - position)),
            )
            .into_any_element()
    }

    pub(super) fn board(&self) -> Div {
        let count = self.rows["orders"]
            .iter()
            .filter(|r| matches!(r[7].as_str(), "Packing" | "Unfulfilled" | "Ready to ship"))
            .count();
        let width = self.lane_width();
        let weak = self.this.clone();
        let drag = self.board_state.moving;
        let lanes = row()
            .items_start()
            .gap_3()
            .children(LANES.into_iter().enumerate().map(|(i, status)| {
                let mut items = self.parcels(i);
                let title = if i == 0 { "To pick" } else { status };
                let next = ["Packing", "Ready to ship", "Shipped", "Delivered"][i];
                let reverse = self.toggles.contains(&format!("newest-{i}"));
                let targets = items.clone();
                let title_move = format!("Move all {} to {next}", targets.len());
                let slot = self.board_state.target.filter(|s| s.lane == i);
                let ink = [
                    self.p.orange,
                    self.p.accent,
                    self.p.comparison,
                    self.p.green,
                ][i];
                if let Some(ix) = drag {
                    items.retain(|&item| item != ix);
                    if let Some(slot) = slot {
                        items.insert(slot.position.min(items.len()), ix)
                    }
                }
                let accent = self.p.accent;
                col()
                    .id(("lane", i))
                    .test_support()
                    .w(px(width))
                    .flex_shrink_0()
                    .p(px(10.))
                    .rounded(crate::theme::RADIUS)
                    .border_1()
                    .border_color(self.p.line)
                    .gap_2()
                    .child(
                        row()
                            .gap_2()
                            .h_6()
                            .mb_1()
                            .px_1()
                            .child(div().size_2().rounded_full().bg(ink))
                            .child(strong(title))
                            .child(
                                self.note(items.len().to_string())
                                    .px_1()
                                    .rounded(crate::theme::RADIUS)
                                    .bg(self.p.soft),
                            )
                            .child(space())
                            .child(
                                Button::new(("options", i))
                                    .ghost()
                                    .small()
                                    .icon(CatalogIcon::Ellipsis)
                                    .tooltip(format!("More options for {title}"))
                                    .dropdown_menu({
                                        let weak = self.this.clone();
                                        move |menu, _, _| {
                                            let bulk = weak.clone();
                                            let toggle = weak.clone();
                                            let orders = weak.clone();
                                            let targets = targets.clone();
                                            menu.item(
                                                PopupMenuItem::new(title_move.clone()).on_click(
                                                    move |_, _, cx| {
                                                        let _ = bulk.update(cx, |s, cx| {
                                                            for &ix in &targets {
                                                                if s.rows["orders"][ix][7] == status
                                                                {
                                                                    s.rows
                                                                        .get_mut("orders")
                                                                        .unwrap()[ix][7] =
                                                                        next.into();
                                                                    s.record_event(ix, next)
                                                                }
                                                            }
                                                            s.save(cx)
                                                        });
                                                    },
                                                ),
                                            )
                                            .item(
                                                PopupMenuItem::new(if reverse {
                                                    "Show oldest first"
                                                } else {
                                                    "Show newest first"
                                                })
                                                .on_click(move |_, _, cx| {
                                                    let _ = toggle.update(cx, |s, cx| {
                                                        let key = format!("newest-{i}");
                                                        if let Some(rank) = s
                                                            .rows
                                                            .get_mut("board-order")
                                                            .and_then(|lanes| lanes.get_mut(i))
                                                        {
                                                            rank.clear()
                                                        }
                                                        if !s.toggles.remove(&key) {
                                                            s.toggles.insert(key);
                                                        }
                                                        s.save(cx)
                                                    });
                                                }),
                                            )
                                            .item(
                                                PopupMenuItem::new("See these in Orders").on_click(
                                                    move |_, _, cx| {
                                                        let _ = orders.update(cx, |s, cx| {
                                                            s.go("orders", cx);
                                                            s.filter = i + 1;
                                                        });
                                                    },
                                                ),
                                            )
                                        }
                                    }),
                            ),
                    )
                    .children(items.into_iter().enumerate().map(|(index, ix)| {
                        if Some(ix) == drag {
                            div()
                                .id("parcel-slot")
                                .test_support()
                                .h(px(height(i)))
                                .flex_shrink_0()
                                .rounded(crate::theme::RADIUS)
                                .border_1()
                                .border_dashed()
                                .border_color(accent)
                                .bg(self.p.fg.opacity(0.05))
                                .with_animation("slot-in", motion::ease(115), |d, t| {
                                    d.opacity(0.4 + 0.6 * t)
                                })
                                .into_any_element()
                        } else {
                            self.parcel(ix, i, index)
                        }
                    }))
                    .child(
                        self.hit(("lane-add", i), "Create order", |s, w, cx| {
                            s.popup("Create order", w, cx)
                        })
                        .gap_2()
                        .h_8()
                        .px_2()
                        .child(icon("plus", 14.))
                        .child("Create order"),
                    )
                    .with_spring(
                        ("lane-highlight", i),
                        motion::spring(if slot.is_some() { 1. } else { 0. }),
                        move |d, t| d.bg(accent.opacity(0.09 * t.clamp(0., 1.))),
                    )
            }));
        col()
            .gap_6()
            .child(self.heading(
                "Fulfilment",
                format!("{count} orders to get out the door · drag a card to move it on"),
            ))
            .child(
                div()
                    .id("board-scroll")
                    .track_scroll(&self.board_state.horizontal)
                    .overflow_x_scroll()
                    .on_drag_move::<Parcel>(|_, w, _| w.refresh())
                    .on_drop(move |parcel: &Parcel, w, cx| {
                        let _ = weak.update(cx, |s, cx| s.place_parcel(parcel.0, w, cx));
                    })
                    .child(lanes),
            )
    }
}
