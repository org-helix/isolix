//! isolix: the whole application. `main.rs` starts it on desktop, `android_main` on Android.

mod app;
mod canvas;
mod example;
mod export;
mod files;
mod history;
mod i18n;
mod io;
mod iso;
mod model;
mod panels;
mod scene;
mod shapes;
mod theme;
mod titlebar;

use std::path::PathBuf;

fn viewport() -> eframe::egui::ViewportBuilder {
    titlebar::viewport(eframe::egui::ViewportBuilder::default())
        .with_title("isolix")
        .with_app_id("isolix")
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([900.0, 560.0])
        .with_icon(std::sync::Arc::new(
            eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon/isolix.png"))
                .expect("bundled icon is a valid PNG"),
        ))
}

fn start(
    options: eframe::NativeOptions,
    open: Option<PathBuf>,
    draft: Option<PathBuf>,
) -> eframe::Result {
    eframe::run_native(
        "isolix",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc, open, draft)))),
    )
}

/// Desktop entry point, with the file given on the command line.
pub fn run(open: Option<PathBuf>) -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: viewport(),
        ..Default::default()
    };
    start(options, open, None)
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(android: winit::platform::android::activity::AndroidApp) {
    // Android may kill a hidden app without asking: the work in progress is kept here.
    let draft = android.internal_data_path().map(|d| d.join("draft.isolix"));
    let options = eframe::NativeOptions {
        viewport: viewport(),
        android_app: Some(android),
        ..Default::default()
    };
    if let Err(e) = start(options, None, draft) {
        eprintln!("isolix: {e}");
    }
}
