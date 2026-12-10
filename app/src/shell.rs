//! GPUI shell — intentionally empty starting point.
//!
//! The window renders nothing yet. Chrome (sidebar/header) and pages
//! are added one step at a time from scratch; state and handlers for
//! an element land together with it.

use gpui_kit::{Context, IntoElement, Render, Styled as _, Window, div};

use crate::service::Service;

#[allow(dead_code)] // wired in by the first page that needs data
pub struct Shell {
    service: Service,
}

impl Shell {
    pub fn new(_window: &mut Window, _cx: &mut Context<Self>, service: Service) -> Self {
        Self { service }
    }
}

impl Render for Shell {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::AppContext as _;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{Bounds, TestAppContext, WindowBounds, WindowOptions};
    use kemxtri_host::state::AppState;
    use std::sync::{Arc, Mutex};

    fn test_state(dir: &std::path::Path) -> Arc<AppState> {
        std::fs::create_dir_all(dir).unwrap();
        let mut conn = kemxtri_host::db::open_database(&dir.join("kemxtri.db")).unwrap();
        kemxtri_host::db::migrate(
            &mut conn,
            &kemxtri_host::db::all_migrations(),
            &kemxtri_kernel::clock::SystemClock,
        )
        .unwrap();
        Arc::new(AppState {
            db: Mutex::new(conn),
            data_dir: dir.to_path_buf(),
            assets_dir: dir.join("assets"),
            generation: Default::default(),
            pending_files: Default::default(),
        })
    }

    #[gpui_kit::test]
    async fn empty_shell_opens(cx: &mut TestAppContext) {
        let dir = std::env::temp_dir().join(format!("kemxtri-ui-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let service = Service::new(test_state(&dir));

        cx.update(gpui_kit::init);
        let (handle, _shell) = cx
            .update(move |cx| {
                let service = service.clone();
                gpui_kit::open_window(
                    WindowOptions {
                        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                            Default::default(),
                            gpui_kit::size(gpui_kit::px(1280.), gpui_kit::px(800.)),
                        ))),
                        ..Default::default()
                    },
                    cx,
                    |window, cx| cx.new(|cx| Shell::new(window, cx, service)),
                )
            })
            .await
            .expect("open test window");

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
        })
        .unwrap();

        let _ = std::fs::remove_dir_all(&dir);
    }
}
