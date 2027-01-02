// A release build on Windows is a window app: no console opens with it.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
use aio_shell::Start;
use aio_shell::desktop::{Item, Tray};

/// The tray's menu (the runtime adds Show, Hide and Quit after it).
static TRAY: [Item; 4] = [
    Item::run("Check for updates", app::check_all),
    Item::run("Update all", app::update_all),
    Item::go("Settings", "/settings"),
    Item::SEPARATOR,
];

fn main() -> std::io::Result<()> {
    let cfg = aio::config!();
    app::guard_updates();
    let Start::Run(dirs) = aio_shell::start(&cfg, aio::app_version!())? else { return Ok(()) };
    app::start(&dirs);
    _ = app::SOURCE.set(aio::Source::for_app(&cfg, &dirs)?);
    let tray = Tray { tooltip: Some("AIO Launcher"), close_to_tray: true, menu: &TRAY };
    let window = aio_shell::Window { width: 1240, height: 840, tray: Some(tray), ..aio_shell::Window::of(&cfg) };
    aio_shell::run(app::App, window, &dirs)
}
