#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")] // no console window on Windows release builds

fn main() -> eframe::Result {
    // `isolix path/to/file.isolix` opens that file (also used by OS file associations).
    isolix::run(std::env::args_os().nth(1).map(std::path::PathBuf::from))
}
