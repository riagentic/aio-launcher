//! AIO Launcher: install, update and open every aio and aio-rs app from one window.
pub mod apps;
pub mod io;
pub mod launcher;
pub mod needs;
mod ui;

pub use launcher::{Launcher, LauncherCalls};
pub use ui::App;

aio::client!(Launcher, launcher);
aio::router!();

/// This run is an installed copy (a bundle, an AppImage, an .app): it updates from signed releases.
pub fn installed() -> bool {
    aio_shell::update::cell().is_some_and(|u| u.state().on)
}

/// No restart into a new launcher while an app is being built. Before `aio_shell::start`.
pub fn guard_updates() {
    aio::update::can_apply(|| async {
        match SOURCE.get() {
            Some(s) if s.state().runs.values().any(apps::Run::busy) => Err("apps are being installed".into()),
            _ => Ok(()),
        }
    });
}

/// Where the launcher keeps its own things: beside its data.
pub fn start(dirs: &aio::paths::AppDirs) {
    if let Some(home) = dirs.data.parent() {
        io::set_base(home);
    }
}

/// Look for new app versions and a new launcher.
pub fn check_all() {
    _ = aio::act!(check());
    _ = aio::act!(self_check());
    if let Some(u) = aio_shell::update::cell() {
        use aio::update::UpdatesCalls;
        _ = u.check();
    }
}

pub fn update_all() {
    _ = aio::act!(update_all());
}
