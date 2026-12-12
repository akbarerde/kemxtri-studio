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

pub(super) fn security_cut_control(
    current: SecurityCutDto,
    locked: bool,
    cx: &App,
    shell: &Entity<Shell>,
) -> impl IntoElement {
    let cut_shell = shell.clone();
    let cuts = [SecurityCutDto::Left, SecurityCutDto::Right];
    let labels = ["common.left", "common.right"];
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(cx.theme().foreground)
                .child(control_label("projects.detail.securityCut")),
        )
        .child(
            ToggleGroup::new("wristband-security-cut")
                .outline()
                .single()
                .segmented()
                .children((0..2).map(|ix| {
                    Toggle::new(("wristband-security-cut-option", ix))
                        .label(control_label(labels[ix]))
                        .checked(current == cuts[ix])
                        .disabled(locked)
                        .when(!locked, |toggle| toggle.cursor_pointer())
                }))
                .on_click(move |states, _, cx| {
                    if let Some(ix) = states.iter().position(|on| *on) {
                        let cut = cuts[ix];
                        cut_shell.update(cx, |s, cx| s.set_security_cut(cut, cx));
                    }
                }),
        )
}

fn fit_control(selected: ArtworkFitDto, locked: bool, shell: &Entity<Shell>) -> impl IntoElement {
    let shell = shell.clone();
    let options = [
        (ArtworkFitDto::Exact, "projects.detail.fitExact"),
        (ArtworkFitDto::Fill, "projects.detail.fitFill"),
        (ArtworkFitDto::Fit, "projects.detail.fitFit"),
    ];
    ToggleGroup::new("wristband-fit")
        .outline()
        .single()
        .segmented()
        .children(options.iter().enumerate().map(|(ix, &(fit, label))| {
            Toggle::new(("wristband-fit-option", ix))
                .label(control_label(label))
                .checked(fit == selected)
                .disabled(locked)
                .when(!locked, |toggle| toggle.cursor_pointer())
        }))
        .on_click(move |states, _, cx| {
            if let Some(ix) = states.iter().position(|on| *on) {
                shell.update(cx, |s, cx| s.set_artwork_fit(options[ix].0, cx));
            }
        })
}

pub(super) fn review(
    pending: &PendingArtwork,
    selected: ArtworkFitDto,
    security_cut: SecurityCutDto,
    locked: bool,
    cx: &App,
    shell: &Entity<Shell>,
) -> impl IntoElement {
    let apply = shell.clone();
    let cancel = shell.clone();
    let actions = div()
        .flex()
        .items_center()
        .gap_2()
        .child(
            Button::new("wristband-artwork-cancel")
                .cursor_pointer()
                .outline()
                .label(control_label("common.cancel"))
                .on_click(move |_, _, cx| cancel.update(cx, Shell::cancel_pending_artwork)),
        )
        .child(
            Button::new("wristband-artwork-save")
                .primary()
                .disabled(locked)
                .when(!locked, |button| button.cursor_pointer())
                .label(control_label("common.save"))
                .on_click(move |_, _, cx| apply.update(cx, Shell::confirm_import_artwork)),
        );
    let info = &pending.info;
    div()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(cx.theme().foreground)
                .child(info.file_name.clone()),
        )
        .child(
            div()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(format!(
                    "{} · {}",
                    kind_label(info.kind),
                    dimensions(info.width_px, info.height_px, info.width_mm, info.height_mm)
                )),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .w_full()
                .child(security_cut_control(security_cut, locked, cx, shell))
                .child(fit_control(selected, locked, shell))
                .child(div().flex_1())
                .child(actions),
        )
}

fn preview_strip(content: impl IntoElement, _cx: &App) -> impl IntoElement {
    let paper: Hsla = gpui_kit::rgb(0xffffff).into();
    div()
        .w_full()
        .aspect_ratio(225.0 / 20.0)
        .rounded(crate::theme::RADIUS)
        .bg(paper)
        .shadow_md()
        .overflow_hidden()
        .flex()
        .items_center()
        .justify_center()
        .child(content)
}

