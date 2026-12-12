use super::*;
use gpui_kit::component::{
    WindowExt as _,
    dialog::{Cancel, Confirm, DialogEntrance, DialogFooter},
};

pub(super) struct DeleteFailure {
    pub(super) project: Option<String>,
    pub(super) message: String,
}

impl Shell {
    pub(super) fn request_delete(
        &mut self,
        kind: TableKind,
        row: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let selected = match kind {
            TableKind::Projects => &self.project_table.selected,
            TableKind::Wristbands => &self.wristband_table.selected,
        };
        let includes = |id: &String| row.map_or_else(|| selected.contains(id), |one| one == id);
        let targets: Vec<(String, String)> = match kind {
            TableKind::Projects => self
                .projects
                .iter()
                .filter(|p| includes(&p.id))
                .map(|p| (p.id.clone(), p.name.clone()))
                .collect(),
            TableKind::Wristbands => self
                .detail_filtered()
                .into_iter()
                .filter(|w| includes(&w.id))
                .map(|w| (w.id.clone(), w.name.clone()))
                .collect(),
        };
        let Some((_, first_name)) = targets.first() else {
            return;
        };
        let one = targets.len() == 1;
        let label = control_label(match (kind, one) {
            (TableKind::Projects, true) => "projects.deleteOne",
            (TableKind::Projects, false) => "projects.deleteMany",
            (TableKind::Wristbands, true) => "wristband.deleteOne",
            (TableKind::Wristbands, false) => "wristband.deleteMany",
        });
        let title = match kind {
            TableKind::Projects => {
                let ids: HashSet<_> = targets.iter().map(|(id, _)| id).collect();
                let bands = self
                    .wristbands
                    .iter()
                    .filter(|w| ids.contains(&w.project_id))
                    .count();
                i18n::translate(
                    Lang::En,
                    if one {
                        "projects.deleteOneWithWristbands"
                    } else {
                        "projects.deleteManyWithWristbands"
                    },
                    &[
                        ("name", i18n::P::S(first_name)),
                        ("projects", i18n::P::N(targets.len() as f64)),
                        ("count", i18n::P::N(bands as f64)),
                    ],
                )
            }
            TableKind::Wristbands if one => {
                control_label_with("delete.wristbandNamed", "name", first_name).to_string()
            }
            TableKind::Wristbands => {
                control_label_n("wristband.deleteManyQuestion", targets.len() as u32).to_string()
            }
        };
        let shell = cx.entity();
        let menu_focus = row.map(|id| match kind {
            TableKind::Projects => project_menu_id(id),
            TableKind::Wristbands => wristband_menu_id(id),
        });
        let targets = Rc::new(targets);
        window.open_alert_dialog(cx, move |dialog, window, cx| {
            let shell = shell.clone();
            let targets = targets.clone();
            dialog
                .confirm()
                .entrance(DialogEntrance::Fade)
                .centered()
                .title(title.clone())
                .description(control_label("delete.consequences"))
                .footer(
                    DialogFooter::new()
                        .child(dialog_action_button(
                            Button::new("cancel").label(control_label("common.cancel")),
                            "delete-cancel-focus",
                            Cancel,
                            window,
                            cx,
                        ))
                        .child(dialog_action_button(
                            Button::new("ok").danger().label(label.clone()),
                            "delete-confirm-focus",
                            Confirm { secondary: false },
                            window,
                            cx,
                        )),
                )
                .when_some(menu_focus.clone(), |dialog, id| {
                    let shell = shell.clone();
                    dialog.on_cancel(move |_, _, cx| {
                        shell.update(cx, |s, cx| {
                            s.page_focus = Some(PageFocus::new(id.clone(), cx));
                            cx.notify();
                        });
                        true
                    })
                })
                .on_ok(move |_, _, cx| {
                    shell.update(cx, |s, cx| s.delete_targets(kind, &targets, cx));
                    true
                })
        });
        cx.notify();
    }

    pub(super) fn delete_targets(
        &mut self,
        kind: TableKind,
        targets: &[(String, String)],
        cx: &mut Context<Self>,
    ) {
        let mut failed = HashSet::new();
        let mut messages = Vec::new();
        for (id, name) in targets {
            let result = match kind {
                TableKind::Projects => self.service.delete_project(id),
                TableKind::Wristbands => self.service.delete_wristband(id),
            };
            if let Err(error) = result {
                failed.insert(id.clone());
                messages.push(i18n::translate(
                    Lang::En,
                    "delete.failed",
                    &[
                        ("name", i18n::P::S(name)),
                        (
                            "reason",
                            i18n::P::S(&i18n::translate_error(&error, Lang::En)),
                        ),
                    ],
                ));
            }
        }
        self.reload_overview();
        let live: HashSet<_> = self.wristbands.iter().map(|w| &w.id).collect();
        self.canvas_drafts.retain(|id, _| live.contains(id));
        self.print_outcomes.retain(|id, _| live.contains(id));
        if self
            .open_wristband
            .as_ref()
            .is_some_and(|id| !live.contains(id))
        {
            self.open_wristband = None;
            self.clear_wristband_detail();
        }
        if self
            .open_project
            .as_ref()
            .is_some_and(|id| !self.projects.iter().any(|p| &p.id == id))
        {
            self.open_project = None;
        }
        let project = match kind {
            TableKind::Projects => {
                let deleted = |id: &str| {
                    targets.iter().any(|(target, _)| target == id) && !failed.contains(id)
                };
                self.project_table.selected.retain(|id| !deleted(id));
                if matches!(&self.project_form, Some(ProjectForm::Edit(id)) if deleted(id)) {
                    self.cancel_project_form(cx);
                } else if targets.iter().any(|(id, _)| !failed.contains(id)) {
                    self.focus_project_list(cx);
                }
                self.project_table.selected.extend(failed);
                None
            }
            TableKind::Wristbands => {
                if matches!(&self.wristband_form, Some(WristbandForm::Edit(id)) if targets.iter().any(|(target, _)| target == id) && !failed.contains(id))
                {
                    self.wristband_form = None;
                    self.wristband_error = None;
                    self.material_open = false;
                    self.close_panel();
                }
                self.project_table.page = 0;
                self.project_table.selected.clear();
                self.wristband_table.selected = failed;
                self.wristband_table.page = self
                    .wristband_table
                    .page
                    .min(TableState::last_page(self.detail_filtered().len()));
                self.open_project.clone()
            }
        };
        self.delete_failure = (!messages.is_empty()).then(|| DeleteFailure {
            project,
            message: messages.join("\n"),
        });
        cx.notify();
    }
}
