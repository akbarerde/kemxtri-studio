mod i18n;
mod i18n_catalog;
mod service;
mod settings;
mod shell;
mod theme;

use std::borrow::Cow;
use std::sync::{Arc, Mutex};

use gpui_kit::*;
use kemxtri_host::{db, startup, state::AppState, workflows};
use kemxtri_kernel::clock::SystemClock;

/// Bundled Studio artwork alongside GPUI Kit's icon catalog.
struct AppAssets;

const STUDIO_ASSETS: &[(&str, &[u8])] = &[
    (
        "brand/favicon.ico",
        include_bytes!("../assets/brand/favicon.ico"),
    ),
    (
        "brand/favicon.png",
        include_bytes!("../assets/brand/favicon.png"),
    ),
    (
        "brand/favicon.svg",
        include_bytes!("../assets/brand/favicon.svg"),
    ),
    (
        "brand/eclipse.jpg",
        include_bytes!("../assets/brand/eclipse.jpg"),
    ),
    ("brand/logo.svg", include_bytes!("../assets/brand/logo.svg")),
    ("brand/mark.svg", include_bytes!("../assets/brand/mark.svg")),
];

impl gpui::AssetSource for AppAssets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        if let Some(&(_, bytes)) = STUDIO_ASSETS.iter().find(|(name, _)| *name == path) {
            return Ok(Some(Cow::Borrowed(bytes)));
        }
        gpui_kit::assets::AllAssets.load(path)
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        let mut names = gpui_kit::assets::AllAssets.list(path)?;
        for &(name, _) in STUDIO_ASSETS {
            if name.starts_with(path) && !names.contains(&SharedString::from(name)) {
                names.push(name.into());
            }
        }
        Ok(names)
    }
}

fn main() {
    // Same bootstrap as the Tauri shell (kemxtri_studio_lib::run): data dir,
    // single-instance lock, log, migrations, then background maintenance.
    let Some((data_dir, replaced)) = startup::data_dir() else {
        startup::fail("Windows didn't report the AppData folder.");
    };
    match startup::claim_instance(&data_dir) {
        startup::Claim::Held => {}
        startup::Claim::HeldByOther => {
            startup::fail("KEMXTRI is already running.");
        }
        startup::Claim::Failed(reason) => {
            startup::init_log(&data_dir);
            startup::fail(&format!(
                "Couldn't lock the data folder ({reason}). Another app may be using it, or the folder isn't writable."
            ));
        }
    }
    let settings_path = data_dir.join("settings.json");
    let settings = settings::Settings::load(&settings_path);
    startup::init_log(&data_dir);
    if replaced {
        startup::log(&format!(
            "Warning: KEMXTRI_DATA_DIR is set; using {}",
            data_dir.display()
        ));
    }
    startup::install_panic_log();

    let mut conn = db::open_database(&data_dir.join("kemxtri.db"))
        .unwrap_or_else(|error| startup::fail(&error.to_string()));
    db::migrate(&mut conn, &db::all_migrations(), &SystemClock)
        .unwrap_or_else(|error| startup::fail(&error.to_string()));

    let assets_dir = data_dir.join("assets");
    match kemxtri_artwork::Artworks::new(&conn, &SystemClock, &assets_dir).remove_unused_files() {
        Ok(0) => {}
        Ok(n) => startup::log(&format!("Removed {n} unused artwork files")),
        Err(error) => startup::log(&format!("Couldn't remove unused artwork files: {error}")),
    }
    match workflows::cascade::remove_orphan_runs(&conn) {
        Ok(0) => {}
        Ok(n) => startup::log(&format!(
            "Removed the export runs of {n} deleted wristbands"
        )),
        Err(error) => startup::log(&format!("Couldn't remove orphaned export runs: {error}")),
    }

    let state = Arc::new(AppState {
        db: Mutex::new(conn),
        data_dir,
        assets_dir,
        generation: Default::default(),
        pending_files: Default::default(),
    });
    {
        let state = state.clone();
        std::thread::spawn(move || workflows::generate::recover_publications(&state));
    }
    {
        let state = state.clone();
        std::thread::spawn(move || workflows::backup::daily(&state));
    }

    let service = service::Service::new(state);
    // GPUI's render/layout recursion on deeply nested pages needs more
    // than the default main-thread stack in debug builds; run the app
    // on a thread with a generous stack.
    std::thread::Builder::new()
        .name("kemxtri-main".into())
        .stack_size(64 * 1024 * 1024)
        .spawn(move || {
            gpui_kit::application()
                .with_assets(AppAssets)
                .run(move |cx| {
                    gpui_kit::init(cx);

                    cx.text_system()
                        .add_fonts(vec![
                            Cow::Borrowed(include_bytes!("../assets/fonts/Geist.ttf").as_slice()),
                            Cow::Borrowed(
                                include_bytes!("../assets/fonts/GeistMono.ttf").as_slice(),
                            ),
                            Cow::Borrowed(
                                include_bytes!("../assets/fonts/BricolageGrotesque.ttf").as_slice(),
                            ),
                        ])
                        .expect("Failed to load bundled fonts");

                    theme::init_fonts(cx);
                    theme::set_dark(cx, settings.theme.is_dark(cx.window_appearance()));

                    let service = service.clone();
                    let settings_path = settings_path.clone();
                    let window_bounds = WindowBounds::centered(None, size(px(1440.), px(900.)), cx);
                    gpui_kit::open_window(
                        WindowOptions {
                            focus: true,
                            window_bounds: Some(window_bounds),
                            window_min_size: Some(size(px(1024.), px(680.))),
                            ..gpui_kit::component::TitleBar::window_options()
                        },
                        cx,
                        move |window, cx| {
                            // Shown by Windows in the taskbar hover thumbnail.
                            window.set_window_title(&i18n::translate(
                                i18n::Lang::En,
                                "gpui.appName",
                                &[],
                            ));
                            // Come to the front on first open even when launched
                            // from a background terminal (Windows foreground lock).
                            window.activate_window();
                            cx.new(|cx| {
                                shell::Shell::new(
                                    window,
                                    cx,
                                    service.clone(),
                                    settings_path,
                                    settings,
                                )
                            })
                        },
                    )
                    .detach_and_log_err(cx);
                });
        })
        .expect("spawn main thread")
        .join()
        .unwrap_or_else(|err| std::panic::resume_unwind(err));
}
