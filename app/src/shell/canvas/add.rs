use super::*;
use gpui_kit::component::dialog::{Cancel, DialogEntrance, DialogFooter};

pub(super) const PRESETS: [(PresetDto, &str, &str); 3] = [
    (PresetDto::QrPanel, "canvas.qrCode", "qr"),
    (PresetDto::NumberPanel, "data.format.sequential", "sequence"),
    (PresetDto::StaticText, "data.format.static", "static"),
];

pub(super) fn toolbar(shell: &Entity<Shell>, disabled: bool) -> impl IntoElement + use<> {
    let shell = shell.clone();
    Button::new("canvas-add-element")
        .ghost()
        .when(!disabled, |button| button.cursor_pointer())
        .icon(CatalogIcon::Plus)
        .accessibility_label(control_label("canvas.add"))
        .tooltip(control_label("canvas.add"))
        .disabled(disabled)
        .dropdown_menu(move |mut menu, _, _| {
            for (preset, key, _) in PRESETS {
                let shell = shell.clone();
                menu = menu.item(pointer_menu_item(control_label(key)).on_click(
                    move |_, window, cx| {
                        shell.update(cx, |s, cx| s.choose_canvas_source(preset, None, window, cx));
                    },
                ));
            }
            menu
        })
}

pub(super) fn inspector(shell: &Entity<Shell>, disabled: bool) -> impl IntoElement + use<> {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .children(PRESETS.into_iter().map(|(preset, key, id)| {
            let shell = shell.clone();
            Button::new(SharedString::from(format!("canvas-add-{id}")))
                .outline()
                .w_full()
                .when(!disabled, |button| button.cursor_pointer())
                .label(control_label(key))
                .disabled(disabled)
                .on_click(move |_, window, cx| {
                    shell.update(cx, |s, cx| s.choose_canvas_source(preset, None, window, cx));
                })
        }))
}

// Imported columns carry no type metadata. Let the operator decide how to use them.
fn compatible(preset: PresetDto, kind: &ColumnKindDto) -> bool {
    matches!(
        (preset, kind),
        (_, ColumnKindDto::Imported)
            | (PresetDto::QrPanel, ColumnKindDto::Uid { .. })
            | (PresetDto::NumberPanel, ColumnKindDto::Sequential { .. })
            | (PresetDto::StaticText, ColumnKindDto::Static { .. })
    )
}

impl Shell {
    pub(super) fn choose_canvas_source(
        &mut self,
        preset: PresetDto,
        at: Option<(f64, f64)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let columns: Vec<_> = self
            .detail_data
            .iter()
            .flat_map(|data| &data.columns)
            .filter(|column| compatible(preset, &column.kind))
            .map(|column| column.name.clone())
            .collect();
        let format = control_label(match preset {
            PresetDto::QrPanel => "data.format.uid",
            PresetDto::NumberPanel => "data.format.sequential",
            PresetDto::StaticText => "data.format.static",
        });
        let shell = cx.entity();
        window.open_dialog(cx, move |dialog, window, cx| {
            dialog
                .entrance(DialogEntrance::Fade)
                .centered()
                .width(px(360.))
                .title(control_label("canvas.sourceColumn"))
                .when(columns.is_empty(), |dialog| {
                    dialog.child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(control_label_with("canvas.addNoColumn", "format", &format)),
                    )
                })
                .when(!columns.is_empty(), |dialog| {
                    dialog.child(
                        div()
                            .id("canvas-add-sources")
                            .flex()
                            .flex_col()
                            .gap_2()
                            .max_h(rems(16.))
                            .overflow_y_scroll()
                            .children(columns.iter().map(|name| {
                                let column = name.clone();
                                let shell = shell.clone();
                                Button::new(SharedString::from(format!("canvas-add-source-{name}")))
                                    .outline()
                                    .cursor_pointer()
                                    .w_full()
                                    .flex_shrink_0()
                                    .label(column.clone())
                                    .on_click(move |_, window, cx| {
                                        window.close_dialog(cx);
                                        shell.update(cx, |s, cx| {
                                            s.add_canvas_element_at_point(
                                                column.clone(),
                                                preset,
                                                at,
                                                window,
                                                cx,
                                            );
                                        });
                                    })
                            })),
                    )
                })
                .footer(DialogFooter::new().child(dialog_action_button(
                    Button::new("canvas-add-cancel").label(control_label("common.cancel")),
                    "canvas-add-cancel-focus",
                    Cancel,
                    window,
                    cx,
                )))
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sources_match_the_preset_or_are_untyped_imports() {
        let kinds = [
            ColumnKindDto::Uid {
                prefix: String::new(),
                length: 8,
            },
            ColumnKindDto::Sequential {
                prefix: String::new(),
                digits: 4,
                start: 1,
            },
            ColumnKindDto::Static {
                value: "Guest".into(),
            },
        ];
        for (index, (preset, _, _)) in PRESETS.into_iter().enumerate() {
            for (i, kind) in kinds.iter().enumerate() {
                assert_eq!(compatible(preset, kind), index == i);
            }
            assert!(compatible(preset, &ColumnKindDto::Imported));
        }
    }
}
