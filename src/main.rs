#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")] // no console window on Windows release builds

mod app;
mod canvas;
mod example;
mod export;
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

fn main() -> eframe::Result {
    // `isolix path/to/file.isolix` opens that file (also used by OS file associations).
    let open = std::env::args_os().nth(1).map(std::path::PathBuf::from);

    let viewport = titlebar::viewport(eframe::egui::ViewportBuilder::default())
        .with_title("isolix")
        .with_app_id("isolix")
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([900.0, 560.0])
        .with_icon(std::sync::Arc::new(
            eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon/isolix.png"))
                .expect("bundled icon is a valid PNG"),
        ));
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "isolix",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc, open)))),
    )
}
