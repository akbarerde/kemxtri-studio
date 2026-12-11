use super::*;
use gpui_kit::component::{WindowExt as _, button::ButtonVariant};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum DeleteKind {
    Projects,
    Wristbands,
}

pub(super) struct DeleteFailure {
    pub(super) project: Option<String>,
    pub(super) message: String,
}

pub(super) fn row_delete(
    kind: DeleteKind,
    id: &str,
    name: &str,
    shell: &Entity<Shell>,
) -> impl IntoElement {
    let prefix = match kind {
        DeleteKind::Projects => "projects",
        DeleteKind::Wristbands => "detail",
    };
    let shell = shell.clone();
    let id = id.to_owned();
    let label = control_label_with("delete.rowAction", "name", name);
    Button::new(SharedString::from(format!("{prefix}-row-delete-{id}")))
        .ghost()
        .small()
        .icon(CatalogIcon::Trash)
        .accessibility_label(label.clone())
        .tooltip(label)
        .on_click(move |_, window, cx| {
            shell.update(cx, |s, cx| s.request_delete(kind, Some(&id), window, cx))
        })
}

impl Shell {
    pub(super) fn request_delete(
        &mut self,
        kind: DeleteKind,
        row: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let selected = match kind {
            DeleteKind::Projects => &self.table_selected,
            DeleteKind::Wristbands => &self.detail_selected,
        };
        let includes = |id: &String| row.map_or_else(|| selected.contains(id), |one| one == id);
        let targets: Vec<(String, String)> = match kind {
            DeleteKind::Projects => self
                .projects
                .iter()
                .filter(|p| includes(&p.id))
                .map(|p| (p.id.clone(), p.name.clone()))
                .collect(),
            DeleteKind::Wristbands => self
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
            (DeleteKind::Projects, true) => "projects.deleteOne",
            (DeleteKind::Projects, false) => "projects.deleteMany",
            (DeleteKind::Wristbands, true) => "wristband.deleteOne",
            (DeleteKind::Wristbands, false) => "wristband.deleteMany",
        });
        let title = match kind {
            DeleteKind::Projects => {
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
            DeleteKind::Wristbands if one => {
                control_label_with("delete.wristbandNamed", "name", first_name).to_string()
            }
            DeleteKind::Wristbands => {
                control_label_n("wristband.deleteManyQuestion", targets.len() as u32).to_string()
            }
        };
        let shell = cx.entity();
        let targets = Rc::new(targets);
        window.open_alert_dialog(cx, move |dialog, _, _| {
            let shell = shell.clone();
            let targets = targets.clone();
            dialog
                .confirm()
                .centered()
                .title(title.clone())
                .description(control_label("delete.consequences"))
                .ok_variant(ButtonVariant::Danger)
                .ok_text(label.clone())
                .cancel_text(control_label("common.cancel"))
                .on_ok(move |_, _, cx| {
                    shell.update(cx, |s, cx| s.delete_targets(kind, &targets, cx));
                    true
                })
        });
        cx.notify();
    }

    pub(super) fn delete_targets(
        &mut self,
        kind: DeleteKind,
        targets: &[(String, String)],
        cx: &mut Context<Self>,
    ) {
        let mut failed = HashSet::new();
        let mut messages = Vec::new();
        for (id, name) in targets {
            let result = match kind {
                DeleteKind::Projects => self.service.delete_project(id),
                DeleteKind::Wristbands => self.service.delete_wristband(id),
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
        self.refresh_overview();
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
            DeleteKind::Projects => {
                self.table_selected = failed;
                None
            }
            DeleteKind::Wristbands => {
                self.detail_selected = failed;
                self.detail_page = self
                    .detail_page
                    .min(self.detail_filtered().len().div_ceil(10).saturating_sub(1));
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
