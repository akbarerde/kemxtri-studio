use super::*;

pub(super) fn kind_label(kind: ArtworkKindDto) -> &'static str {
    match kind {
        ArtworkKindDto::Pdf => "PDF",
        ArtworkKindDto::Png => "PNG",
        ArtworkKindDto::Jpeg => "JPEG",
    }
}

pub(super) fn dimensions(
    width_px: Option<u32>,
    height_px: Option<u32>,
    width_mm: Option<f64>,
    height_mm: Option<f64>,
) -> String {
    if let (Some(w), Some(h)) = (width_px, height_px) {
        format!(
            "{} × {} px",
            i18n::count_format(Lang::En, f64::from(w)),
            i18n::count_format(Lang::En, f64::from(h))
        )
    } else if let (Some(w), Some(h)) = (width_mm, height_mm) {
        format!(
            "{} × {} mm",
            i18n::format_fixed(Lang::En, w, 1),
            i18n::format_fixed(Lang::En, h, 1)
        )
    } else {
        "-".to_owned()
    }
}

pub(super) fn file_button(locked: bool, shell: &Entity<Shell>) -> Button {
    let shell = shell.clone();
    Button::new("wristband-artwork-choose-zone")
        .outline()
        .small()
        .icon(CatalogIcon::FileUp)
        .label(control_label("projects.detail.chooseFile"))
        .disabled(locked)
        .on_click(move |_, _, cx| {
            shell.update(cx, |s, cx| {
                s.choose_wristband_file(WristbandFile::Artwork, cx)
            })
        })
}

pub(super) fn review(
    pending: &PendingArtwork,
    selected: ArtworkFitDto,
    cx: &App,
    shell: &Entity<Shell>,
) -> impl IntoElement {
    let apply = shell.clone();
    let cancel = shell.clone();
    let change_fit = shell.clone();
    let options = [
        (ArtworkFitDto::Exact, "projects.detail.fitExact"),
        (ArtworkFitDto::Fill, "projects.detail.fitFill"),
        (ArtworkFitDto::Fit, "projects.detail.fitFit"),
    ];
    let fits = ToggleGroup::new("wristband-fit")
        .outline()
        .single()
        .segmented()
        .small()
        .w_full()
        .children(options.iter().enumerate().map(|(ix, &(fit, label))| {
            Toggle::new(("wristband-fit-option", ix))
                .flex_1()
                .label(control_label(label))
                .checked(fit == selected)
                .disabled(pending.info.exact != (fit == ArtworkFitDto::Exact))
        }))
        .on_click(move |states, _, cx| {
            if let Some(ix) = states.iter().position(|on| *on) {
                change_fit.update(cx, |s, cx| s.set_pending_fit(options[ix].0, cx));
            }
        });
    let info = &pending.info;
    div()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child(info.file_name.clone()),
        )
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(format!(
                    "{} · {}",
                    kind_label(info.kind),
                    dimensions(info.width_px, info.height_px, info.width_mm, info.height_mm)
                )),
        )
        .child(fits)
        .child(
            div()
                .flex()
                .justify_end()
                .gap_2()
                .child(
                    Button::new("wristband-artwork-cancel")
                        .outline()
                        .small()
                        .label(control_label("common.cancel"))
                        .on_click(move |_, _, cx| cancel.update(cx, Shell::cancel_pending_artwork)),
                )
                .child(
                    Button::new("wristband-artwork-import")
                        .primary()
                        .small()
                        .label(control_label("gpui.artwork.import"))
                        .on_click(move |_, _, cx| apply.update(cx, Shell::confirm_import_artwork)),
                ),
        )
}

fn preview_frame(content: impl IntoElement, cx: &App) -> impl IntoElement {
    div()
        .w_full()
        .h(px(160.))
        .rounded(cx.theme().radius)
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().secondary)
        .flex()
        .items_center()
        .justify_center()
        .p_4()
        .child(
            div()
                .w_full()
                .max_w(px(900.))
                .h(px(80.))
                .rounded(px(4.))
                .border_1()
                .border_color(cx.theme().border)
                .bg(gpui_kit::rgb(0xffffff))
                .shadow_md()
                .overflow_hidden()
                .flex()
                .items_center()
                .justify_center()
                .child(content),
        )
}

