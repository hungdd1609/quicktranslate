#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if std::env::args().any(|a| a == "--check-ax-trust") {
        let trusted = quicktranslate_lib::os_focus::raw_process_ax_trusted();
        std::process::exit(if trusted { 0 } else { 1 });
    }
    quicktranslate_lib::run();
}
