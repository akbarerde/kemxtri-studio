//! GPUI shell — Kit window chrome around the work area.
//!
//! The Kit `TitleBar` keeps its default 34px look: a small KEMXTRI
//! wordmark on the start edge and the Kit window controls on the end
//! (drag, double-click, and Windows snap-layout hit testing are owned
//! by `TitleBar`). The work area below stays empty until the first
//! page lands.

use gpui_kit::component::{ActiveTheme as _, TitleBar};
use gpui_kit::{
    Context, IntoElement, ParentElement as _, Pixels, Render, Styled as _, Window, div, px, svg,
};

use crate::service::Service;

/// The brand asset's 3027.006:512 aspect at 16px tall.
const BRAND_SIZE: (Pixels, Pixels) = (px(95.), px(16.));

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
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(cx.theme().background)
            .child(
                TitleBar::new().cursor_pointer().child(
                    div().flex().items_center().h_full().child(
                        svg()
                            .path("brand/logo.svg")
                            .w(BRAND_SIZE.0)
                            .h(BRAND_SIZE.1)
                            .text_color(cx.theme().foreground),
                    ),
                ),
            )
            .child(div().flex_1().min_h_0().overflow_hidden())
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
                        ..gpui_kit::component::TitleBar::window_options()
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
