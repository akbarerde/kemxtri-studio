use gpui_kit::StatefulInteractiveElement as _;
use gpui_kit::Styled as _;
use gpui_kit::component::WindowExt as _;

use super::*;
mod add;
mod pointer;
mod scale;
mod tools;
mod vector;

// GPUI's Windows backend maps both grab cursors to the default arrow.
pub(super) const PAN_CURSOR: CursorStyle = if cfg!(target_os = "windows") {
    CursorStyle::PointingHand
} else {
    CursorStyle::OpenHand
};
const DRAG_CURSOR: CursorStyle = if cfg!(target_os = "windows") {
    CursorStyle::PointingHand
} else {
    CursorStyle::ClosedHand
};

// GPUI 0.3.16 queues cursor changes on Windows, but only applies the cached
// shape on WM_SETCURSOR when switching between two visible cursors. Windows
// skips that message during capture and when the pointer stays still.
#[cfg(windows)]
fn refresh_pan_cursor(panning: bool, window: &mut Window, cx: &mut App) {
    use winsafe::{HWND, co, msg::wm, prelude::*};

    let previous = window.use_state(cx, |_, _| std::cell::Cell::new(false));
    if previous.read(cx).replace(panning) == panning {
        return;
    }
    // Queue after this frame has published GPUI's new cursor, without moving
    // the pointer or releasing a held mouse button.
    window.on_next_frame(|window, _| {
        if !window.is_window_active() || !window.is_window_hovered() {
            return;
        }
        if let (Some(active), Some(focus)) = (HWND::GetActiveWindow(), HWND::GetFocus())
            && active == focus
            && HWND::GetForegroundWindow().as_ref() == Some(&active)
        {
            let mut message = wm::SetCursor {
                hwnd: focus,
                hit_test: co::HT::CLIENT,
                mouse_msg: 0,
            };
            let _ = active.PostMessage(message.as_generic_wm());
        }
    });
}

fn canvas_round_mm(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

fn canvas_fmt_mm(value: f64) -> String {
    let rounded = canvas_round_mm(value);
    if rounded == rounded.trunc() {
        format!("{}", rounded as i64)
    } else {
        format!("{rounded:.1}")
    }
}

/// Screen coordinates the engine prints as counter-clockwise: a positive
/// `rotation_deg` turns the element's +x axis up on screen. Normalizes to
/// (-180, 180].
pub(super) fn canvas_normalize_deg(deg: f64) -> f64 {
    let wrapped = deg.rem_euclid(360.0);
    if wrapped > 180.0 {
        wrapped - 360.0
    } else {
        wrapped
    }
}

pub(super) fn canvas_snap_rotation(deg: f64) -> f64 {
    canvas_normalize_deg((deg / 15.0).round() * 15.0)
}

/// Rotation for a pointer at screen angle `current_deg` (atan2 with y down)
/// after starting at `start_deg` with the element at `orig_deg`: the pointer
/// keeps its offset from the element's +x axis, whose screen angle is
/// `-rotation_deg`.
pub(super) fn canvas_rotation_for_pointer(
    orig_deg: f64,
    start_deg: f64,
    current_deg: f64,
    snap: bool,
) -> f64 {
    let deg = canvas_normalize_deg(orig_deg + start_deg - current_deg);
    let deg = (deg * 10.0).round() / 10.0;
    if snap { canvas_snap_rotation(deg) } else { deg }
}

/// One axis of snapping: the nearest adjustment within `threshold` (mm) that
/// brings any of the moving box's min/centre/max onto a candidate.
pub(super) fn canvas_snap_axis(
    min: f64,
    centre: f64,
    max: f64,
    delta: f64,
    candidates: &[f64],
    threshold: f64,
) -> (f64, Option<f64>) {
    let points = [min + delta, centre + delta, max + delta];
    let mut best: Option<(f64, f64)> = None;
    for &target in candidates {
        for point in points {
            let adjustment = target - point;
            if adjustment.abs() <= threshold
                && best.is_none_or(|(current, _)| adjustment.abs() < current.abs())
            {
                best = Some((adjustment, target));
            }
        }
    }
    best.map(|(adjustment, target)| (adjustment, Some(target)))
        .unwrap_or((0.0, None))
}

/// Snap adjustment for a proposed move of the box `(min_x, min_y, max_x,
/// max_y)` by `(dx, dy)`, plus the snapped line coordinate per axis.
#[allow(clippy::too_many_arguments)]
pub(super) fn canvas_snap(
    min_x: f64,
    min_y: f64,
    max_x: f64,
    max_y: f64,
    dx: f64,
    dy: f64,
    candidates_x: &[f64],
    candidates_y: &[f64],
    threshold_x: f64,
    threshold_y: f64,
) -> (f64, f64, Option<f64>, Option<f64>) {
    let (adjust_x, line_x) = canvas_snap_axis(
        min_x,
        (min_x + max_x) / 2.0,
        max_x,
        dx,
        candidates_x,
        threshold_x,
    );
    let (adjust_y, line_y) = canvas_snap_axis(
        min_y,
        (min_y + max_y) / 2.0,
        max_y,
        dy,
        candidates_y,
        threshold_y,
    );
    (dx + adjust_x, dy + adjust_y, line_x, line_y)
}

/// Grid snapping for one axis: the nearest multiple of `spacing` mm to the
/// moving box's min edge, within `threshold`, as `(adjusted delta, target)`.
pub(super) fn canvas_snap_grid_axis(
    min: f64,
    delta: f64,
    threshold: f64,
    spacing: f64,
) -> (f64, Option<f64>) {
    let proposed = min + delta;
    let target = (proposed / spacing).round() * spacing;
    let adjustment = target - proposed;
    if adjustment.abs() <= threshold {
        (delta + adjustment, Some(target))
    } else {
        (delta, None)
    }
}

/// CMYK percentages (0 to 100) to the picker's colour. k = 100 stays black.
pub(super) fn canvas_cmyk_to_hsla(color: ColorDto) -> Hsla {
    let channel = |value: f64| (value / 100.0).clamp(0.0, 1.0);
    let (c, m, y, k) = (
        channel(color.c),
        channel(color.m),
        channel(color.y),
        channel(color.k),
    );
    let rgba = gpui_kit::Rgba {
        r: ((1.0 - c) * (1.0 - k)) as f32,
        g: ((1.0 - m) * (1.0 - k)) as f32,
        b: ((1.0 - y) * (1.0 - k)) as f32,
        a: 1.0,
    };
    rgba.into()
}

/// An RGB triple to CMYK percentages, rounded to 0.1.
pub(super) fn canvas_rgb_to_cmyk(rgb: [u8; 3]) -> ColorDto {
    let (r, g, b) = (
        f64::from(rgb[0]) / 255.0,
        f64::from(rgb[1]) / 255.0,
        f64::from(rgb[2]) / 255.0,
    );
    let k = 1.0 - r.max(g).max(b);
    if k >= 1.0 {
        return ColorDto {
            c: 0.0,
            m: 0.0,
            y: 0.0,
            k: 100.0,
        };
    }
    let percent = |inverse: f64| (((1.0 - inverse - k) / (1.0 - k)) * 1000.0).round() / 10.0;
    ColorDto {
        c: percent(r),
        m: percent(g),
        y: percent(b),
        k: (k * 1000.0).round() / 10.0,
    }
}

/// Wheel zoom factor for a vertical delta. GPUI's Windows backend reports
/// a positive delta when the wheel rolls up (away), so up zooms in.
pub(super) fn canvas_wheel_zoom_factor(dy: f64) -> f64 {
    if dy > 0.0 { 1.1 } else { 1.0 / 1.1 }
}

/// Width and height from a PNG's IHDR chunk.
pub(super) fn canvas_png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 24 || &bytes[12..16] != b"IHDR" {
        return None;
    }
    let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    (width > 0 && height > 0).then_some((width, height))
}

/// The preview pixel under a wristband point (mm), clamped to the image.
pub(super) fn canvas_mm_to_pixel(mm: (f64, f64), image: (u32, u32)) -> (u32, u32) {
    let x = (mm.0 / 225.0 * f64::from(image.0))
        .floor()
        .clamp(0.0, f64::from(image.0 - 1));
    let y = (mm.1 / 20.0 * f64::from(image.1))
        .floor()
        .clamp(0.0, f64::from(image.1 - 1));
    (x as u32, y as u32)
}

/// The eyedropper sample at a wristband point (mm) of a rendered preview:
/// one pixel of the PNG the canvas shows, as CMYK. The GPUI `Image` type
/// carries the encoded PNG bytes, which the engine decodes for sampling.
pub(super) fn canvas_sample_png(bytes: &[u8], mm: (f64, f64)) -> Option<ColorDto> {
    let (px, py) = canvas_mm_to_pixel(mm, canvas_png_size(bytes)?);
    let rgb = kemxtri_engine::artwork::sample_png_rgb(bytes, px, py)?;
    Some(canvas_rgb_to_cmyk(rgb))
}

/// Picker colour back to CMYK percentages, rounded to 0.1.
pub(super) fn canvas_hsla_to_cmyk(color: Hsla) -> ColorDto {
    let rgba = gpui_kit::Rgba::from(color);
    let (r, g, b) = (f64::from(rgba.r), f64::from(rgba.g), f64::from(rgba.b));
    let k = 1.0 - r.max(g).max(b);
    if k >= 1.0 {
        return ColorDto {
            c: 0.0,
            m: 0.0,
            y: 0.0,
            k: 100.0,
        };
    }
    let percent = |inverse: f64| (((1.0 - inverse - k) / (1.0 - k)) * 1000.0).round() / 10.0;
    ColorDto {
        c: percent(r),
        m: percent(g),
        y: percent(b),
        k: (k * 1000.0).round() / 10.0,
    }
}

fn source_value<'a>(values: &'a HashMap<String, String>, element: &ElementDto) -> &'a str {
    values
        .get(&element.column.trim().to_lowercase())
        .map_or("", String::as_str)
}

fn measured(values: &HashMap<String, String>, element: &ElementDto) -> ElementDto {
    element.selection_for_value(source_value(values, element))
}

fn rotate_about_selection(element: &mut ElementDto, value: &str, deg: f64) {
    let mut geometry = element.selection_for_value(value);
    let [x, y, w, h] = geometry.selection_bounds_mm();
    geometry.rotation_deg = deg;
    let [left, top, width, height] = geometry.selection_bounds_mm();
    element.rotation_deg = deg;
    element.x_mm += (x + w / 2.) - (left + width / 2.);
    element.y_mm += (y + h / 2.) - (top + height / 2.);
}