pub(super) fn render(view: &PageView, cx: &App, shell: &Entity<Shell>) -> impl IntoElement {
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
            .gap_3()
            .w_full()
            .child(preview_strip(
                match &pending.image {
                    Some(image) => img(ImageSource::Image(image.clone()))
                        .w_full()
                        .h_full()
                        .object_fit(ObjectFit::Fill)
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
            .child(review(
                pending,
                view.pending_fit,
                view.open_wristband
                    .map(|band| band.security_cut)
                    .unwrap_or(SecurityCutDto::Left),
                view.canvas_locked,
                cx,
                shell,
            ))
            .into_any_element()
    } else if let Some(artwork) = view.detail_artwork {
        div()
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .when_some(view.canvas_preview, |body, image| {
                body.child(preview_strip(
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
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(fg)
                    .child(SharedString::from(artwork.file_name.clone())),
            )
            .child(
                div()
                    .text_sm()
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
            .child({
                let locked = view.canvas_locked;
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .w_full()
                    .child(security_cut_control(
                        view.open_wristband
                            .map(|band| band.security_cut)
                            .unwrap_or(SecurityCutDto::Left),
                        locked,
                        cx,
                        shell,
                    ))
                    .child(fit_control(artwork.fit, locked, shell))
                    .child(div().flex_1())
                    .child(
                        Button::new("wristband-artwork-change")
                            .disabled(view.canvas_locked)
                            .outline()
                            .when(!view.canvas_locked, |button| button.cursor_pointer())
                            .label(control_label("projects.detail.replaceArtwork"))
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
                            .when(!view.canvas_locked, |button| button.cursor_pointer())
                            .label(control_label("common.delete"))
                            .on_click(move |_, _, cx| {
                                remove_shell.update(cx, |this, cx| this.remove_artwork(cx));
                            }),
                    )
            })
            .into_any_element()
    } else {
        let choose_shell = shell.clone();
        div()
            .id("wristband-artwork-dropzone")
            .test_support()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_3()
            .w_full()
            .flex_1()
            .min_h(rems(12.))
            .child(
                div()
                    .id("wristband-artwork-drop-icon")
                    .test_support()
                    .child(Icon::new(CatalogIcon::ImagePlus).large().text_color(muted)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .id("wristband-artwork-drop-title")
                            .test_support()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(fg)
                            .child(control_label("projects.detail.dropArtwork")),
                    )
                    .child(
                        div()
                            .id("wristband-artwork-drop-hint")
                            .test_support()
                            .text_sm()
                            .text_color(muted)
                            .child(control_label("projects.detail.artworkFormats")),
                    ),
            )
            .child(
                Button::new("wristband-artwork-choose-zone")
                    .outline()
                    .label(control_label("projects.detail.chooseFile"))
                    .accessibility_label(control_label("projects.detail.chooseFile"))
                    .tooltip(control_label("projects.detail.chooseFile"))
                    .disabled(view.canvas_locked)
                    .when(!view.canvas_locked, |button| button.cursor_pointer())
                    .on_click(move |_, _, cx| {
                        choose_shell.update(cx, |s, cx| {
                            s.choose_wristband_file(WristbandFile::Artwork, cx)
                        })
                    }),
            )
            .into_any_element()
    };

    // flex_1 lets the empty dropzone fill the step; other states stay top-aligned.
    div()
        .flex()
        .flex_col()
        .gap_4()
        .w_full()
        .flex_1()
        .min_h_0()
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
                    .text_sm()
                    .text_color(cx.theme().danger)
                    .child(error.to_owned()),
            )
        })
        .child(body)
}

impl Shell {
    pub(super) fn handle_artwork_path(&mut self, path: String, cx: &mut Context<Self>) {
        if self.canvas_locked() {
            return;
        }
        match self.service.inspect_artwork(&path) {
            Ok(info) => {
                self.pending_fit = if info.exact {
                    ArtworkFitDto::Exact
                } else {
                    ArtworkFitDto::Fill
                };
                let preview_task = Self::render_artwork_draft(
                    &self.service,
                    &path,
                    info.kind,
                    self.pending_fit,
                    cx,
                );
                self.pending_artwork = Some(PendingArtwork {
                    path,
                    info,
                    image: None,
                    preview_task,
                });
                self.artwork_error = None;
            }
            Err(error) => {
                self.artwork_error = Some(i18n::translate_error(&error, Lang::En));
            }
        }
        cx.notify();
    }

    fn render_artwork_draft(
        service: &Service,
        path: &str,
        kind: ArtworkKindDto,
        fit: ArtworkFitDto,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Task<()> {
        let service = service.clone();
        let path = path.to_owned();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { service.artwork_draft_png(&path, kind, fit, 1600) })
                .await;
            this.update(cx, |s, cx| {
                let Some(draft) = &mut s.pending_artwork else {
                    return;
                };
                match result {
                    Ok(bytes) => {
                        draft.image = Some(Arc::new(Image::from_bytes(ImageFormat::Png, bytes)));
                    }
                    Err(error) => s.artwork_error = Some(i18n::translate_error(&error, Lang::En)),
                }
                cx.notify();
            })
            .ok();
        })
    }

    pub(super) fn confirm_import_artwork(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.open_wristband.clone() else {
            return;
        };
        let Some(pending) = self.pending_artwork.as_ref() else {
            return;
        };
        match self
            .service
            .import_artwork(&id, &pending.path, Some(self.pending_fit))
        {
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

    pub(super) fn set_security_cut(&mut self, cut: SecurityCutDto, cx: &mut Context<Self>) {
        let Some(id) = self.open_wristband.clone() else {
            return;
        };
        let Some(band) = self.wristbands.iter().find(|item| item.id == id).cloned() else {
            return;
        };
        if band.security_cut == cut {
            return;
        }
        let input = WristbandInput {
            name: band.name.clone(),
            description: band.description.clone(),
            category: band.category.clone(),
            material: band.material.clone(),
            quantity: band.quantity,
            security_cut: cut,
        };
        match self.service.update_wristband(&id, input) {
            Ok(updated) => {
                if let Some(entry) = self.wristbands.iter_mut().find(|item| item.id == id) {
                    *entry = updated;
                }
                self.refresh_canvas_preview();
            }
            Err(error) => self.artwork_error = Some(i18n::translate_error(&error, Lang::En)),
        }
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

    fn set_artwork_fit(&mut self, fit: ArtworkFitDto, cx: &mut Context<Self>) {
        if self.canvas_locked() {
            return;
        }
        if let Some(draft) = &mut self.pending_artwork {
            if self.pending_fit != fit {
                self.pending_fit = fit;
                draft.image = None;
                draft.preview_task = Self::render_artwork_draft(
                    &self.service,
                    &draft.path,
                    draft.info.kind,
                    fit,
                    cx,
                );
                self.artwork_error = None;
                cx.notify();
            }
            return;
        }
        if self.detail_artwork.as_ref().map(|artwork| artwork.fit) == Some(fit) {
            return;
        }
        let Some(id) = self.open_wristband.clone() else {
            return;
        };
        match self.service.set_artwork_fit(&id, fit) {
            Ok(artwork) => {
                self.detail_artwork = Some(artwork);
                self.artwork_error = None;
                self.refresh_canvas_preview();
            }
            Err(error) => {
                self.artwork_error = Some(i18n::translate_error(&error, Lang::En));
            }
        }
        cx.notify();
    }
}