pub(super) fn render(view: &PageView, cx: &App, shell: &Entity<Shell>) -> impl IntoElement {
    let border = cx.theme().border;
    let muted = cx.theme().muted_foreground;
    let fg = cx.theme().foreground;
    let ink: Hsla = gpui_kit::rgb(0x18181b).into();
    let choose_shell = shell.clone();
    let remove_shell = shell.clone();
    let drop_shell = shell.clone();

    let body = if let Some(pending) = view.pending_artwork {
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .w_full()
            .child(preview_frame(
                match &pending.image {
                    Some(image) => img(ImageSource::Image(image.clone()))
                        .w_full()
                        .h_full()
                        .object_fit(match view.pending_fit {
                            ArtworkFitDto::Exact => ObjectFit::Fill,
                            ArtworkFitDto::Fill => ObjectFit::Cover,
                            ArtworkFitDto::Fit => ObjectFit::Contain,
                        })
                        .into_any_element(),
                    None => div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(ink)
                        .child(pending.info.file_name.clone())
                        .into_any_element(),
                },
                cx,
            ))
            .child(review(pending, view.pending_fit, cx, shell))
    } else if let Some(artwork) = view.detail_artwork {
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .w_full()
            .when_some(view.canvas_preview, |body, image| {
                body.child(preview_frame(
                    img(ImageSource::Image(image.clone()))
                        .w_full()
                        .h_full()
                        .object_fit(ObjectFit::Fill),
                    cx,
                ))
            })
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(fg)
                    .child(SharedString::from(artwork.file_name.clone())),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(SharedString::from(format!(
                        "{} · {} · {} B",
                        kind_label(artwork.kind),
                        dimensions(
                            artwork.width_px,
                            artwork.height_px,
                            artwork.width_mm,
                            artwork.height_mm,
                        ),
                        i18n::count_format(Lang::En, f64::from(artwork.byte_size))
                    ))),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        Button::new("wristband-artwork-change")
                            .disabled(view.canvas_locked)
                            .outline()
                            .small()
                            .h(px(28.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .icon(CatalogIcon::FileUp)
                            .label(control_label("projects.detail.changeFile"))
                            .on_click(move |_, _, cx| {
                                choose_shell.update(cx, |this, cx| {
                                    this.choose_wristband_file(WristbandFile::Artwork, cx)
                                });
                            }),
                    )
                    .child(
                        Button::new("wristband-artwork-remove")
                            .disabled(view.canvas_locked)
                            .danger()
                            .outline()
                            .small()
                            .h(px(28.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .icon(CatalogIcon::Trash)
                            .label(control_label("projects.detail.removeArtwork"))
                            .on_click(move |_, _, cx| {
                                remove_shell.update(cx, |this, cx| this.remove_artwork(cx));
                            }),
                    ),
            )
    } else {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(8.))
            .w_full()
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(border)
            .bg(cx.theme().secondary)
            .py(px(48.))
            .child(
                Icon::new(CatalogIcon::ImagePlus)
                    .size(px(28.))
                    .text_color(muted),
            )
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(fg)
                    .child(control_label("projects.detail.dropArtwork")),
            )
            .child(file_button(view.canvas_locked, shell))
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(control_label("projects.detail.artworkFormats")),
            )
    };

    div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .w_full()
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
                    .text_xs()
                    .text_color(cx.theme().danger)
                    .child(error.to_owned()),
            )
        })
        .child(body)
}

impl Shell {
    pub(super) fn handle_artwork_path(&mut self, path: String, cx: &mut Context<Self>) {
        match self.service.inspect_artwork(&path) {
            Ok(info) => {
                self.pending_fit = if info.exact {
                    ArtworkFitDto::Exact
                } else {
                    ArtworkFitDto::Fill
                };
                let image = match info.kind {
                    ArtworkKindDto::Pdf => None,
                    ArtworkKindDto::Png => std::fs::read(&path)
                        .ok()
                        .map(|bytes| Arc::new(Image::from_bytes(ImageFormat::Png, bytes))),
                    ArtworkKindDto::Jpeg => std::fs::read(&path)
                        .ok()
                        .map(|bytes| Arc::new(Image::from_bytes(ImageFormat::Jpeg, bytes))),
                };
                self.pending_artwork = Some(PendingArtwork { path, info, image });
                self.artwork_error = None;
            }
            Err(error) => {
                self.pending_artwork = None;
                self.artwork_error = Some(i18n::translate_error(&error, Lang::En));
            }
        }
        cx.notify();
    }

    fn set_pending_fit(&mut self, fit: ArtworkFitDto, cx: &mut Context<Self>) {
        self.pending_fit = fit;
        cx.notify();
    }

    pub(super) fn confirm_import_artwork(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.open_wristband.clone() else {
            return;
        };
        let Some(pending) = self.pending_artwork.as_ref() else {
            return;
        };
        let fit = if pending.info.exact {
            None
        } else {
            Some(self.pending_fit)
        };
        match self.service.import_artwork(&id, &pending.path, fit) {
            Ok(artwork) => {
                self.detail_artwork = Some(artwork);
                self.pending_artwork = None;
                self.artwork_error = None;
                self.refresh_canvas_preview();
            }
            Err(error) => self.artwork_error = Some(i18n::translate_error(&error, Lang::En)),
        }
        cx.notify();
    }

    fn cancel_pending_artwork(&mut self, cx: &mut Context<Self>) {
        self.pending_artwork = None;
        self.artwork_error = None;
        cx.notify();
    }

    pub(super) fn remove_artwork(&mut self, cx: &mut Context<Self>) {
        let Some(id) = &self.open_wristband else {
            return;
        };
        match self.service.remove_artwork(id) {
            Ok(()) => {
                self.detail_artwork = None;
                self.artwork_error = None;
                self.refresh_canvas_preview();
            }
            Err(error) => self.artwork_error = Some(i18n::translate_error(&error, Lang::En)),
        }
        cx.notify();
    }

    pub(super) fn set_imported_fit(&mut self, fit: ArtworkFitDto, cx: &mut Context<Self>) {
        if self.detail_artwork.as_ref().map(|artwork| artwork.fit) == Some(fit) {
            return;
        }
        let Some(id) = self.open_wristband.clone() else {
            return;
        };
        match self.service.set_artwork_fit(&id, fit) {
            Ok(artwork) => {
                self.detail_artwork = Some(artwork);
                self.refresh_canvas_preview();
            }
            Err(error) => {
                self.canvas_error = Some(i18n::translate_error(&error, Lang::En));
            }
        }
        cx.notify();
    }
}