pub(super) fn render(view: &PageView, cx: &App, shell: &Entity<Shell>) -> impl IntoElement {
    let border = cx.theme().border;
    let muted = cx.theme().muted_foreground;
    let fg = cx.theme().foreground;
    let primary = cx.theme().primary;
    let paper: Hsla = gpui_kit::rgb(0xffffff).into();
    let ink: Hsla = gpui_kit::rgb(0x18181b).into();
    let locked = view.canvas_locked;
    let drop_shell = shell.clone();
    let save_shell = shell.clone();

    // Type controls edit the selected element when it is text.
    let selected_text = view
        .canvas_selected
        .and_then(|ix| view.canvas_elements.get(ix))
        .and_then(|element| match &element.kind {
            ElementKindDto::Text {
                font,
                align,
                size_pt,
                underline,
                ..
            } => Some((*font, *align, *size_pt, *underline)),
            ElementKindDto::Qr { .. } => None,
        });
    let type_enabled = selected_text.is_some() && !locked;
    let font_shell = shell.clone();
    let align_shell = shell.clone();
    let snap_shell = shell.clone();
    let style_shell = shell.clone();
    let pending_controls = view.pending_artwork.map(|pending| {
        artwork::review(
            pending,
            view.pending_fit,
            view.open_wristband
                .map(|band| band.security_cut)
                .unwrap_or(SecurityCutDto::Left),
            locked,
            cx,
            shell,
        )
    });

    let (vw, vh) = match &*view.canvas_viewport_bounds.borrow() {
        Some(bounds) => (f64::from(bounds.size.width), f64::from(bounds.size.height)),
        None => (1200.0, CANVAS_VIEWPORT_H),
    };
    let fit_w = (vw - CANVAS_FIT_PAD).max(200.0);
    let strip_w = fit_w * view.canvas_zoom;
    let strip_h = strip_w * 20.0 / 225.0;
    let strip_left = (vw - strip_w) / 2.0 + view.canvas_pan.0;
    let strip_top = (vh - strip_h) / 2.0 + view.canvas_pan.1;
    let zoom_pct = (strip_w / CANVAS_ACTUAL_WIDTH_PX * 100.0).round() as i64;
    let viewport_cell = view.canvas_viewport_bounds.clone();
    // Hiding the inspector extends the drawing surface to the right. Keep
    // the same tool rows and zoom reference so artwork stays under the pointer.
    let inspector_space = view.canvas_inspector_space;
    let editor_cell = view.canvas_editor_bounds.clone();
    let pointer = pointer::Pointer::default();
    let canvas_tool = view.canvas_tool;
    let view_eyedropper = view.canvas_eyedropper;
    let view_space_held = view.canvas_space_held;
    let pan_mode = view.canvas_panning || canvas_tool == CanvasTool::Hand || view_space_held;
    let zoom_out_shell = shell.clone();
    let zoom_in_shell = shell.clone();
    let fit_view_shell = shell.clone();
    let actual_view_shell = shell.clone();
    let viewport_shell = shell.clone();
    let viewport_middle_shell = shell.clone();
    let ctx_shell = shell.clone();
    let wheel_shell = shell.clone();
    let pinch_shell = shell.clone();

    let current_font = selected_text.map(|(font, _, _, _)| font);
    let current_align = selected_text.map(|(_, align, _, _)| align);
    let current_size = selected_text.map(|(_, _, size_pt, _)| size_pt);
    let current_underline = selected_text
        .map(|(_, _, _, underline)| underline)
        .unwrap_or(false);
    let font_button = Button::new("canvas-font")
        .ghost()
        .when(type_enabled, |button| button.cursor_pointer())
        .label(control_label(match current_font {
            Some(font) if font.is_mono() => "canvas.fontGeistMono",
            _ => "canvas.fontGeist",
        }))
        .accessibility_label(control_label("canvas.font"))
        .tooltip(control_label("canvas.font"))
        .disabled(!type_enabled)
        .dropdown_menu(move |menu, _, _| {
            let mut menu = menu;
            for (mono, key) in [(false, "canvas.fontGeist"), (true, "canvas.fontGeistMono")] {
                let item_shell = font_shell.clone();
                let is_current = current_font.is_some_and(|font| font.is_mono() == mono);
                menu = menu.item(
                    pointer_checked_menu_item(control_label(key), is_current, true).on_click(
                        move |_, _, cx| {
                            item_shell
                                .update(cx, |this, cx| this.apply_canvas_font_family(mono, cx));
                        },
                    ),
                );
            }
            menu
        });
    let size_preset_shell = shell.clone();
    let size_presets = Button::new("canvas-size-preset")
        .ghost()
        .small()
        .when(type_enabled, |button| button.cursor_pointer())
        .icon(CatalogIcon::ALargeSmall)
        .accessibility_label(control_label("canvas.sizePreset"))
        .tooltip(control_label("canvas.sizePreset"))
        .disabled(!type_enabled)
        .dropdown_menu(move |menu, _, _| {
            let mut menu = menu;
            for size in [6.0, 8.0, 10.0, 12.0, 14.0, 18.0, 24.0, 36.0, 48.0, 72.0] {
                let item_shell = size_preset_shell.clone();
                let label: SharedString = format!("{size:.0} pt").into();
                menu = menu.item(
                    pointer_checked_menu_item(label, current_size == Some(size), true).on_click(
                        move |_, window, cx| {
                            item_shell.update(cx, |this, cx| {
                                this.apply_canvas_size_preset(size, window, cx)
                            });
                        },
                    ),
                );
            }
            menu
        });
    let size_controls = div()
        .id("canvas-size-field")
        .test_support()
        .w(rems(6.5))
        .h_8()
        .flex_shrink_0()
        .child(
            Input::new(view.canvas_size_input)
                .aria_label(control_label("canvas.size"))
                .disabled(!type_enabled)
                .suffix(size_presets),
        );
    let bold_shell = style_shell.clone();
    let italic_shell = style_shell.clone();
    let underline_shell = style_shell.clone();
    let bold_toggle = Toggle::new("canvas-bold")
        .ghost()
        .when(type_enabled, |toggle| toggle.cursor_pointer())
        .icon(CatalogIcon::Bold)
        .tooltip(control_label("canvas.bold"))
        .checked(current_font.is_some_and(|font| font.is_bold()))
        .disabled(!type_enabled)
        .on_click(move |next, _, cx| {
            bold_shell.update(cx, |this, cx| this.apply_canvas_bold(*next, cx));
        });
    let italic_toggle = Toggle::new("canvas-italic")
        .ghost()
        .when(type_enabled, |toggle| toggle.cursor_pointer())
        .icon(CatalogIcon::Italic)
        .tooltip(control_label("canvas.italic"))
        .checked(current_font.is_some_and(|font| font.is_italic()))
        .disabled(!type_enabled)
        .on_click(move |next, _, cx| {
            italic_shell.update(cx, |this, cx| this.apply_canvas_italic(*next, cx));
        });
    let underline_toggle = Toggle::new("canvas-underline")
        .ghost()
        .when(type_enabled, |toggle| toggle.cursor_pointer())
        .icon(CatalogIcon::Underline)
        .tooltip(control_label("canvas.underline"))
        .checked(current_underline)
        .disabled(!type_enabled)
        .on_click(move |next, _, cx| {
            underline_shell.update(cx, |this, cx| this.apply_canvas_underline(*next, cx));
        });
    let selected_color = view
        .canvas_selected
        .and_then(|ix| view.canvas_elements.get(ix))
        .map(|element| element.color)
        .unwrap_or(ColorDto {
            c: 0.0,
            m: 0.0,
            y: 0.0,
            k: 100.0,
        });
    let color_enabled = !locked && view.canvas_selected.is_some();
    let color_toggle_shell = shell.clone();
    let color_bounds_cell = view.canvas_color_bounds.clone();
    let color_control: gpui_kit::AnyElement = div()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            Button::new("canvas-text-color")
                .ghost()
                .when(color_enabled, |button| button.cursor_pointer())
                .when(view.canvas_color_open, |button| button.primary())
                .label(control_label("canvas.color"))
                .disabled(!color_enabled)
                .on_prepaint(move |bounds, _, _| {
                    *color_bounds_cell.borrow_mut() = Some(bounds);
                })
                .child(
                    div()
                        .size_4()
                        .rounded(cx.theme().radius)
                        .border_1()
                        .border_color(border)
                        .bg(tools::swatch(selected_color)),
                )
                .on_click(move |_, _, cx| {
                    color_toggle_shell.update(cx, |this, cx| this.toggle_canvas_color_popover(cx));
                }),
        )
        .into_any_element();
    let align_shell_clone = align_shell.clone();
    let align_group = ToggleGroup::new("canvas-text-align")
        .ghost()
        .single()
        .children(
            [
                (
                    AlignDto::Left,
                    CatalogIcon::TextAlignStart,
                    "canvas.alignLeft",
                ),
                (
                    AlignDto::Center,
                    CatalogIcon::TextAlignCenter,
                    "canvas.alignCenter",
                ),
                (
                    AlignDto::Right,
                    CatalogIcon::TextAlignEnd,
                    "canvas.alignRight",
                ),
            ]
            .into_iter()
            .enumerate()
            .map(|(ix, (align, icon, key))| {
                Toggle::new(("canvas-text-align-option", ix))
                    .when(type_enabled, |toggle| toggle.cursor_pointer())
                    .icon(icon)
                    .tooltip(control_label(key))
                    .checked(current_align == Some(align))
                    .disabled(!type_enabled)
            }),
        )
        .on_click(move |states, _, cx| {
            if let Some(ix) = states.iter().position(|state| *state) {
                let align = [AlignDto::Left, AlignDto::Center, AlignDto::Right][ix];
                align_shell_clone.update(cx, |this, cx| this.apply_canvas_align(align, cx));
            }
        });
    let snap_states = [
        view.canvas_snap_object,
        view.canvas_snap_guide,
        view.canvas_snap_page,
    ];
    let snap_button = Button::new("canvas-snap")
        .ghost()
        .cursor_pointer()
        .icon(CatalogIcon::Magnet)
        .accessibility_label(control_label("canvas.snap"))
        .tooltip(control_label("canvas.snap"))
        .dropdown_menu(move |menu, _, _| {
            let mut menu = menu;
            for (ix, (key, checked)) in ["canvas.snapObject", "canvas.snapGuide", "canvas.snapPage"]
                .into_iter()
                .enumerate()
                .zip(snap_states.iter().copied())
                .map(|((ix, key), checked)| (ix, (key, checked)))
            {
                let item_shell = snap_shell.clone();
                menu = menu.item(
                    pointer_checked_menu_item(control_label(key), checked, true).on_click(
                        move |_, _, cx| {
                            item_shell.update(cx, |this, cx| {
                                match ix {
                                    0 => this.canvas_snap_object = !this.canvas_snap_object,
                                    1 => this.canvas_snap_guide = !this.canvas_snap_guide,
                                    _ => this.canvas_snap_page = !this.canvas_snap_page,
                                }
                                cx.notify();
                            });
                        },
                    ),
                );
            }
            menu
        });
    let grid_shell = shell.clone();
    let grid_visible = view.canvas_grid_visible;
    let grid_spacing = view.canvas_grid_spacing_mm;
    let grid_button = Button::new("canvas-grid")
        .ghost()
        .when(grid_visible, |button| button.primary())
        .cursor_pointer()
        .icon(CatalogIcon::Grid3x3)
        .accessibility_label(control_label("canvas.grid"))
        .tooltip(control_label("canvas.grid"))
        .dropdown_menu(move |menu, _, _| {
            let mut menu = menu;
            let show_shell = grid_shell.clone();
            menu = menu.item(
                pointer_checked_menu_item(control_label("canvas.showGrid"), grid_visible, true)
                    .on_click(move |_, _, cx| {
                        show_shell.update(cx, |this, cx| {
                            this.canvas_grid_visible = !this.canvas_grid_visible;
                            cx.notify();
                        });
                    }),
            );
            for spacing in [1.0, 2.5, 5.0, 10.0, 20.0] {
                let item_shell = grid_shell.clone();
                let label: SharedString = format!("{spacing} mm").into();
                menu = menu.item(
                    pointer_checked_menu_item(label, grid_spacing == spacing, true).on_click(
                        move |_, _, cx| {
                            item_shell.update(cx, |this, cx| {
                                this.canvas_grid_spacing_mm = spacing;
                                cx.notify();
                            });
                        },
                    ),
                );
            }
            menu
        });
    let toolbar_divider = div().w(px(1.)).h_8().flex_shrink_0().bg(border);

    let toolbar = div()
        .id("canvas-editor-toolbar")
        .test_support()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_2()
        .mr(inspector_space)
        .flex_shrink_0()
        .px_6()
        .py_2()
        .border_b_1()
        .border_color(border)
        .bg(cx.theme().group_box)
        .child(add::toolbar(
            shell,
            locked || view.canvas_elements.len() >= 20,
        ))
        .child(font_button)
        .child(size_controls)
        .child(bold_toggle)
        .child(italic_toggle)
        .child(underline_toggle)
        .child(color_control)
        .child(align_group)
        .child(toolbar_divider)
        .child(snap_button)
        .child(grid_button)
        .child(div().flex_1());

    let guide_top_shell = shell.clone();
    let guide_left_shell = shell.clone();
    let rulers = div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .child(
            div()
                .id("canvas-ruler-top")
                .test_support()
                .when(!pan_mode, |ruler| ruler.block_mouse_except_scroll())
                .overflow_hidden()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(px(20.))
                .bg(cx.theme().group_box)
                .border_b_1()
                .border_color(border)
                .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                    if pan_mode {
                        return;
                    }
                    window.prevent_default();
                    cx.stop_propagation();
                    let position = event.position;
                    guide_top_shell.update(cx, |this, cx| {
                        this.begin_canvas_guide_create(false, position, cx)
                    });
                })
                .children((0..=9).map(|i| {
                    let mm = i as f64 * 25.0;
                    let x = strip_left + mm * strip_w / 225.0;
                    div()
                        .absolute()
                        .left(px(x as f32))
                        .top_0()
                        .w(px(1.))
                        .h(if i % 2 == 0 { px(10.) } else { px(6.) })
                        .bg(border)
                }))
                .children((0..=9).filter(|i| i % 2 == 0 || *i == 9).map(|i| {
                    let mm = i as f64 * 25.0;
                    let x = strip_left + mm * strip_w / 225.0;
                    div()
                        .absolute()
                        .left(px((x + 3.0) as f32))
                        .top_0()
                        .h_full()
                        .flex()
                        .items_center()
                        .line_height(rems(1.))
                        .text_xs()
                        .text_color(muted)
                        .child(SharedString::from(format!("{}", mm as i64)))
                })),
        )
        .child(
            div()
                .id("canvas-ruler-left")
                .test_support()
                .when(!pan_mode, |ruler| ruler.block_mouse_except_scroll())
                .overflow_hidden()
                .absolute()
                .left_0()
                .top_0()
                .bottom_0()
                .w(px(20.))
                .bg(cx.theme().group_box)
                .border_r_1()
                .border_color(border)
                .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                    if pan_mode {
                        return;
                    }
                    window.prevent_default();
                    cx.stop_propagation();
                    let position = event.position;
                    guide_left_shell.update(cx, |this, cx| {
                        this.begin_canvas_guide_create(true, position, cx)
                    });
                })
                .children((0..=4).map(|i| {
                    let mm = i as f64 * 5.0;
                    let y = strip_top + mm * strip_w / 225.0;
                    div()
                        .absolute()
                        .top(px(y as f32))
                        .left_0()
                        .h(px(1.))
                        .w(if i % 2 == 0 { px(10.) } else { px(6.) })
                        .bg(border)
                })),
        )
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .w(px(20.))
                .h(px(20.))
                .bg(cx.theme().group_box)
                .border_r_1()
                .border_b_1()
                .border_color(border),
        );

    let hover_bg = cx.theme().muted.opacity(0.5);
    let canvas_content = if let Some(pending) = view.pending_artwork {
        if let Some(image) = &pending.image {
            div()
                .id("wristband-canvas-pending")
                .test_support()
                .absolute()
                .left(px(strip_left as f32))
                .top(px(strip_top as f32))
                .w(px(strip_w as f32))
                .h(px(strip_h as f32))
                .bg(paper)
                .shadow_md()
                .overflow_hidden()
                .child(
                    img(ImageSource::Image(image.clone()))
                        .w_full()
                        .h_full()
                        .object_fit(ObjectFit::Fill),
                )
        } else {
            div()
                .id("wristband-canvas-pending")
                .test_support()
                .absolute()
                .left(px(strip_left as f32))
                .top(px(strip_top as f32))
                .w(px(strip_w as f32))
                .h(px(strip_h as f32))
                .rounded(crate::theme::RADIUS)
                .bg(paper)
                .shadow_md()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(ink)
                        .child(SharedString::from(pending.info.file_name.clone())),
                )
        }
    } else {
        let bounds_cell = view.canvas_bounds.clone();
        let rotating_ix = view.canvas_rotating;
        let handles = view.canvas_selected.filter(|_| {
            view.canvas_selection.len() == 1
                && !locked
                && !view.canvas_panning
                && !view.canvas_space_held
                && !view.canvas_eyedropper
                && canvas_tool == CanvasTool::Select
        });
        let outline = cx.theme().info;
        let sample_shell = shell.clone();
        let middle_shell = shell.clone();
        let space_held = view.canvas_space_held;
        let eyedropper = view.canvas_eyedropper;
        div()
            .id("wristband-canvas-strip")
            .test_support()
            .absolute()
            .left(px(strip_left as f32))
            .top(px(strip_top as f32))
            .w(px(strip_w as f32))
            .h(px(strip_h as f32))
            .bg(paper)
            .shadow_md()
            .on_prepaint(move |bounds, _, _| {
                *bounds_cell.borrow_mut() = Some(bounds);
            })
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                if eyedropper {
                    window.prevent_default();
                    cx.stop_propagation();
                    let position = event.position;
                    sample_shell.update(cx, |this, cx| {
                        this.canvas_sample_at(position, window, cx);
                    });
                }
            })
            .on_mouse_down(MouseButton::Middle, move |event, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
                let position = event.position;
                middle_shell.update(cx, |this, cx| {
                    this.begin_canvas_pan(position, MouseButton::Middle, cx);
                });
            })
            .when_some(view.canvas_backdrop, |this, image| {
                this.child(
                    img(ImageSource::Image(image.clone()))
                        .w_full()
                        .h_full()
                        .object_fit(ObjectFit::Fill),
                )
            })
            .child(vector::overlay(view.canvas_elements, view.canvas_values))
            .when(view.canvas_grid_visible, |this| {
                let grid_color = cx.theme().muted_foreground.opacity(0.5);
                let spacing = view.canvas_grid_spacing_mm;
                this.child(
                    div()
                        .id("canvas-grid-overlay")
                        .test_support()
                        .absolute()
                        .inset_0()
                        .children((0..=(225.0 / spacing) as i64).map(|i| {
                            let mm = i as f64 * spacing;
                            div()
                                .absolute()
                                .left(relative((mm / 225.0) as f32))
                                .top_0()
                                .bottom_0()
                                .w(px(1.))
                                .bg(grid_color)
                        }))
                        .children((0..=(20.0 / spacing) as i64).map(|i| {
                            let mm = i as f64 * spacing;
                            div()
                                .absolute()
                                .top(relative((mm / 20.0) as f32))
                                .left_0()
                                .right_0()
                                .h(px(1.))
                                .bg(grid_color)
                        })),
                )
            })
            .children(
                view.canvas_elements
                    .iter()
                    .enumerate()
                    .map(|(ix, element)| {
                        let selected = view.canvas_selection.contains(&ix);
                        let geometry = measured(view.canvas_values, element);
                        let [left, top, width, height] = geometry.selection_bounds_mm();
                        let drag_shell = shell.clone();
                        let middle_drag_shell = shell.clone();
                        let select_shell = shell.clone();
                        let ctx_shell = shell.clone();
                        div()
                            .id(("canvas-element", ix))
                            .test_support()
                            .role(gpui_kit::Role::Button)
                            .aria_label(SharedString::from(element.column.clone()))
                            .absolute()
                            .left(relative((left / 225.0) as f32))
                            .top(relative((top / 20.0) as f32))
                            .w(relative((width / 225.0) as f32))
                            .h(relative((height / 20.0) as f32))
                            .when(selected, |hit| {
                                hit.child(
                                    div()
                                        .id(("canvas-selection-box", ix))
                                        .test_support()
                                        .absolute()
                                        .inset_0()
                                        .child(
                                            gpui::canvas(
                                                |_, _, _| (),
                                                move |bounds, _, window, _| {
                                                    let mut path =
                                                        gpui::PathBuilder::stroke(px(1.));
                                                    for i in [0, 2, 4, 6] {
                                                        let (x, y) = scale::handle_mm(&geometry, i);
                                                        let pos = bounds.origin
                                                            + gpui::point(
                                                                bounds.size.width
                                                                    * ((x - left) / width) as f32,
                                                                bounds.size.height
                                                                    * ((y - top) / height) as f32,
                                                            );
                                                        if i == 0 {
                                                            path.move_to(pos);
                                                        } else {
                                                            path.line_to(pos);
                                                        }
                                                    }
                                                    path.close();
                                                    if let Ok(path) = path.build() {
                                                        window.paint_path(path, outline);
                                                    }
                                                },
                                            )
                                            .size_full(),
                                        ),
                                )
                            })
                            .when(eyedropper, |this| this.cursor(CursorStyle::Crosshair))
                            .when(
                                !eyedropper
                                    && !space_held
                                    && !view.canvas_panning
                                    && view.canvas_tool == CanvasTool::Select,
                                |this| {
                                    this.when(!locked, |this| {
                                        this.child(pointer.region(pointer::Shape::Move))
                                    })
                                    .cursor(
                                        if view.canvas_dragging {
                                            DRAG_CURSOR
                                        } else {
                                            CursorStyle::PointingHand
                                        },
                                    )
                                },
                            )
                            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                                window.prevent_default();
                                cx.stop_propagation();
                                if eyedropper {
                                    let position = event.position;
                                    drag_shell.update(cx, |this, cx| {
                                        this.canvas_sample_at(position, window, cx);
                                    });
                                } else if canvas_tool == CanvasTool::Hand || space_held {
                                    drag_shell.update(cx, |this, cx| {
                                        this.begin_canvas_pan(
                                            event.position,
                                            MouseButton::Left,
                                            cx,
                                        );
                                    });
                                } else if event.modifiers.control {
                                    drag_shell.update(cx, |this, cx| {
                                        this.toggle_canvas_selection(ix, window, cx)
                                    });
                                } else if event.click_count >= 2 {
                                    drag_shell.update(cx, |this, cx| {
                                        this.begin_canvas_rotate_menu(ix, cx);
                                    });
                                } else {
                                    drag_shell.update(cx, |this, cx| {
                                        this.begin_canvas_drag(ix, event.position, window, cx);
                                        if selected
                                            && rotating_ix.is_none()
                                            && let Some(drag) = &mut this.canvas_drag
                                        {
                                            drag.rotate_on_click = Some(ix);
                                        }
                                    });
                                }
                            })
                            .on_mouse_down(MouseButton::Middle, move |event, window, cx| {
                                window.prevent_default();
                                cx.stop_propagation();
                                let position = event.position;
                                middle_drag_shell.update(cx, |this, cx| {
                                    this.begin_canvas_pan(position, MouseButton::Middle, cx);
                                });
                            })
                            .on_mouse_down(MouseButton::Right, move |event, window, cx| {
                                window.prevent_default();
                                cx.stop_propagation();
                                ctx_shell.update(cx, |this, cx| {
                                    this.open_canvas_context(Some(ix), event.position, window, cx);
                                });
                            })
                            .on_click(move |event, window, cx| {
                                if event.modifiers().control
                                    || space_held
                                    || canvas_tool == CanvasTool::Hand
                                    || eyedropper
                                {
                                    return;
                                }
                                select_shell.update(cx, |this, cx| {
                                    this.select_canvas_element(ix, window, cx);
                                });
                            })
                    }),
            )
            .when_some(view.canvas_snap_x, |this, line_x| {
                this.child(
                    div()
                        .id("canvas-snap-line-x")
                        .test_support()
                        .absolute()
                        .left(relative((line_x / 225.0) as f32))
                        .top_0()
                        .bottom_0()
                        .w(px(1.))
                        .bg(primary),
                )
            })
            .when_some(view.canvas_snap_y, |this, line_y| {
                this.child(
                    div()
                        .id("canvas-snap-line-y")
                        .test_support()
                        .absolute()
                        .top(relative((line_y / 20.0) as f32))
                        .left_0()
                        .right_0()
                        .h(px(1.))
                        .bg(primary),
                )
            })
            .when_some(handles, |this, ix| {
                let geometry = measured(view.canvas_values, &view.canvas_elements[ix]);
                let [x, y, w, h] = geometry.selection_bounds_mm();
                let angle = geometry.rotation_deg.to_radians();
                let (sin, cos) = angle.sin_cos();
                let turning = rotating_ix == Some(ix);
                let scale = strip_w / 225.;
                let (mx, my) = ((x + w / 2.) * scale, (y + h / 2.) * scale);
                this.children(
                    scale::DIRECTIONS
                        .into_iter()
                        .enumerate()
                        .map(|(i, (sx, sy))| {
                            let corner = i % 2 == 0;
                            let gap = 5.;
                            let (hx, hy) = scale::handle_mm(&geometry, i);
                            let hx = hx * scale + (sx * cos + sy * sin) * gap;
                            let hy = hy * scale + (sy * cos - sx * sin) * gap;
                            let direction = (i as i32
                                - (geometry.rotation_deg / 45.).round() as i32)
                                .rem_euclid(4);
                            let handle_shell = shell.clone();
                            let label = if !turning {
                                "canvas.size"
                            } else if corner {
                                "canvas.rotate"
                            } else if sx == 0. {
                                "canvas.offsetX"
                            } else {
                                "canvas.offsetY"
                            };
                            div()
                                .id((
                                    if turning {
                                        "canvas-turn"
                                    } else {
                                        "canvas-scale"
                                    },
                                    i,
                                ))
                                .test_support()
                                .role(gpui_kit::Role::Button)
                                .aria_label(control_label(label))
                                .absolute()
                                .left(px((hx - 9.) as f32))
                                .top(px((hy - 9.) as f32))
                                .size(px(18.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor(
                                    match (turning, if turning { i as i32 % 4 } else { direction })
                                    {
                                        (true, 0 | 2) => CursorStyle::PointingHand,
                                        (false, 0) => CursorStyle::ResizeUpLeftDownRight,
                                        (false, 2) => CursorStyle::ResizeUpRightDownLeft,
                                        (false, 1) | (true, 3) => CursorStyle::ResizeUpDown,
                                        _ => CursorStyle::ResizeLeftRight,
                                    },
                                )
                                .child(pointer.region(if turning && corner {
                                    pointer::Shape::Rotate
                                } else {
                                    pointer::Shape::Native
                                }))
                                .when(!turning, |this| {
                                    this.child(
                                        div()
                                            .size(px(10.))
                                            .bg(ink)
                                            .border_1()
                                            .border_color(paper)
                                            .hover(|s| s.bg(outline)),
                                    )
                                })
                                .when(turning, |this| {
                                    let angle =
                                        (i / 2) as f32 * std::f32::consts::FRAC_PI_2 - angle as f32;
                                    this.child(pointer::rotation_handle(corner, angle, paper, ink))
                                })
                                .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                                    window.prevent_default();
                                    cx.stop_propagation();
                                    handle_shell.update(cx, |this, cx| {
                                        if turning && corner {
                                            this.begin_canvas_rotate(
                                                ix,
                                                event.position,
                                                window,
                                                cx,
                                            );
                                        } else {
                                            this.begin_canvas_drag(ix, event.position, window, cx);
                                            if turning {
                                                this.canvas_rotation_mode = Some(ix);
                                            }
                                            if let Some(drag) = &mut this.canvas_drag {
                                                drag.handle = Some((
                                                    if turning { i + 8 } else { i },
                                                    this.canvas_elements[ix].clone(),
                                                ));
                                            }
                                        }
                                    });
                                })
                        }),
                )
                .when(turning, |this| {
                    this.child(
                        div()
                            .absolute()
                            .left(px(mx as f32 - 6.))
                            .top(px(my as f32 - 6.))
                            .size(px(12.))
                            .rounded_full()
                            .border_1()
                            .border_color(ink)
                            .bg(paper)
                            .p(px(2.))
                            .child(
                                div()
                                    .size_full()
                                    .rounded_full()
                                    .border_1()
                                    .border_color(ink)
                                    .bg(outline),
                            ),
                    )
                })
            })
    };

    // Artwork facts as one muted line between the viewport and elements.
    let meta_strip = view
        .detail_artwork
        .filter(|_| view.pending_artwork.is_none())
        .map(|artwork| {
            div()
                .id("canvas-artwork-meta")
                .test_support()
                .w_full()
                .flex_shrink_0()
                .px_6()
                .py_1()
                .truncate()
                .text_xs()
                .text_color(muted)
                .child(SharedString::from(format!(
                    "{} · {} · {} · {} B · {} · {}",
                    artwork::kind_label(artwork.kind),
                    control_label("projects.detail.dimensions"),
                    artwork::dimensions(
                        artwork.width_px,
                        artwork.height_px,
                        artwork.width_mm,
                        artwork.height_mm,
                    ),
                    i18n::count_format(Lang::En, f64::from(artwork.byte_size)),
                    i18n::day_month(artwork.imported_at_ms, Lang::En),
                    artwork.file_name,
                )))
        });

    let elements_strip =
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .mr(inspector_space)
            .flex_shrink_0()
            .px_6()
            .py_2()
            .border_t_1()
            .border_color(border)
            .bg(cx.theme().group_box)
            .child(
                div()
                    .id("canvas-elements-scroll")
                    .flex_1()
                    .min_w_0()
                    .overflow_x_scroll()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .w_full()
                            .children(view.canvas_elements.iter().enumerate().map(
                                |(ix, element)| {
                                    let chip_shell = shell.clone();
                                    let selected = view.canvas_selection.contains(&ix);
                                    let button = Button::new(("canvas-element-chip", ix))
                                        .when(!locked, |this| this.cursor_pointer())
                                        .label(i18n::translate(
                                            Lang::En,
                                            "print.canvasItem",
                                            &[
                                                ("index", i18n::P::N((ix + 1) as f64)),
                                                ("column", i18n::P::S(&element.column)),
                                                (
                                                    "kind",
                                                    i18n::P::S(&control_label(
                                                        match element.kind {
                                                            ElementKindDto::Qr { .. } => "print.qr",
                                                            ElementKindDto::Text { .. } => {
                                                                "print.text"
                                                            }
                                                        },
                                                    )),
                                                ),
                                            ],
                                        ))
                                        .disabled(locked)
                                        .on_click(move |event, window, cx| {
                                            chip_shell.update(cx, |this, cx| {
                                                if event.modifiers().control {
                                                    this.toggle_canvas_selection(ix, window, cx);
                                                } else {
                                                    this.canvas_extra_selection.clear();
                                                    this.select_canvas_element(ix, window, cx);
                                                }
                                            });
                                        });
                                    if selected {
                                        button.primary()
                                    } else {
                                        button.outline()
                                    }
                                },
                            ))
                            .when(view.canvas_elements.is_empty(), |this| {
                                this.child(
                                    div()
                                        .text_sm()
                                        .text_color(muted)
                                        .child(control_label("canvas.noObjects")),
                                )
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_shrink_0()
                    .border_1()
                    .border_color(border)
                    .rounded_full()
                    .overflow_hidden()
                    .child(
                        Button::new("canvas-zoom-out")
                            .ghost()
                            .w_8()
                            .h_8()
                            .cursor_pointer()
                            .icon(CatalogIcon::Minus)
                            .on_click(move |_, _, cx| {
                                zoom_out_shell
                                    .update(cx, |this, cx| this.zoom_canvas_by(1.0 / 1.25, cx));
                            }),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .whitespace_nowrap()
                            .px_1()
                            .text_center()
                            .text_sm()
                            .text_color(fg)
                            .child(SharedString::from(format!("{zoom_pct}%"))),
                    )
                    .child(
                        Button::new("canvas-zoom-in")
                            .ghost()
                            .w_8()
                            .h_8()
                            .cursor_pointer()
                            .icon(CatalogIcon::Plus)
                            .on_click(move |_, _, cx| {
                                zoom_in_shell.update(cx, |this, cx| this.zoom_canvas_by(1.25, cx));
                            }),
                    ),
            )
            .child(
                Button::new("canvas-fit-view")
                    .outline()
                    .cursor_pointer()
                    .label(control_label("canvas.fitView"))
                    .on_click(move |_, _, cx| {
                        fit_view_shell.update(cx, |this, cx| this.fit_canvas_view(cx));
                    }),
            )
            .child(
                Button::new("canvas-actual-size")
                    .outline()
                    .cursor_pointer()
                    .label(SharedString::from("100%"))
                    .on_click(move |_, _, cx| {
                        actual_view_shell.update(cx, |this, cx| this.actual_canvas_view(cx));
                    }),
            )
            .child(
                Button::new("wristband-canvas-save")
                    .primary()
                    .when(!locked && view.canvas_dirty, |this| this.cursor_pointer())
                    .label(control_label("canvas.saveLayout"))
                    .disabled(locked || !view.canvas_dirty)
                    .on_click(move |_, _, cx| {
                        save_shell.update(cx, |this, cx| this.save_canvas_layout(cx));
                    }),
            );

    // User guides span the whole viewport, with a thin invisible grab
    // strip on each line. The draft line follows a create drag.
    let guide_scale = strip_w / 225.0;
    let mut guide_layer: Vec<gpui_kit::AnyElement> = Vec::new();
    for (ix, guide) in view.canvas_guides.iter().enumerate() {
        let guide_shell = shell.clone();
        let vertical = guide.vertical;
        let line = if vertical {
            div()
                .absolute()
                .left(px((strip_left + guide.position_mm * guide_scale) as f32))
                .top_0()
                .bottom_0()
                .w(px(1.))
                .bg(primary)
                .into_any_element()
        } else {
            div()
                .absolute()
                .top(px((strip_top + guide.position_mm * guide_scale) as f32))
                .left_0()
                .right_0()
                .h(px(1.))
                .bg(primary)
                .into_any_element()
        };
        guide_layer.push(line);
        if pan_mode {
            continue;
        }
        let capture = move |guide_shell: Entity<Shell>| {
            let on_down =
                move |event: &gpui_kit::MouseDownEvent, window: &mut Window, cx: &mut App| {
                    window.prevent_default();
                    cx.stop_propagation();
                    let position = event.position;
                    let double = event.click_count >= 2;
                    guide_shell.update(cx, |this, cx| {
                        if double {
                            this.delete_canvas_guide(ix, cx);
                        } else {
                            this.begin_canvas_guide_move(ix, position, cx);
                        }
                    });
                };
            if vertical {
                div()
                    .id(("canvas-guide", ix))
                    .test_support()
                    .role(gpui_kit::Role::Button)
                    .aria_label(control_label("canvas.snapGuide"))
                    .absolute()
                    .left(px(
                        (strip_left + guide.position_mm * guide_scale - 3.0) as f32
                    ))
                    .top_0()
                    .bottom_0()
                    .w(px(6.))
                    .cursor(CursorStyle::ResizeLeftRight)
                    .on_mouse_down(MouseButton::Left, on_down)
                    .into_any_element()
            } else {
                div()
                    .id(("canvas-guide", ix))
                    .test_support()
                    .role(gpui_kit::Role::Button)
                    .aria_label(control_label("canvas.snapGuide"))
                    .absolute()
                    .top(px(
                        (strip_top + guide.position_mm * guide_scale - 3.0) as f32
                    ))
                    .left_0()
                    .right_0()
                    .h(px(6.))
                    .cursor(CursorStyle::ResizeUpDown)
                    .on_mouse_down(MouseButton::Left, on_down)
                    .into_any_element()
            }
        };
        guide_layer.push(capture(guide_shell));
    }
    if let Some(draft) = view.canvas_guide_draft {
        let line = if draft.vertical {
            div()
                .absolute()
                .left(px((strip_left + draft.position_mm * guide_scale) as f32))
                .top_0()
                .bottom_0()
                .w(px(1.))
                .bg(primary.opacity(0.6))
                .into_any_element()
        } else {
            div()
                .absolute()
                .top(px((strip_top + draft.position_mm * guide_scale) as f32))
                .left_0()
                .right_0()
                .h(px(1.))
                .bg(primary.opacity(0.6))
                .into_any_element()
        };
        guide_layer.push(line);
    }

    // The colour popover anchors under its toolbar trigger; it is a late
    // child of the editor root so the viewport cannot paint over it.
    let color_popover = if view.canvas_color_open {
        let (btn_left, btn_top, btn_h) = match &*view.canvas_color_bounds.borrow() {
            Some(bounds) => (
                f64::from(bounds.origin.x),
                f64::from(bounds.origin.y),
                f64::from(bounds.size.height),
            ),
            None => (24.0, 44.0, 32.0),
        };
        let (ed_left, ed_top, ed_w) = match &*view.canvas_editor_bounds.borrow() {
            Some(bounds) => (
                f64::from(bounds.origin.x),
                f64::from(bounds.origin.y),
                f64::from(bounds.size.width),
            ),
            None => (0.0, 0.0, 0.0),
        };
        // Keep the popover inside the editor: anchored at a right-edge
        // trigger it would overflow under the panel and become unclickable.
        // It also starts below the whole toolbar (the viewport's top edge),
        // not just below the trigger's row, so wrapped toolbar rows cannot
        // sit under it and steal its clicks.
        let viewport_top = match &*view.canvas_viewport_bounds.borrow() {
            Some(bounds) => f64::from(bounds.origin.y),
            None => 0.0,
        };
        let popover_w = f64::from(cx.theme().font_size) * 15.0;
        let popover_left = (btn_left - ed_left)
            .max(0.0)
            .min((ed_w - popover_w).max(0.0));
        let popover_top = (btn_top + btn_h).max(viewport_top) - ed_top + 4.0;
        let eye_shell = shell.clone();
        let eye_enabled = color_enabled && view.canvas_preview.is_some();
        Some(
            div()
                .id("canvas-color-popover")
                .test_support()
                .absolute()
                .left(px(popover_left as f32))
                .top(px(popover_top.max(0.0) as f32))
                .w(rems(15.))
                .rounded(cx.theme().radius)
                .border_1()
                .border_color(border)
                .bg(cx.theme().popover)
                .p_3()
                .flex_col()
                .gap_3()
                .shadow_md()
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(tools::palette(
                    "canvas-color-preset",
                    Some(selected_color),
                    color_enabled,
                    cx,
                    shell,
                ))
                .child(
                    Button::new("canvas-eyedropper")
                        .when(view.canvas_eyedropper, |button| button.primary())
                        .when(!view.canvas_eyedropper, |button| button.outline())
                        .when(eye_enabled, |button| button.cursor_pointer())
                        .icon(CatalogIcon::Pipette)
                        .accessibility_label(control_label("canvas.eyedropper"))
                        .tooltip(control_label("canvas.eyedropper"))
                        .disabled(!eye_enabled)
                        .on_click(move |_, _, cx| {
                            eye_shell.update(cx, |this, cx| this.set_canvas_eyedropper(true, cx));
                        }),
                )
                .child(
                    gpui_kit::component::color_picker::ColorPicker::new(view.canvas_color_state)
                        .label(control_label("canvas.color"))
                        .featured_colors(
                            tools::PRESETS
                                .iter()
                                .map(|(_, rgb)| tools::swatch(canvas_rgb_to_cmyk(*rgb)))
                                .collect(),
                        ),
                )
                .into_any_element(),
        )
    } else {
        None
    };

    let key_up_shell = shell.clone();
    div()
        .id("wristband-canvas-editor")
        .relative()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .w_full()
        .track_focus(view.canvas_focus)
        .key_context("CanvasEditor")
        .on_key_up(move |event, window, cx| {
            let event = event.clone();
            key_up_shell.update(cx, |this, cx| this.canvas_key_up(&event, window, cx));
        })
        .on_prepaint(move |bounds, _, _| {
            *editor_cell.borrow_mut() = Some(bounds);
        })
        .when(!view.canvas_locked, |body| {
            body.on_drop::<ExternalPaths>(move |paths, _, cx| {
                if let Some(path) = paths.0.first() {
                    let path = path.to_string_lossy().into_owned();
                    drop_shell.update(cx, |s, cx| s.handle_artwork_path(path, cx));
                }
            })
        })
        .when_some(view.artwork_error, |body, error| {
            body.child(
                div()
                    .px_6()
                    .pt_2()
                    .text_sm()
                    .text_color(cx.theme().danger)
                    .child(error.to_owned()),
            )
        })
        .when(view.canvas_error.is_some(), |this| {
            this.child(
                div()
                    .px_6()
                    .pt_2()
                    .text_sm()
                    .text_color(cx.theme().danger)
                    .child(SharedString::from(
                        view.canvas_error.expect("canvas error present").to_owned(),
                    )),
            )
        })
        .child(toolbar)
        .child(
            div()
                .id("wristband-canvas-viewport")
                .test_support()
                .relative()
                .w_full()
                .flex_1()
                .min_h_0()
                .overflow_hidden()
                .bg(cx.theme().muted.opacity(0.6))
                .cursor(if view.canvas_eyedropper {
                    CursorStyle::Crosshair
                } else if view.canvas_panning || view.canvas_dragging {
                    DRAG_CURSOR
                } else if canvas_tool == CanvasTool::Hand || view.canvas_space_held {
                    PAN_CURSOR
                } else {
                    CursorStyle::Arrow
                })
                .on_prepaint(move |mut bounds, window, _cx| {
                    #[cfg(windows)]
                    refresh_pan_cursor(pan_mode, window, _cx);
                    bounds.size.width -= inspector_space;
                    let previous = viewport_cell.replace(Some(bounds));
                    if previous.is_none_or(|old| old.size != bounds.size) {
                        window.request_animation_frame();
                    }
                })
                .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                    window.prevent_default();
                    if view_eyedropper {
                        cx.stop_propagation();
                    } else if canvas_tool == CanvasTool::Hand || view_space_held {
                        let position = event.position;
                        viewport_shell.update(cx, |this, cx| {
                            this.begin_canvas_pan(position, MouseButton::Left, cx);
                        });
                    } else {
                        viewport_shell.update(cx, |this, cx| {
                            this.deselect_canvas(window, cx);
                        });
                    }
                })
                .on_mouse_down(MouseButton::Middle, move |event, window, cx| {
                    window.prevent_default();
                    cx.stop_propagation();
                    let position = event.position;
                    viewport_middle_shell.update(cx, |this, cx| {
                        this.begin_canvas_pan(position, MouseButton::Middle, cx);
                    });
                })
                .on_mouse_down(MouseButton::Right, move |event, window, cx| {
                    window.prevent_default();
                    cx.stop_propagation();
                    ctx_shell.update(cx, |this, cx| {
                        this.open_canvas_context(None, event.position, window, cx);
                    });
                })
                .on_pinch(move |event, _, cx| {
                    cx.stop_propagation();
                    // Windows Direct Manipulation reports the incremental scale minus one.
                    let factor = 1. + f64::from(event.delta);
                    if factor.is_finite() && factor > 0. && factor != 1. {
                        pinch_shell.update(cx, |this, cx| {
                            this.canvas_zoom_at(event.position, factor, cx);
                        });
                    }
                })
                .on_scroll(move |event, _, cx| {
                    cx.stop_propagation();
                    wheel_shell.update(cx, |this, cx| match event.delta {
                        ScrollDelta::Pixels(delta) => {
                            this.pan_canvas_by(f64::from(delta.x), f64::from(delta.y), cx);
                        }
                        ScrollDelta::Lines(delta) if !event.modifiers.shift && delta.y != 0. => {
                            this.canvas_zoom_at(
                                event.position,
                                canvas_wheel_zoom_factor(f64::from(delta.y)),
                                cx,
                            );
                        }
                        ScrollDelta::Lines(delta) => {
                            let horizontal = if delta.x != 0. { delta.x } else { delta.y };
                            this.pan_canvas_by(f64::from(horizontal) * 32., 0., cx);
                        }
                    });
                })
                .child(canvas_content)
                .children(guide_layer)
                .child(rulers)
                .child(pointer.overlay()),
        )
        .children(pending_controls.map(|review| div().px_6().py_3().flex_shrink_0().child(review)))
        .when_some(meta_strip, |this, strip| this.child(strip))
        .child(elements_strip)
        .when_some(color_popover, |this, popover| this.child(popover))
        .when(view.canvas_context.is_some(), |this| {
            let ctx = view.canvas_context.expect("canvas context present");
            type CtxHandler = Rc<dyn Fn(&mut Window, &mut App)>;
            let make_item = |id: ElementId,
                             label: SharedString,
                             icon: Option<CatalogIcon>,
                             danger: bool,
                             disabled: bool,
                             handler: CtxHandler|
             -> gpui_kit::AnyElement {
                div()
                    .id(id)
                    .test_support()
                    .role(gpui_kit::Role::Button)
                    .aria_label(label.clone())
                    .flex()
                    .items_center()
                    .gap_2()
                    .h(px(30.))
                    .px(px(8.))
                    .rounded(cx.theme().radius)
                    .when(disabled, |this| this.opacity(0.5))
                    .when(!disabled, |this| {
                        this.cursor_pointer().hover(move |style| style.bg(hover_bg))
                    })
                    .text_sm()
                    .text_color(if danger {
                        cx.theme().danger
                    } else if disabled {
                        muted
                    } else {
                        fg
                    })
                    .when_some(icon, |this, icon| this.child(Icon::new(icon).small()))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        if !disabled {
                            handler(window, cx);
                        }
                    })
                    .child(label)
                    .into_any_element()
            };
            let mut items: Vec<gpui_kit::AnyElement> = Vec::new();
            if let Some(ix) = ctx.element {
                let edit_shell = shell.clone();
                items.push(make_item(
                    ("canvas-context-edit", ix).into(),
                    control_label("common.edit"),
                    Some(CatalogIcon::PenLine),
                    false,
                    false,
                    Rc::new(move |window, cx| {
                        edit_shell.update(cx, |this, cx| {
                            this.edit_canvas_element_context(ix, window, cx);
                            this.close_canvas_context(cx);
                        });
                    }),
                ));
                let cut_shell = shell.clone();
                items.push(make_item(
                    ("canvas-context-cut", ix).into(),
                    control_label("canvas.cut"),
                    Some(CatalogIcon::Scissors),
                    false,
                    false,
                    Rc::new(move |window, cx| {
                        cut_shell.update(cx, |this, cx| {
                            this.cut_canvas_element(window, cx);
                            this.close_canvas_context(cx);
                        });
                    }),
                ));
                let copy_shell = shell.clone();
                items.push(make_item(
                    ("canvas-context-copy", ix).into(),
                    control_label("canvas.copy"),
                    Some(CatalogIcon::Copy),
                    false,
                    false,
                    Rc::new(move |_window, cx| {
                        copy_shell.update(cx, |this, cx| {
                            this.copy_canvas_element(cx);
                            this.close_canvas_context(cx);
                        });
                    }),
                ));
                let paste_shell = shell.clone();
                items.push(make_item(
                    ("canvas-context-paste", ix).into(),
                    control_label("canvas.paste"),
                    Some(CatalogIcon::ClipboardPaste),
                    false,
                    view.canvas_clipboard_empty,
                    Rc::new(move |window, cx| {
                        paste_shell.update(cx, |this, cx| {
                            this.paste_canvas_element(window, cx);
                            this.close_canvas_context(cx);
                        });
                    }),
                ));
                let duplicate_shell = shell.clone();
                items.push(make_item(
                    ("canvas-context-duplicate", ix).into(),
                    control_label("canvas.duplicate"),
                    None,
                    false,
                    false,
                    Rc::new(move |window, cx| {
                        duplicate_shell.update(cx, |this, cx| {
                            this.duplicate_canvas_element(ix, window, cx);
                            this.close_canvas_context(cx);
                        });
                    }),
                ));
                items.push(Separator::horizontal().my(px(4.)).into_any_element());
                let to_front_shell = shell.clone();
                items.push(make_item(
                    ("canvas-context-to-front", ix).into(),
                    control_label("canvas.toFront"),
                    None,
                    false,
                    false,
                    Rc::new(move |_window, cx| {
                        to_front_shell.update(cx, |this, cx| {
                            this.send_canvas_element_to(ix, true, cx);
                            this.close_canvas_context(cx);
                        });
                    }),
                ));
                let forward_shell = shell.clone();
                items.push(make_item(
                    ("canvas-context-forward", ix).into(),
                    control_label("canvas.forward"),
                    None,
                    false,
                    false,
                    Rc::new(move |_window, cx| {
                        forward_shell.update(cx, |this, cx| {
                            this.move_canvas_element(ix, true, cx);
                            this.close_canvas_context(cx);
                        });
                    }),
                ));
                let backward_shell = shell.clone();
                items.push(make_item(
                    ("canvas-context-backward", ix).into(),
                    control_label("canvas.backward"),
                    None,
                    false,
                    false,
                    Rc::new(move |_window, cx| {
                        backward_shell.update(cx, |this, cx| {
                            this.move_canvas_element(ix, false, cx);
                            this.close_canvas_context(cx);
                        });
                    }),
                ));
                let to_back_shell = shell.clone();
                items.push(make_item(
                    ("canvas-context-to-back", ix).into(),
                    control_label("canvas.toBack"),
                    None,
                    false,
                    false,
                    Rc::new(move |_window, cx| {
                        to_back_shell.update(cx, |this, cx| {
                            this.send_canvas_element_to(ix, false, cx);
                            this.close_canvas_context(cx);
                        });
                    }),
                ));
                let rotate_shell = shell.clone();
                items.push(make_item(
                    ("canvas-context-rotate", ix).into(),
                    control_label("canvas.rotate"),
                    Some(CatalogIcon::RotateCw),
                    false,
                    false,
                    Rc::new(move |_window, cx| {
                        rotate_shell.update(cx, |this, cx| {
                            this.begin_canvas_rotate_menu(ix, cx);
                            this.close_canvas_context(cx);
                        });
                    }),
                ));
                let delete_shell = shell.clone();
                items.push(make_item(
                    ("canvas-context-delete", ix).into(),
                    control_label("projects.table.delete"),
                    None,
                    true,
                    false,
                    Rc::new(move |window, cx| {
                        delete_shell.update(cx, |this, cx| {
                            this.delete_canvas_element(window, cx);
                            this.close_canvas_context(cx);
                        });
                    }),
                ));
            } else {
                if !view.canvas_clipboard_empty {
                    let paste_shell = shell.clone();
                    items.push(make_item(
                        "canvas-context-paste".into(),
                        control_label("canvas.paste"),
                        Some(CatalogIcon::ClipboardPaste),
                        false,
                        false,
                        Rc::new(move |window, cx| {
                            paste_shell.update(cx, |this, cx| {
                                this.paste_canvas_element(window, cx);
                                this.close_canvas_context(cx);
                            });
                        }),
                    ));
                }
                for (preset, label, id) in add::PRESETS {
                    let add_shell = shell.clone();
                    let at = ctx.mm;
                    items.push(make_item(
                        SharedString::from(format!("canvas-context-add-{id}")).into(),
                        control_label(label),
                        None,
                        false,
                        locked || view.canvas_elements.len() >= 20,
                        Rc::new(move |window, cx| {
                            add_shell.update(cx, |this, cx| {
                                this.close_canvas_context(cx);
                                this.choose_canvas_source(preset, at, window, cx);
                            });
                        }),
                    ));
                }
                let fit_shell = shell.clone();
                items.push(make_item(
                    "canvas-context-fit".into(),
                    control_label("canvas.fitView"),
                    None,
                    false,
                    false,
                    Rc::new(move |_window, cx| {
                        fit_shell.update(cx, |this, cx| {
                            this.fit_canvas_view(cx);
                            this.close_canvas_context(cx);
                        });
                    }),
                ));
                let actual_shell = shell.clone();
                items.push(make_item(
                    "canvas-context-actual".into(),
                    control_label("canvas.actualSize"),
                    None,
                    false,
                    false,
                    Rc::new(move |_window, cx| {
                        actual_shell.update(cx, |this, cx| {
                            this.actual_canvas_view(cx);
                            this.close_canvas_context(cx);
                        });
                    }),
                ));
            }
            this.child(
                div()
                    .absolute()
                    .left(px(ctx.x))
                    .top(px(ctx.y))
                    .w(px(190.))
                    .rounded(cx.theme().radius)
                    .border_1()
                    .border_color(border)
                    .bg(cx.theme().popover)
                    .p_1()
                    .flex_col()
                    .shadow_md()
                    .occlude()
                    .children(items),
            )
        })
}

