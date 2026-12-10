#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod ui;
mod updates;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    match args.next().as_deref().and_then(std::ffi::OsStr::to_str) {
        Some(updates::VERSION) => {
            println!("{}", updates::revision().unwrap_or_default());
            Ok(())
        }
        Some(updates::WORKER) => {
            let exe = args.next().ok_or("Missing installed application path.")?;
            let config = ui::config_dir().ok_or("Missing application settings path.")?;
            updates::worker(exe.into(), &config)
        }
        _ => ui::run(),
    }
}
