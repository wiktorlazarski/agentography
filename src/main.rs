#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod ui;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    ui::run()
}