impl Shell {
    pub(super) fn canvas_locked(&self) -> bool {
        self.detail_data
            .as_ref()
            .map(|data| data.locked)
            .unwrap_or(false)
    }

    /// Unsaved canvas state: elements or guides differ from the saved ones.
    pub(super) fn canvas_dirty(&self) -> bool {
        self.canvas_elements != self.canvas_saved || self.canvas_guides != self.canvas_saved_guides
    }

    pub(super) fn refresh_canvas_preview(&mut self) {
        let Some(id) = self.open_wristband.clone() else {
            return;
        };
        let rows = self
            .detail_data
            .as_ref()
            .map(|data| data.row_count)
            .unwrap_or(0);
        self.canvas_values.clear();
        if rows > 0
            && let Some(data) = &self.detail_data
            && let Ok(page) = self.service.data_rows(&id, 0, 1)
            && let Some(row) = page.rows.into_iter().next()
        {
            self.canvas_values.extend(
                data.columns
                    .iter()
                    .map(|column| column.name.to_lowercase())
                    .zip(row.cells)
                    .filter(|(_, value)| value.chars().count() <= 10_000),
            );
        }
        // The canvas draws data as paths. Only the underlying artwork needs a bitmap.
        if self.canvas_backdrop.as_ref().map(|(art, _)| art) != self.detail_artwork.as_ref() {
            self.canvas_backdrop = None;
            if let Some(artwork) = &self.detail_artwork {
                match self.service.preview_png(&id, 1600) {
                    Ok(bytes) => {
                        self.canvas_backdrop = Some((
                            artwork.clone(),
                            Arc::new(Image::from_bytes(ImageFormat::Png, bytes)),
                        ))
                    }
                    Err(error) => {
                        self.canvas_error = Some(i18n::translate_error(&error, Lang::En));
                        return;
                    }
                }
            }
        }
        if rows > 0 {
            match self
                .service
                .record_preview(&id, 1, 1600, self.canvas_elements.clone())
            {
                Ok((bytes, problems)) => {
                    self.canvas_preview =
                        Some(Arc::new(Image::from_bytes(ImageFormat::Png, bytes)));
                    self.canvas_problems = problems;
                    self.canvas_error = None;
                }
                Err(error) => {
                    self.canvas_error = Some(i18n::translate_error(&error, Lang::En));
                }
            }
        } else {
            self.canvas_preview = self
                .canvas_backdrop
                .as_ref()
                .map(|(_, image)| image.clone());
            self.canvas_problems.clear();
            self.canvas_error = None;
        }
    }

    fn sync_canvas_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let values = self
            .canvas_selected
            .and_then(|ix| self.canvas_elements.get(ix))
            .map(|element| {
                let size = match &element.kind {
                    ElementKindDto::Text { size_pt, .. } => canvas_fmt_mm(*size_pt),
                    ElementKindDto::Qr { .. } => String::new(),
                };
                (
                    element.x_mm,
                    element.y_mm,
                    element.width_mm,
                    size,
                    canvas_fmt_mm(element.rotation_deg),
                    element.color,
                )
            });
        let (x, y, w, size, rotation, color) = match values {
            Some((x, y, w, size, rotation, color)) => (
                canvas_fmt_mm(x),
                canvas_fmt_mm(y),
                canvas_fmt_mm(w),
                size,
                rotation,
                Some(color),
            ),
            None => (
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                None,
            ),
        };
        self.canvas_x_input
            .update(cx, |state, cx| state.set_value(x, window, cx));
        self.canvas_y_input
            .update(cx, |state, cx| state.set_value(y, window, cx));
        self.canvas_w_input
            .update(cx, |state, cx| state.set_value(w, window, cx));
        self.canvas_size_input
            .update(cx, |state, cx| state.set_value(size, window, cx));
        self.canvas_rotation_input
            .update(cx, |state, cx| state.set_value(rotation, window, cx));
        if let Some(color) = color {
            let state = self.canvas_color_state.clone();
            state.update(cx, |state, cx| {
                state.set_value(tools::swatch(color), window, cx)
            });
        }
    }

    pub(super) fn apply_canvas_size(&mut self, refresh: bool, cx: &mut Context<Self>) {
        let Some(ix) = self.canvas_selected else {
            return;
        };
        if self.canvas_locked() {
            return;
        }
        let size = self
            .canvas_size_input
            .read(cx)
            .value()
            .trim()
            .parse::<f64>()
            .ok();
        if let Some(size) = size {
            let size = (size.clamp(3.0, 72.0) * 10.0).round() / 10.0;
            let current = match self.canvas_elements.get(ix).map(|element| &element.kind) {
                Some(ElementKindDto::Text { size_pt, .. }) => Some(*size_pt),
                _ => None,
            };
            if let Some(current) = current
                && current != size
            {
                if refresh {
                    self.canvas_checkpoint();
                }
                if let Some(ElementKindDto::Text { size_pt, .. }) = self
                    .canvas_elements
                    .get_mut(ix)
                    .map(|element| &mut element.kind)
                {
                    *size_pt = size;
                }
            }
        }
        if refresh {
            self.refresh_canvas_preview();
        }
        cx.notify();
    }

    /// A preset size from the size menu, through the same clamp as typed input.
    fn apply_canvas_size_preset(&mut self, size: f64, window: &mut Window, cx: &mut Context<Self>) {
        if self.canvas_locked() {
            return;
        }
        let size = (size.clamp(3.0, 72.0) * 10.0).round() / 10.0;
        let Some(ix) = self.canvas_selected else {
            return;
        };
        let current = match self.canvas_elements.get(ix).map(|element| &element.kind) {
            Some(ElementKindDto::Text { size_pt, .. }) => *size_pt,
            _ => return,
        };
        if current == size {
            return;
        }
        self.canvas_checkpoint();
        if let Some(ElementKindDto::Text { size_pt, .. }) = self
            .canvas_elements
            .get_mut(ix)
            .map(|element| &mut element.kind)
        {
            *size_pt = size;
        }
        self.canvas_size_input.update(cx, |state, cx| {
            state.set_value(canvas_fmt_mm(size), window, cx)
        });
        self.refresh_canvas_preview();
        cx.notify();
    }

    pub(super) fn apply_canvas_rotation(&mut self, refresh: bool, cx: &mut Context<Self>) {
        let Some(ix) = self.canvas_selected else {
            return;
        };
        if self.canvas_locked() {
            return;
        }
        if let Ok(value) = self
            .canvas_rotation_input
            .read(cx)
            .value()
            .trim()
            .parse::<f64>()
        {
            let deg = (canvas_normalize_deg(value) * 10.0).round() / 10.0;
            if self
                .canvas_elements
                .get(ix)
                .is_some_and(|element| element.rotation_deg != deg)
            {
                if refresh {
                    self.canvas_checkpoint();
                }
                if let Some(element) = self.canvas_elements.get_mut(ix) {
                    rotate_about_selection(
                        element,
                        source_value(&self.canvas_values, element),
                        deg,
                    );
                }
            }
        }
        if refresh {
            self.refresh_canvas_preview();
        }
        cx.notify();
    }

    fn selected_text_face(&self) -> Option<FontDto> {
        match self
            .canvas_selected
            .and_then(|ix| self.canvas_elements.get(ix))
            .map(|element| &element.kind)
        {
            Some(ElementKindDto::Text { font, .. }) => Some(*font),
            _ => None,
        }
    }

    fn apply_canvas_font(&mut self, font: FontDto, cx: &mut Context<Self>) {
        if self.canvas_locked() || self.selected_text_face() == Some(font) {
            return;
        }
        let Some(ix) = self.canvas_selected else {
            return;
        };
        if self.selected_text_face().is_none() {
            return;
        }
        self.canvas_checkpoint();
        if let Some(ElementKindDto::Text { font: current, .. }) = self
            .canvas_elements
            .get_mut(ix)
            .map(|element| &mut element.kind)
        {
            *current = font;
        }
        self.refresh_canvas_preview();
        cx.notify();
    }

    /// Switching family keeps the bold/italic combination now active.
    fn apply_canvas_font_family(&mut self, mono: bool, cx: &mut Context<Self>) {
        let Some(current) = self.selected_text_face() else {
            return;
        };
        let font = FontDto::styled(mono, current.is_bold(), current.is_italic());
        self.apply_canvas_font(font, cx);
    }

    fn apply_canvas_bold(&mut self, bold: bool, cx: &mut Context<Self>) {
        let Some(current) = self.selected_text_face() else {
            return;
        };
        self.apply_canvas_font(
            FontDto::styled(current.is_mono(), bold, current.is_italic()),
            cx,
        );
    }

    fn apply_canvas_italic(&mut self, italic: bool, cx: &mut Context<Self>) {
        let Some(current) = self.selected_text_face() else {
            return;
        };
        self.apply_canvas_font(
            FontDto::styled(current.is_mono(), current.is_bold(), italic),
            cx,
        );
    }

    fn apply_canvas_underline(&mut self, underline: bool, cx: &mut Context<Self>) {
        if self.canvas_locked() {
            return;
        }
        let Some(ix) = self.canvas_selected else {
            return;
        };
        let current = match self.canvas_elements.get(ix).map(|element| &element.kind) {
            Some(ElementKindDto::Text { underline, .. }) => Some(*underline),
            _ => None,
        };
        let Some(current) = current.filter(|current| *current != underline) else {
            return;
        };
        let _ = current;
        self.canvas_checkpoint();
        if let Some(ElementKindDto::Text {
            underline: current, ..
        }) = self
            .canvas_elements
            .get_mut(ix)
            .map(|element| &mut element.kind)
        {
            *current = underline;
        }
        self.refresh_canvas_preview();
        cx.notify();
    }

    fn apply_canvas_align(&mut self, align: AlignDto, cx: &mut Context<Self>) {
        if self.canvas_locked() {
            return;
        }
        let current = match self
            .canvas_selected
            .and_then(|ix| self.canvas_elements.get(ix))
            .map(|element| &element.kind)
        {
            Some(ElementKindDto::Text { align, .. }) => Some(*align),
            _ => None,
        };
        if current != Some(align) {
            if current.is_none() {
                return;
            }
            let ix = self.canvas_selected.expect("align target present");
            self.canvas_checkpoint();
            if let Some(ElementKindDto::Text { align: slot, .. }) = self
                .canvas_elements
                .get_mut(ix)
                .map(|element| &mut element.kind)
            {
                *slot = align;
            }
        } else {
            return;
        }
        self.refresh_canvas_preview();
        cx.notify();
    }

    /// One checkpoint per colour-popover session, however many slider
    /// steps the picker reports inside it.
    fn canvas_color_checkpoint(&mut self) {
        if !self.canvas_color_undo_done {
            self.canvas_checkpoint();
            self.canvas_color_undo_done = true;
        }
    }

    pub(super) fn apply_canvas_color(&mut self, color: Hsla, cx: &mut Context<Self>) {
        // A featured swatch is a print preview. Preserve its original CMYK ink recipe.
        let ink = tools::PRESETS
            .iter()
            .map(|(_, rgb)| canvas_rgb_to_cmyk(*rgb))
            .find(|&ink| tools::swatch(ink) == color)
            .unwrap_or_else(|| canvas_hsla_to_cmyk(color));
        self.apply_canvas_cmyk(ink, cx);
    }

    fn apply_canvas_preset_color(
        &mut self,
        rgb: [u8; 3],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let cmyk = canvas_rgb_to_cmyk(rgb);
        if self.apply_canvas_cmyk(cmyk, cx) {
            let state = self.canvas_color_state.clone();
            let hsla = tools::swatch(cmyk);
            state.update(cx, |state, cx| state.set_value(hsla, window, cx));
        }
    }

    fn apply_canvas_cmyk(&mut self, color: ColorDto, cx: &mut Context<Self>) -> bool {
        if self.canvas_locked() {
            return false;
        }
        let indices = self.canvas_selection_indices();
        if indices
            .iter()
            .all(|&ix| self.canvas_elements[ix].color == color)
        {
            return false;
        }
        self.canvas_color_checkpoint();
        for ix in indices {
            self.canvas_elements[ix].color = color;
        }
        self.refresh_canvas_preview();
        cx.notify();
        true
    }

    fn set_canvas_column(&mut self, column: String, cx: &mut Context<Self>) {
        if self.canvas_locked() {
            return;
        }
        let Some(ix) = self.canvas_selected else {
            return;
        };
        if self
            .canvas_elements
            .get(ix)
            .is_none_or(|element| element.column == column)
        {
            return;
        }
        self.canvas_checkpoint();
        if let Some(element) = self.canvas_elements.get_mut(ix) {
            element.column = column;
        }
        self.refresh_canvas_preview();
        cx.notify();
    }

    pub(super) fn apply_canvas_inputs(&mut self, refresh: bool, cx: &mut Context<Self>) {
        let Some(ix) = self.canvas_selected else {
            return;
        };
        if self.canvas_locked() {
            return;
        }
        let parse = |input: &Entity<InputState>| input.read(cx).value().trim().parse::<f64>().ok();
        let x = parse(&self.canvas_x_input);
        let y = parse(&self.canvas_y_input);
        let w = parse(&self.canvas_w_input);
        let changed = self.canvas_elements.get(ix).is_some_and(|element| {
            x.is_some_and(|x| canvas_round_mm(x.clamp(-225.0, 450.0)) != element.x_mm)
                || y.is_some_and(|y| canvas_round_mm(y.clamp(-20.0, 40.0)) != element.y_mm)
                || w.is_some_and(|w| canvas_round_mm(w.clamp(1.0, 225.0)) != element.width_mm)
        });
        if changed && refresh {
            self.canvas_checkpoint();
        }
        if let Some(element) = self.canvas_elements.get_mut(ix) {
            if let Some(x) = x {
                element.x_mm = canvas_round_mm(x.clamp(-225.0, 450.0));
            }
            if let Some(y) = y {
                element.y_mm = canvas_round_mm(y.clamp(-20.0, 40.0));
            }
            if let Some(w) = w {
                if matches!(element.kind, ElementKindDto::Qr { .. }) {
                    *element = scale::with_qr_width(element, canvas_round_mm(w));
                } else {
                    element.width_mm = canvas_round_mm(w.clamp(1.0, 225.0));
                }
            }
        }
        if refresh {
            self.refresh_canvas_preview();
        }
        cx.notify();
    }

    pub(super) fn canvas_selection_indices(&self) -> Vec<usize> {
        let Some(primary) = self.canvas_selected else {
            return Vec::new();
        };
        let mut indices = self.canvas_extra_selection.clone();
        indices.push(primary);
        indices.retain(|&i| i < self.canvas_elements.len());
        let groups: HashSet<_> = indices
            .iter()
            .filter_map(|&i| self.canvas_elements[i].group.as_deref())
            .collect();
        if !groups.is_empty() {
            indices.extend(
                self.canvas_elements
                    .iter()
                    .enumerate()
                    .filter_map(|(i, el)| {
                        el.group
                            .as_deref()
                            .is_some_and(|g| groups.contains(g))
                            .then_some(i)
                    }),
            );
        }
        indices.sort_unstable();
        indices.dedup();
        indices
    }

    pub(super) fn toggle_canvas_selection(
        &mut self,
        ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.canvas_locked() || ix >= self.canvas_elements.len() {
            return;
        }
        let mut indices = self.canvas_selection_indices();
        if indices.contains(&ix) {
            let group = &self.canvas_elements[ix].group;
            indices.retain(|&i| {
                i != ix && (group.is_none() || self.canvas_elements[i].group != *group)
            });
        } else {
            indices.push(ix);
        }
        self.canvas_rotation_mode = None;
        self.canvas_rotate = None;
        self.canvas_selected = indices.pop();
        self.canvas_extra_selection = indices;
        self.canvas_color_undo_done = false;
        window.focus(&self.canvas_focus.clone(), cx);
        self.sync_canvas_inputs(window, cx);
        cx.notify();
    }

    fn select_canvas_element(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if ix < self.canvas_elements.len() {
            let mut selection = self.canvas_selection_indices();
            if selection.contains(&ix) {
                selection.retain(|&i| i != ix);
                self.canvas_extra_selection = selection;
            } else {
                self.canvas_extra_selection.clear();
            }
            if self.canvas_rotation_mode != Some(ix) {
                self.canvas_rotation_mode = None;
                self.canvas_rotate = None;
            }
            self.canvas_selected = Some(ix);
            self.canvas_color_undo_done = false;
            window.focus(&self.canvas_focus.clone(), cx);
            self.sync_canvas_inputs(window, cx);
            cx.notify();
        }
    }

    fn delete_canvas_element(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.canvas_selected else {
            return;
        };
        if self.canvas_locked() || ix >= self.canvas_elements.len() {
            return;
        }
        self.canvas_checkpoint();
        self.remove_selected_canvas_element(window, cx);
    }

    fn remove_selected_canvas_element(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.canvas_selected else {
            return;
        };
        if ix >= self.canvas_elements.len() {
            return;
        }
        self.canvas_extra_selection.clear();
        self.canvas_elements.remove(ix);
        self.canvas_rotation_mode = None;
        self.canvas_rotate = None;
        self.canvas_selected = if self.canvas_elements.is_empty() {
            None
        } else {
            Some(ix.min(self.canvas_elements.len() - 1))
        };
        self.refresh_canvas_preview();
        self.sync_canvas_inputs(window, cx);
        cx.notify();
    }

    fn copy_canvas_element(&mut self, cx: &mut Context<Self>) {
        let Some(ix) = self.canvas_selected else {
            return;
        };
        if let Some(element) = self.canvas_elements.get(ix).cloned() {
            self.canvas_clipboard = Some(element);
            self.canvas_paste_count = 0;
        }
        cx.notify();
    }

    fn cut_canvas_element(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.canvas_locked() {
            return;
        }
        let Some(ix) = self.canvas_selected else {
            return;
        };
        let Some(element) = self.canvas_elements.get(ix).cloned() else {
            return;
        };
        self.canvas_checkpoint();
        self.canvas_clipboard = Some(element);
        self.canvas_paste_count = 0;
        self.remove_selected_canvas_element(window, cx);
    }

    fn paste_canvas_element(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.canvas_locked() || self.canvas_elements.len() >= 20 {
            return;
        }
        let Some(source) = self.canvas_clipboard.clone() else {
            return;
        };
        self.canvas_checkpoint();
        self.canvas_paste_count += 1;
        let step = f64::from(self.canvas_paste_count);
        let mut copy = source;
        copy.id =
            self.unique_canvas_element_id(&format!("{}-p{}", copy.id, self.canvas_paste_count));
        copy.x_mm = (copy.x_mm + 5.0 * step).clamp(-225.0, 450.0);
        copy.y_mm = (copy.y_mm + 2.0 * step).clamp(-20.0, 40.0);
        let at = self
            .canvas_selected
            .map(|ix| (ix + 1).min(self.canvas_elements.len()))
            .unwrap_or(self.canvas_elements.len());
        self.canvas_elements.insert(at, copy);
        self.canvas_rotation_mode = None;
        self.canvas_rotate = None;
        self.canvas_extra_selection.clear();
        self.canvas_selected = Some(at);
        self.canvas_color_undo_done = false;
        self.refresh_canvas_preview();
        self.sync_canvas_inputs(window, cx);
        cx.notify();
    }

    /// A fresh element id from `base`, extended until unused and kept
    /// within the layout id limit.
    fn unique_canvas_element_id(&self, base: &str) -> String {
        let mut id: String = base.chars().take(48).collect();
        while self.canvas_elements.iter().any(|element| element.id == id) {
            id.push('x');
        }
        id
    }

    fn edit_canvas_element_context(
        &mut self,
        ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.canvas_panel_hidden = false;
        self.select_canvas_element(ix, window, cx);
        self.page_focus = Some(PageFocus::new("canvas-column-select", cx));
    }

    pub(super) fn add_canvas_element(
        &mut self,
        column: String,
        preset: PresetDto,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = self.open_wristband.clone() else {
            return;
        };
        if self.canvas_locked() || self.canvas_elements.len() >= 20 {
            return;
        }
        let with_qr = self
            .canvas_elements
            .iter()
            .any(|element| matches!(element.kind, ElementKindDto::Qr { .. }));
        match self
            .service
            .presets(&id, preset, &column, with_qr, &self.canvas_elements)
        {
            Ok(mut elements) => {
                if !elements.is_empty() {
                    self.canvas_checkpoint();
                }
                let start = self.canvas_elements.len();
                self.canvas_elements.append(&mut elements);
                if self.canvas_elements.len() > start {
                    self.canvas_extra_selection.clear();
                    self.canvas_rotation_mode = None;
                    self.canvas_selected = Some(start);
                }
                self.canvas_error = None;
                self.refresh_canvas_preview();
                self.sync_canvas_inputs(window, cx);
            }
            Err(error) => {
                self.canvas_error = Some(i18n::translate_error(&error, Lang::En));
            }
        }
        cx.notify();
    }

    fn add_canvas_element_at_point(
        &mut self,
        column: String,
        preset: PresetDto,
        at: Option<(f64, f64)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let start = self.canvas_elements.len();
        self.add_canvas_element(column, preset, window, cx);
        let Some((click_x, click_y)) = at else {
            return;
        };
        if self.canvas_elements.len() <= start {
            return;
        }
        let (min_x, min_y, max_x, max_y) = self.canvas_elements[start..].iter().fold(
            (f64::MAX, f64::MAX, f64::MIN, f64::MIN),
            |(x0, y0, x1, y1), element| {
                let [x, y, width, height] =
                    measured(&self.canvas_values, element).selection_bounds_mm();
                (x0.min(x), y0.min(y), x1.max(x + width), y1.max(y + height))
            },
        );
        let mut dx = click_x - (min_x + max_x) / 2.0;
        let mut dy = click_y - (min_y + max_y) / 2.0;
        if max_x - min_x <= 225.0 {
            dx = dx.clamp(-min_x, 225.0 - max_x);
        }
        if max_y - min_y <= 20.0 {
            dy = dy.clamp(-min_y, 20.0 - max_y);
        }
        for element in &mut self.canvas_elements[start..] {
            element.x_mm = canvas_round_mm((element.x_mm + dx).clamp(-225.0, 450.0));
            element.y_mm = canvas_round_mm((element.y_mm + dy).clamp(-20.0, 40.0));
        }
        self.refresh_canvas_preview();
        self.sync_canvas_inputs(window, cx);
        cx.notify();
    }

    pub(super) fn save_canvas_layout(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.open_wristband.clone() else {
            return;
        };
        if self.canvas_locked() {
            return;
        }
        match self.service.save_layout_with_guides(
            &id,
            self.canvas_elements.clone(),
            self.canvas_guides.clone(),
        ) {
            Ok(layout) => {
                self.canvas_elements = layout.elements.clone();
                self.canvas_saved = layout.elements;
                self.canvas_guides = layout.guides.clone();
                self.canvas_saved_guides = layout.guides;
                self.canvas_error = None;
                self.refresh_canvas_preview();
            }
            Err(error) => {
                self.canvas_error = Some(i18n::translate_error(&error, Lang::En));
            }
        }
        cx.notify();
    }

    pub(super) fn begin_canvas_drag(
        &mut self,
        ix: usize,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.canvas_locked() || ix >= self.canvas_elements.len() {
            return;
        }

        if !self.canvas_selection_indices().contains(&ix) {
            self.canvas_extra_selection.clear();
            self.canvas_selected = Some(ix);
        }
        self.canvas_color_undo_done = false;
        self.canvas_rotation_mode = None;
        self.canvas_rotate = None;
        self.canvas_snap_x = None;
        self.canvas_snap_y = None;
        window.focus(&self.canvas_focus.clone(), cx);
        let indices = self.canvas_selection_indices();
        let orig = indices
            .iter()
            .map(|&i| (self.canvas_elements[i].x_mm, self.canvas_elements[i].y_mm))
            .collect();
        self.canvas_drag = Some(CanvasDrag {
            rotate_on_click: None,
            moved: false,
            horizontal_lock: None,
            handle: None,
            indices,
            start: position,
            orig,
        });
        self.sync_canvas_inputs(window, cx);
        cx.notify();
    }

    pub(super) fn drag_canvas_to(
        &mut self,
        position: Point<Pixels>,
        shift: bool,
        cx: &mut Context<Self>,
    ) {
        if let Some(drag) = &mut self.canvas_drag
            && !drag.moved
        {
            let delta = position - drag.start;
            if delta.x.abs().max(delta.y.abs()) < px(2.) {
                return;
            }
            drag.moved = true;
            self.canvas_checkpoint();
        }
        let Some(drag) = &mut self.canvas_drag else {
            return;
        };
        let Some(bounds) = *self.canvas_bounds.borrow() else {
            return;
        };
        let width_px = f32::from(bounds.size.width);
        let height_px = f32::from(bounds.size.height);
        if width_px <= 0.0 || height_px <= 0.0 {
            return;
        }
        let mut dx = f64::from(position.x - drag.start.x) * 225.0 / f64::from(width_px);
        let mut dy = f64::from(position.y - drag.start.y) * 20.0 / f64::from(height_px);
        let mut candidates_x: Vec<f64> = Vec::new();
        let mut candidates_y: Vec<f64> = Vec::new();
        if self.canvas_snap_page {
            candidates_x.extend([0.0, 112.5, 225.0]);
            candidates_y.extend([0.0, 10.0, 20.0]);
        }
        if self.canvas_snap_guide {
            for guide in &self.canvas_guides {
                if guide.vertical {
                    candidates_x.push(guide.position_mm);
                } else {
                    candidates_y.push(guide.position_mm);
                }
            }
        }
        let (other_x, other_y) = (candidates_x.len(), candidates_y.len());
        if self.canvas_snap_object {
            for (ix, element) in self.canvas_elements.iter().enumerate() {
                if drag.indices.contains(&ix) {
                    continue;
                }
                let [x, y, w, h] = measured(&self.canvas_values, element).selection_bounds_mm();
                candidates_x.extend([x, x + w / 2., x + w]);
                candidates_y.extend([y, y + h / 2., y + h]);
            }
        }
        let (end_x, end_y) = (candidates_x.len(), candidates_y.len());
        let threshold_x = 8.0 * 225.0 / f64::from(width_px);
        let threshold_y = 8.0 * 20.0 / f64::from(height_px);
        if let Some((handle, original)) = &drag.handle
            && *handle < 8
        {
            if self.canvas_grid_visible {
                let spacing = self.canvas_grid_spacing_mm;
                candidates_x.extend((0..=(225. / spacing) as usize).map(|i| i as f64 * spacing));
                candidates_y.extend((0..=(20. / spacing) as usize).map(|i| i as f64 * spacing));
            }
            if let Some(element) = self
                .canvas_selected
                .and_then(|ix| self.canvas_elements.get_mut(ix))
            {
                let resize = |targets| {
                    scale::snap_resize(
                        original,
                        source_value(&self.canvas_values, original),
                        *handle,
                        (dx, dy),
                        targets,
                        threshold_x.min(threshold_y),
                    )
                };
                let (resized, line_x, line_y) = if end_x > other_x {
                    match resize((&candidates_x[other_x..end_x], &candidates_y[other_y..end_y])) {
                        (_, None, None) => resize((&candidates_x, &candidates_y)),
                        hit => hit,
                    }
                } else {
                    resize((&candidates_x, &candidates_y))
                };
                *element = resized;
                self.canvas_snap_x = line_x;
                self.canvas_snap_y = line_y;
                cx.notify();
            }
            return;
        }
        if !shift {
            drag.horizontal_lock = None;
        } else if drag.handle.is_none() && drag.horizontal_lock.is_none() {
            let travel = position - drag.start;
            if travel.x.abs().max(travel.y.abs()) < px(2.) {
                return;
            }
            drag.horizontal_lock = Some(travel.x.abs() >= travel.y.abs());
        }
        if self.canvas_snap_object
            || self.canvas_snap_guide
            || self.canvas_snap_page
            || self.canvas_grid_visible
        {
            let mut min_x = f64::MAX;
            let mut min_y = f64::MAX;
            let mut max_x = f64::MIN;
            let mut max_y = f64::MIN;
            for (k, &ix) in drag.indices.iter().enumerate() {
                let element = &self.canvas_elements[ix];
                let (ox, oy) = drag.orig[k];
                let [x, y, w, h] = measured(&self.canvas_values, element).selection_bounds_mm();
                let (left, top) = (x + ox - element.x_mm, y + oy - element.y_mm);
                min_x = min_x.min(left);
                min_y = min_y.min(top);
                max_x = max_x.max(left + w);
                max_y = max_y.max(top + h);
            }
            let (mut snapped_dx, mut snapped_dy, mut line_x, mut line_y) = canvas_snap(
                min_x,
                min_y,
                max_x,
                max_y,
                dx,
                dy,
                &candidates_x,
                &candidates_y,
                threshold_x,
                threshold_y,
            );
            // Prefer another object over page and grid lines on each axis.
            if end_x > other_x {
                let (tx, ty, lx, ly) = canvas_snap(
                    min_x,
                    min_y,
                    max_x,
                    max_y,
                    dx,
                    dy,
                    &candidates_x[other_x..],
                    &candidates_y[other_y..],
                    threshold_x,
                    threshold_y,
                );
                if lx.is_some() {
                    snapped_dx = tx;
                    line_x = lx;
                }
                if ly.is_some() {
                    snapped_dy = ty;
                    line_y = ly;
                }
            }
            if self.canvas_grid_visible {
                let (grid_dx, grid_line_x) = canvas_snap_grid_axis(
                    min_x,
                    snapped_dx,
                    threshold_x,
                    self.canvas_grid_spacing_mm,
                );
                if line_x.is_none() && grid_line_x.is_some() {
                    snapped_dx = grid_dx;
                    line_x = grid_line_x;
                }
                let (grid_dy, grid_line_y) = canvas_snap_grid_axis(
                    min_y,
                    snapped_dy,
                    threshold_y,
                    self.canvas_grid_spacing_mm,
                );
                if line_y.is_none() && grid_line_y.is_some() {
                    snapped_dy = grid_dy;
                    line_y = grid_line_y;
                }
            }
            dx = snapped_dx;
            dy = snapped_dy;
            self.canvas_snap_x = line_x;
            self.canvas_snap_y = line_y;
        } else {
            self.canvas_snap_x = None;
            self.canvas_snap_y = None;
        }
        if let Some(horizontal) = drag
            .handle
            .as_ref()
            .map(|(axis, _)| axis % 4 == 1)
            .or(drag.horizontal_lock)
        {
            if horizontal {
                dy = 0.;
                self.canvas_snap_y = None;
            } else {
                dx = 0.;
                self.canvas_snap_x = None;
            }
        }
        for (k, &ix) in drag.indices.iter().enumerate() {
            let (ox, oy) = drag.orig[k];
            if let Some(element) = self.canvas_elements.get_mut(ix) {
                element.x_mm = if dx == 0. {
                    ox
                } else if self.canvas_snap_x.is_some() {
                    (ox + dx).clamp(-225.0, 450.0)
                } else {
                    canvas_round_mm((ox + dx).clamp(-225.0, 450.0))
                };
                element.y_mm = if dy == 0. {
                    oy
                } else if self.canvas_snap_y.is_some() {
                    (oy + dy).clamp(-20.0, 40.0)
                } else {
                    canvas_round_mm((oy + dy).clamp(-20.0, 40.0))
                };
            }
        }
        cx.notify();
    }

    pub(super) fn end_canvas_drag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.canvas_snap_x = None;
        self.canvas_snap_y = None;
        if let Some(drag) = self.canvas_drag.take() {
            if drag.moved {
                self.refresh_canvas_preview();
                self.sync_canvas_inputs(window, cx);
            } else if let Some(ix) = drag.rotate_on_click {
                self.begin_canvas_rotate_menu(ix, cx);
            }
            cx.notify();
        }
    }

    fn canvas_pointer_mm(&self, position: Point<Pixels>) -> Option<(f64, f64)> {
        let bounds = (*self.canvas_bounds.borrow())?;
        let width = f64::from(bounds.size.width);
        let height = f64::from(bounds.size.height);
        if width <= 0.0 || height <= 0.0 {
            return None;
        }
        Some((
            (f64::from(position.x) - f64::from(bounds.origin.x)) * 225.0 / width,
            (f64::from(position.y) - f64::from(bounds.origin.y)) * 20.0 / height,
        ))
    }

    fn canvas_screen_angle(&self, position: Point<Pixels>, centre_mm: (f64, f64)) -> f64 {
        match self.canvas_pointer_mm(position) {
            Some((x, y)) => (y - centre_mm.1).atan2(x - centre_mm.0).to_degrees(),
            None => 0.0,
        }
    }

    pub(super) fn begin_canvas_rotate(
        &mut self,
        ix: usize,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.canvas_locked() || ix >= self.canvas_elements.len() {
            return;
        }
        self.canvas_checkpoint();
        self.canvas_drag = None;
        self.canvas_snap_x = None;
        self.canvas_snap_y = None;
        self.canvas_selected = Some(ix);
        self.canvas_color_undo_done = false;
        let element = &self.canvas_elements[ix];
        self.canvas_rotation_mode = Some(ix);
        let [x, y, w, h] = measured(&self.canvas_values, element).selection_bounds_mm();
        let centre_mm = (x + w / 2., y + h / 2.);
        let start_screen_deg = self.canvas_screen_angle(position, centre_mm);
        self.canvas_rotate = Some(CanvasRotate {
            ix,
            centre_mm,
            start_screen_deg,
            orig_deg: element.rotation_deg,
        });
        self.sync_canvas_inputs(window, cx);
        cx.notify();
    }

    pub(super) fn begin_canvas_rotate_menu(&mut self, ix: usize, cx: &mut Context<Self>) {
        if self.canvas_locked() || ix >= self.canvas_elements.len() {
            return;
        }
        self.canvas_extra_selection.clear();
        self.canvas_selected = Some(ix);
        self.canvas_rotation_mode = Some(ix);
        self.canvas_drag = None;
        self.canvas_rotate = None;
        cx.notify();
    }

    pub(super) fn rotate_canvas_to(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(rotate) = &self.canvas_rotate else {
            return;
        };
        let current_deg = self.canvas_screen_angle(position, rotate.centre_mm);
        let snap = self.canvas_snap_object
            || self.canvas_snap_guide
            || self.canvas_snap_page
            || self.canvas_grid_visible;
        let deg = canvas_rotation_for_pointer(
            rotate.orig_deg,
            rotate.start_screen_deg,
            current_deg,
            snap,
        );
        let ix = rotate.ix;
        if let Some(element) = self.canvas_elements.get_mut(ix) {
            rotate_about_selection(element, source_value(&self.canvas_values, element), deg);
        }
        cx.notify();
    }

    pub(super) fn end_canvas_rotate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.canvas_rotate.take().is_some() {
            self.refresh_canvas_preview();
            self.sync_canvas_inputs(window, cx);
            cx.notify();
        }
    }

    fn canvas_viewport_size(&self) -> (f64, f64) {
        match &*self.canvas_viewport_bounds.borrow() {
            Some(bounds) => (f64::from(bounds.size.width), f64::from(bounds.size.height)),
            None => (1200.0, CANVAS_VIEWPORT_H),
        }
    }

    fn canvas_fit_width(&self) -> f64 {
        (self.canvas_viewport_size().0 - CANVAS_FIT_PAD).max(200.0)
    }

    fn set_canvas_tool(&mut self, tool: CanvasTool, cx: &mut Context<Self>) {
        self.canvas_tool = tool;
        cx.notify();
    }

    pub(super) fn deselect_canvas(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.canvas_rotation_mode = None;
        self.canvas_rotate = None;
        self.canvas_snap_x = None;
        self.canvas_snap_y = None;
        self.canvas_extra_selection.clear();
        if self.canvas_selected.take().is_some() {
            self.sync_canvas_inputs(window, cx);
            cx.notify();
        }
    }

    pub(super) fn begin_canvas_pan(
        &mut self,
        position: Point<Pixels>,
        button: MouseButton,
        cx: &mut Context<Self>,
    ) {
        self.canvas_pan_drag = Some((button, position, self.canvas_pan_x, self.canvas_pan_y));
        cx.notify();
    }

    pub(super) fn pan_canvas_to(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let Some((_, start, pan_x, pan_y)) = self.canvas_pan_drag else {
            return;
        };
        self.canvas_pan_x = pan_x + f64::from(position.x - start.x);
        self.canvas_pan_y = pan_y + f64::from(position.y - start.y);
        cx.notify();
    }

    fn pan_canvas_by(&mut self, delta_x: f64, delta_y: f64, cx: &mut Context<Self>) {
        if delta_x == 0. && delta_y == 0. {
            return;
        }
        self.canvas_pan_x += delta_x;
        self.canvas_pan_y += delta_y;
        cx.notify();
    }

    pub(super) fn end_canvas_pan(&mut self, button: MouseButton, cx: &mut Context<Self>) {
        if self.canvas_pan_drag.is_some_and(|drag| drag.0 == button) {
            self.canvas_pan_drag = None;
            cx.notify();
        }
    }

    fn set_canvas_zoom(&mut self, zoom: f64, cx: &mut Context<Self>) {
        self.canvas_zoom = zoom.clamp(0.1, 8.0);
        cx.notify();
    }

    fn zoom_canvas_by(&mut self, factor: f64, cx: &mut Context<Self>) {
        let zoom = self.canvas_zoom * factor;
        self.set_canvas_zoom(zoom, cx);
    }

    fn canvas_zoom_at(&mut self, position: Point<Pixels>, factor: f64, cx: &mut Context<Self>) {
        let (vw, vh) = self.canvas_viewport_size();
        let (ox, oy) = match &*self.canvas_viewport_bounds.borrow() {
            Some(bounds) => (f64::from(bounds.origin.x), f64::from(bounds.origin.y)),
            None => (0.0, 0.0),
        };
        let fit_w = self.canvas_fit_width();
        let old_w = fit_w * self.canvas_zoom;
        let old_h = old_w * 20.0 / 225.0;
        let old_left = (vw - old_w) / 2.0 + self.canvas_pan_x;
        let old_top = (vh - old_h) / 2.0 + self.canvas_pan_y;
        let px = f64::from(position.x) - ox;
        let py = f64::from(position.y) - oy;
        let fx = if old_w > 0.0 {
            (px - old_left) / old_w
        } else {
            0.5
        };
        let fy = if old_h > 0.0 {
            (py - old_top) / old_h
        } else {
            0.5
        };
        let new_zoom = (self.canvas_zoom * factor).clamp(0.1, 8.0);
        let new_w = fit_w * new_zoom;
        let new_h = new_w * 20.0 / 225.0;
        self.canvas_pan_x = px - fx * new_w - (vw - new_w) / 2.0;
        self.canvas_pan_y = py - fy * new_h - (vh - new_h) / 2.0;
        self.canvas_zoom = new_zoom;
        cx.notify();
    }

    fn fit_canvas_view(&mut self, cx: &mut Context<Self>) {
        self.canvas_zoom = 1.0;
        self.canvas_pan_x = 0.0;
        self.canvas_pan_y = 0.0;
        cx.notify();
    }

    fn actual_canvas_view(&mut self, cx: &mut Context<Self>) {
        self.canvas_zoom = (CANVAS_ACTUAL_WIDTH_PX / self.canvas_fit_width()).clamp(0.1, 8.0);
        self.canvas_pan_x = 0.0;
        self.canvas_pan_y = 0.0;
        cx.notify();
    }

    fn open_canvas_context(
        &mut self,
        element: Option<usize>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(ix) = element {
            self.select_canvas_element(ix, window, cx);
        }
        let (ox, oy, ew, eh) = match &*self.canvas_editor_bounds.borrow() {
            Some(bounds) => (
                f64::from(bounds.origin.x),
                f64::from(bounds.origin.y),
                f64::from(bounds.size.width),
                f64::from(bounds.size.height),
            ),
            None => (0.0, 0.0, 1200.0, 800.0),
        };
        let x = (f64::from(position.x) - ox).clamp(0.0, (ew - 196.0).max(0.0)) as f32;
        let menu_h = if element.is_some() { 378.0 } else { 190.0 };
        let y = (f64::from(position.y) - oy).clamp(0.0, (eh - menu_h).max(0.0)) as f32;
        let mm = self.canvas_pointer_mm(position);
        self.canvas_context = Some(CanvasContext { x, y, element, mm });
        cx.notify();
    }

    fn close_canvas_context(&mut self, cx: &mut Context<Self>) {
        if self.canvas_context.take().is_some() {
            cx.notify();
        }
    }

    fn move_canvas_element(&mut self, ix: usize, forward: bool, cx: &mut Context<Self>) {
        if self.canvas_locked() {
            return;
        }
        let target = if forward {
            ix + 1
        } else {
            ix.checked_sub(1).unwrap_or(usize::MAX)
        };
        if target >= self.canvas_elements.len() {
            return;
        }
        self.canvas_checkpoint();
        self.canvas_elements.swap(ix, target);
        self.canvas_rotation_mode = None;
        self.canvas_rotate = None;
        self.canvas_extra_selection.clear();
        self.canvas_selected = Some(target);
        self.refresh_canvas_preview();
        cx.notify();
    }

    fn send_canvas_element_to(&mut self, ix: usize, front: bool, cx: &mut Context<Self>) {
        if self.canvas_locked() || ix >= self.canvas_elements.len() {
            return;
        }
        self.canvas_checkpoint();
        let element = self.canvas_elements.remove(ix);
        self.canvas_rotation_mode = None;
        self.canvas_rotate = None;
        self.canvas_extra_selection.clear();
        if front {
            self.canvas_elements.push(element);
            self.canvas_selected = Some(self.canvas_elements.len() - 1);
        } else {
            self.canvas_elements.insert(0, element);
            self.canvas_selected = Some(0);
        }
        self.refresh_canvas_preview();
        cx.notify();
    }

    fn duplicate_canvas_element(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.canvas_locked()
            || ix >= self.canvas_elements.len()
            || self.canvas_elements.len() >= 20
        {
            return;
        }
        self.canvas_checkpoint();
        let mut copy = self.canvas_elements[ix].clone();
        let mut id = format!("el-dup-{ix}");
        while self.canvas_elements.iter().any(|e| e.id == id) {
            id.push('x');
        }
        copy.id = id;
        copy.x_mm = (copy.x_mm + 3.0).clamp(-225.0, 450.0);
        copy.y_mm = (copy.y_mm + 2.0).clamp(-20.0, 40.0);
        self.canvas_elements.insert(ix + 1, copy);
        self.canvas_rotation_mode = None;
        self.canvas_rotate = None;
        self.canvas_extra_selection.clear();
        self.canvas_selected = Some(ix + 1);
        self.refresh_canvas_preview();
        self.sync_canvas_inputs(window, cx);
        cx.notify();
    }

    /// Snapshot the elements and guides before a mutation (capacity 50).
    pub(super) fn canvas_checkpoint(&mut self) {
        self.canvas_undo.push((
            self.canvas_elements.clone(),
            self.canvas_guides.clone(),
            self.canvas_selected,
        ));
        if self.canvas_undo.len() > 50 {
            self.canvas_undo.remove(0);
        }
        self.canvas_redo.clear();
    }

    fn canvas_restore(
        &mut self,
        state: (Vec<ElementDto>, Vec<GuideDto>, Option<usize>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.canvas_elements = state.0;
        self.canvas_guides = state.1;
        self.canvas_rotation_mode = None;
        self.canvas_rotate = None;
        self.canvas_drag = None;
        self.canvas_guide_drag = None;
        self.canvas_guide_draft = None;
        self.canvas_snap_x = None;
        self.canvas_snap_y = None;
        self.canvas_extra_selection.clear();
        self.canvas_selected = state.2.filter(|ix| *ix < self.canvas_elements.len());
        self.canvas_color_undo_done = false;
        self.refresh_canvas_preview();
        self.sync_canvas_inputs(window, cx);
        cx.notify();
    }

    pub(super) fn canvas_undo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(state) = self.canvas_undo.pop() else {
            return;
        };
        self.canvas_redo.push((
            self.canvas_elements.clone(),
            self.canvas_guides.clone(),
            self.canvas_selected,
        ));
        self.canvas_restore(state, window, cx);
    }

    pub(super) fn canvas_redo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(state) = self.canvas_redo.pop() else {
            return;
        };
        self.canvas_undo.push((
            self.canvas_elements.clone(),
            self.canvas_guides.clone(),
            self.canvas_selected,
        ));
        self.canvas_restore(state, window, cx);
    }

    fn toggle_canvas_color_popover(&mut self, cx: &mut Context<Self>) {
        self.canvas_color_open = !self.canvas_color_open;
        if self.canvas_color_open {
            self.canvas_color_undo_done = false;
        }
        cx.notify();
    }

    fn set_canvas_eyedropper(&mut self, on: bool, cx: &mut Context<Self>) {
        if on
            && (self.canvas_locked()
                || self.canvas_selected.is_none()
                || self.canvas_preview.is_none())
        {
            return;
        }
        self.canvas_eyedropper = on;
        if on {
            self.canvas_color_open = false;
        }
        cx.notify();
    }

    /// Sample the shown preview at a window point and apply it to the
    /// selected objects. Returns whether a colour was applied.
    pub(super) fn canvas_sample_at(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.canvas_eyedropper || self.canvas_locked() {
            return false;
        }
        let Some(mm) = self.canvas_pointer_mm(position) else {
            return false;
        };
        let Some(image) = self.canvas_preview.clone() else {
            return false;
        };
        let Some(color) = canvas_sample_png(&image.bytes, mm) else {
            return false;
        };
        if self.canvas_selected.is_none() {
            return false;
        }
        self.canvas_color_undo_done = false;
        self.apply_canvas_cmyk(color, cx);
        self.canvas_eyedropper = false;
        let state = self.canvas_color_state.clone();
        let hsla = tools::swatch(color);
        state.update(cx, |state, cx| state.set_value(hsla, window, cx));
        cx.notify();
        true
    }

    fn canvas_guides_enabled(&self) -> bool {
        self.canvas_tool == CanvasTool::Select
            && !self.canvas_space_held
            && !self.canvas_locked()
            && !self.canvas_eyedropper
    }

    fn begin_canvas_guide_create(
        &mut self,
        vertical: bool,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        if !self.canvas_guides_enabled() {
            return;
        }
        let Some(mm) = self.canvas_pointer_mm(position) else {
            return;
        };
        let position_mm = canvas_round_mm(if vertical {
            mm.0.clamp(0.0, 225.0)
        } else {
            mm.1.clamp(0.0, 20.0)
        });
        self.canvas_guide_draft = Some(GuideDto {
            vertical,
            position_mm,
        });
        self.canvas_guide_drag = Some(CanvasGuideDrag::Creating { vertical });
        cx.notify();
    }

    fn begin_canvas_guide_move(
        &mut self,
        ix: usize,
        _position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        if !self.canvas_guides_enabled() || ix >= self.canvas_guides.len() {
            return;
        }
        self.canvas_guide_drag = Some(CanvasGuideDrag::Moving {
            ix,
            checkpointed: false,
        });
        cx.notify();
    }

    pub(super) fn drag_canvas_guide_to(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(drag) = &self.canvas_guide_drag else {
            return;
        };
        let Some(mm) = self.canvas_pointer_mm(position) else {
            return;
        };
        match drag {
            CanvasGuideDrag::Creating { vertical } => {
                let vertical = *vertical;
                self.canvas_guide_draft = Some(GuideDto {
                    vertical,
                    position_mm: canvas_round_mm(if vertical {
                        mm.0.clamp(0.0, 225.0)
                    } else {
                        mm.1.clamp(0.0, 20.0)
                    }),
                });
            }
            CanvasGuideDrag::Moving { ix, checkpointed } => {
                let ix = *ix;
                let vertical = self.canvas_guides[ix].vertical;
                let next = canvas_round_mm(if vertical {
                    mm.0.clamp(0.0, 225.0)
                } else {
                    mm.1.clamp(0.0, 20.0)
                });
                if self.canvas_guides[ix].position_mm != next {
                    if !*checkpointed {
                        self.canvas_checkpoint();
                        if let Some(CanvasGuideDrag::Moving { checkpointed, .. }) =
                            &mut self.canvas_guide_drag
                        {
                            *checkpointed = true;
                        }
                    }
                    self.canvas_guides[ix].position_mm = next;
                }
            }
        }
        cx.notify();
    }

    pub(super) fn end_canvas_guide_drag(
        &mut self,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let Some(drag) = self.canvas_guide_drag.take() else {
            return;
        };
        match drag {
            CanvasGuideDrag::Creating { .. } => {
                let inside = self
                    .canvas_pointer_mm(position)
                    .is_some_and(|(x, y)| (0.0..=225.0).contains(&x) && (0.0..=20.0).contains(&y));
                if inside {
                    if let Some(guide) = self.canvas_guide_draft.take() {
                        self.canvas_checkpoint();
                        self.canvas_guides.push(guide);
                    }
                } else {
                    self.canvas_guide_draft = None;
                }
            }
            CanvasGuideDrag::Moving { ix, checkpointed } => {
                let inside = self
                    .canvas_pointer_mm(position)
                    .is_some_and(|(x, y)| (0.0..=225.0).contains(&x) && (0.0..=20.0).contains(&y));
                if !inside && ix < self.canvas_guides.len() {
                    if !checkpointed {
                        self.canvas_checkpoint();
                    }
                    self.canvas_guides.remove(ix);
                }
            }
        }
        cx.notify();
    }

    pub(super) fn delete_canvas_guide(&mut self, ix: usize, cx: &mut Context<Self>) {
        if self.canvas_locked() || self.canvas_eyedropper || ix >= self.canvas_guides.len() {
            return;
        }
        self.canvas_checkpoint();
        self.canvas_guides.remove(ix);
        self.canvas_guide_drag = None;
        cx.notify();
    }

    fn canvas_input_focused(&self, window: &mut Window, cx: &App) -> bool {
        let Some(focused) = window.focused(cx) else {
            return false;
        };
        let inputs = [
            self.canvas_x_input.focus_handle(cx),
            self.canvas_y_input.focus_handle(cx),
            self.canvas_w_input.focus_handle(cx),
            self.canvas_size_input.focus_handle(cx),
            self.canvas_rotation_input.focus_handle(cx),
            self.data_column_name_input.focus_handle(cx),
            self.data_prefix_input.focus_handle(cx),
            self.data_length_input.focus_handle(cx),
            self.data_digits_input.focus_handle(cx),
            self.data_start_input.focus_handle(cx),
            self.data_value_input.focus_handle(cx),
            self.nav_search_input.focus_handle(cx),
            self.reprint_sheet_input.focus_handle(cx),
            self.wristband_name_input.focus_handle(cx),
            self.wristband_category_input.focus_handle(cx),
            self.wristband_material_input.focus_handle(cx),
            self.wristband_quantity_input.focus_handle(cx),
            self.project_name_input.focus_handle(cx),
            self.project_organizer_input.focus_handle(cx),
        ];
        inputs.contains(&focused)
            || self.project_description_input.read(cx).focus_handle(cx) == focused
            || self.wristband_description_input.read(cx).focus_handle(cx) == focused
            || self
                .canvas_color_state
                .read(cx)
                .hex_input()
                .focus_handle(cx)
                == focused
    }

    fn nudge_canvas_selection(
        &mut self,
        dx: f64,
        dy: f64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.canvas_locked() {
            return;
        }
        let Some(ix) = self.canvas_selected else {
            return;
        };
        if ix >= self.canvas_elements.len() {
            return;
        }
        let indices = self.canvas_selection_indices();
        self.canvas_checkpoint();
        for &i in &indices {
            if let Some(element) = self.canvas_elements.get_mut(i) {
                element.x_mm = canvas_round_mm((element.x_mm + dx).clamp(-225.0, 450.0));
                element.y_mm = canvas_round_mm((element.y_mm + dy).clamp(-20.0, 40.0));
            }
        }
        self.refresh_canvas_preview();
        self.sync_canvas_inputs(window, cx);
        cx.notify();
    }

    /// Canvas keybinds on a raw keystroke. Returns whether the stroke was
    /// handled, so the interceptor can stop it reaching other controls.
    /// Works only on the Canvas step with a wristband open and focus
    /// outside every text input; Escape exits the active mode first.
    pub(super) fn canvas_keystroke(
        &mut self,
        keystroke: &gpui_kit::Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.wizard_step != WizardStep::Canvas
            || self.open_wristband.is_none()
            || window.has_active_dialog(cx)
        {
            return false;
        }
        let key = keystroke.key.to_ascii_lowercase();
        let ctrl = keystroke.modifiers.control || keystroke.modifiers.platform;
        // Any other Canvas keystroke ends a temporary Space pan. GPUI has no
        // application-level keyup observer: keyup follows the focused
        // element path, so a release missed after a focus move is recovered
        // here and by the editor focus-out/window-activation subscriptions.
        if key != "space" {
            self.clear_canvas_space_held(cx);
        }
        if key == "escape" {
            if self.canvas_eyedropper {
                self.canvas_eyedropper = false;
                cx.notify();
                return true;
            }
            if self.canvas_color_open {
                self.canvas_color_open = false;
                cx.notify();
                return true;
            }
            if self.canvas_context.is_some() {
                self.close_canvas_context(cx);
                return true;
            }
            if self.canvas_rotation_mode.take().is_some() {
                self.end_canvas_rotate(window, cx);
                cx.notify();
                return true;
            }
            return false;
        }
        if self.canvas_input_focused(window, cx) {
            return false;
        }
        if key == "space" && !ctrl {
            if !self.canvas_space_held {
                // Key-up follows focus. The global key-down interceptor can
                // start a pan while focus is still on a wizard or panel button.
                window.focus(&self.canvas_focus, cx);
                self.canvas_space_held = true;
                cx.notify();
            }
            return true;
        }
        match key.as_str() {
            "v" if !ctrl => {
                self.set_canvas_tool(CanvasTool::Select, cx);
                true
            }
            "h" if !ctrl => {
                self.set_canvas_tool(CanvasTool::Hand, cx);
                true
            }
            "up" | "down" | "left" | "right" if !ctrl => {
                let step = if keystroke.modifiers.shift { 10.0 } else { 1.0 };
                let (dx, dy) = match key.as_str() {
                    "up" => (0.0, -step),
                    "down" => (0.0, step),
                    "left" => (-step, 0.0),
                    _ => (step, 0.0),
                };
                self.nudge_canvas_selection(dx, dy, window, cx);
                true
            }
            "delete" | "backspace" if !ctrl => {
                self.delete_canvas_element(window, cx);
                true
            }
            "d" if ctrl => {
                if let Some(ix) = self.canvas_selected {
                    self.duplicate_canvas_element(ix, window, cx);
                }
                true
            }
            "c" if ctrl => {
                self.copy_canvas_element(cx);
                true
            }
            "x" if ctrl => {
                self.cut_canvas_element(window, cx);
                true
            }
            "v" if ctrl => {
                self.paste_canvas_element(window, cx);
                true
            }
            "b" if ctrl => {
                if let Some(face) = self.selected_text_face() {
                    let bold = !face.is_bold();
                    self.apply_canvas_bold(bold, cx);
                }
                true
            }
            "i" if ctrl => {
                if let Some(face) = self.selected_text_face() {
                    let italic = !face.is_italic();
                    self.apply_canvas_italic(italic, cx);
                }
                true
            }
            "u" if ctrl => {
                let underline = !matches!(
                    self.canvas_selected
                        .and_then(|ix| self.canvas_elements.get(ix))
                        .map(|element| &element.kind),
                    Some(ElementKindDto::Text {
                        underline: true,
                        ..
                    })
                );
                self.apply_canvas_underline(underline, cx);
                true
            }
            "z" if ctrl => {
                if keystroke.modifiers.shift {
                    self.canvas_redo(window, cx);
                } else {
                    self.canvas_undo(window, cx);
                }
                true
            }
            "y" if ctrl => {
                self.canvas_redo(window, cx);
                true
            }
            "=" | "+" if ctrl => {
                self.zoom_canvas_by(1.25, cx);
                true
            }
            "-" | "_" if ctrl => {
                self.zoom_canvas_by(1.0 / 1.25, cx);
                true
            }
            "0" if ctrl => {
                self.fit_canvas_view(cx);
                true
            }
            _ => false,
        }
    }

    pub(super) fn canvas_key_up(
        &mut self,
        event: &KeyUpEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.keystroke.key.eq_ignore_ascii_case("space") {
            self.clear_canvas_space_held(cx);
        }
    }

    pub(super) fn clear_canvas_space_held(&mut self, cx: &mut Context<Self>) {
        if self.canvas_space_held {
            self.canvas_space_held = false;
            if self.canvas_tool != CanvasTool::Hand {
                self.end_canvas_pan(MouseButton::Left, cx);
            }
            cx.notify();
        }
    }

    pub(super) fn render_canvas_panel(&self, cx: &App, shell: &Entity<Shell>) -> impl IntoElement {
        let fg = cx.theme().foreground;
        let locked = self.canvas_locked();
        let selected_element = self.canvas_selected.and_then(|ix| {
            self.canvas_elements
                .get(ix)
                .map(|element| (ix, element.clone()))
        });
        let field = |label: SharedString, input: &Entity<InputState>| {
            div()
                .flex()
                .flex_col()
                .gap_1p5()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(fg)
                        .child(label),
                )
                .child(Input::new(input).disabled(locked))
        };
        let title = |panel: gpui_kit::Div, text: SharedString| {
            panel.child(
                div()
                    .id("canvas-panel-title")
                    .test_support()
                    .font_family(crate::theme::display_font())
                    .text_size(rems(1.125))
                    .line_height(rems(1.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(fg)
                    .child(text),
            )
        };
        let shell_inner = shell.clone();
        let body =
            if let Some((ix, element)) = &selected_element {
                let column_shell = shell_inner.clone();
                let columns: Vec<String> = self
                    .detail_data
                    .as_ref()
                    .map(|data| {
                        data.columns
                            .iter()
                            .map(|column| column.name.clone())
                            .collect()
                    })
                    .unwrap_or_default();
                let has_columns = !columns.is_empty();
                let current_column = element.column.clone();
                let column_button = Button::new("canvas-column-select")
                    .when_some(
                        self.page_focus
                            .as_ref()
                            .filter(|focus| focus.id == "canvas-column-select"),
                        |button, focus| button.track_focus(&focus.handle),
                    )
                    .outline()
                    .w_full()
                    .when(!locked && has_columns, |button| button.cursor_pointer())
                    .label(SharedString::from(element.column.clone()))
                    .dropdown_caret(true)
                    .disabled(locked || !has_columns)
                    .dropdown_menu(move |menu, _, _| {
                        let mut menu = menu;
                        for name in &columns {
                            let item_shell = column_shell.clone();
                            let value = name.clone();
                            menu = menu.item(
                                pointer_checked_menu_item(
                                    SharedString::from(name.clone()),
                                    name.eq_ignore_ascii_case(&current_column),
                                    true,
                                )
                                .on_click(move |_, _, cx| {
                                    item_shell.update(cx, |this, cx| {
                                        this.set_canvas_column(value.clone(), cx)
                                    });
                                }),
                            );
                        }
                        menu
                    });
                let delete_shell = shell_inner.clone();
                let kind_label = control_label(match element.kind {
                    ElementKindDto::Qr { .. } => "print.qr",
                    ElementKindDto::Text { .. } => "print.text",
                });
                let heading = i18n::translate(
                    Lang::En,
                    "print.canvasItem",
                    &[
                        ("index", i18n::P::N((*ix + 1) as f64)),
                        ("column", i18n::P::S(&element.column)),
                        ("kind", i18n::P::S(kind_label.as_ref())),
                    ],
                );
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .w_full()
                    .child(title(div(), heading.into()))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .w_full()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(fg)
                                    .child(control_label("canvas.sourceColumn")),
                            )
                            .child(column_button),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_3()
                            .child(field(control_label("canvas.offsetX"), &self.canvas_x_input))
                            .child(field(control_label("canvas.offsetY"), &self.canvas_y_input)),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_3()
                            .child(field(control_label("canvas.width"), &self.canvas_w_input))
                            .child(field(
                                control_label("canvas.rotation"),
                                &self.canvas_rotation_input,
                            )),
                    )
                    .child(self.canvas_tools(cx, shell))
                    .child(
                        Button::new("canvas-delete-element")
                            .danger()
                            .outline()
                            .w_full()
                            .when(!locked, |this| this.cursor_pointer())
                            .label(control_label("projects.table.delete"))
                            .disabled(locked)
                            .on_click(move |_, window, cx| {
                                delete_shell
                                    .update(cx, |this, cx| this.delete_canvas_element(window, cx));
                            }),
                    )
                    .when(!self.canvas_problems.is_empty(), |this| {
                        this.child(div().flex().flex_col().gap_0p5().children(
                            self.canvas_problems.iter().take(3).map(|problem| {
                                div().text_sm().text_color(cx.theme().danger).child(
                                    SharedString::from(i18n::translate_message(problem, Lang::En)),
                                )
                            }),
                        ))
                    })
            } else {
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .w_full()
                    .child(title(div(), control_label("canvas.add")))
                    .child(add::inspector(
                        shell,
                        locked || self.canvas_elements.len() >= 20,
                    ))
            };

        div().flex_1().min_h_0().flex().flex_col().child(
            div()
                .id("canvas-panel-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(div().flex().flex_col().gap_4().p_4().w_full().child(body)),
        )
    }
}
