//! The window: a bar on top, the apps or the settings under it, a status line.
mod card;
mod home;
mod icons;
mod own;
mod settings;
#[cfg(test)]
mod tests;

use crate::prelude::*;
use crate::{Link, go, here};
use aio::kit::{GlobalKeys, ToastHost, Tone, toast};
use std::time::{SystemTime, UNIX_EPOCH};

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// Say a call's refusal, or why a place did not open.
fn said<T, E: std::fmt::Display>(r: Result<T, E>) {
    if let Err(e) = r {
        toast(e.to_string(), Tone::Error);
    }
}

#[component]
pub fn App() -> View {
    use_live();
    aio_shell::desktop::use_asks(go);
    rsx! {
        style { {aio::use_css!("assets/style.css")} }
        GlobalKeys { Frame {} }
        ToastHost {}
    }
}

#[component]
fn Frame() -> View {
    let checking = part(|l| &l.checking);
    aio::kit::use_global_key("mod+r", |_| crate::check_all());
    aio::kit::use_global_key("mod+,", |_| _ = go("/settings"));
    rsx! {
        nav { class: "nav",
            Link { to: "/", exact: true, class: "brand", {icons::mark()} span { "AIO Launcher" } }
            span { class: "grow" }
            own::OwnUpdate {}
            button { r#type: "button", class: if checking.get() { "icon spin" } else { "icon" }, "data-t": "check",
                "aria-label": "Check for updates", title: "Check for updates (Ctrl+R)", disabled: checking.get(),
                onclick: |_| crate::check_all(), {icons::refresh()}
            }
            Link { to: "/settings", class: "icon", "aria-label": "Settings", title: "Settings (Ctrl+,)", {icons::gear()} }
        }
        main {
            {
                match here().path.as_str() {
                    "/settings" => rsx! { settings::Settings {} },
                    _ => rsx! { home::Home {} },
                }
            }
        }
        Foot {}
    }
}

#[component]
fn Foot() -> View {
    let (checking, at, list) = (part(|l| &l.checking), part(|l| &l.checked_at), part(|l| &l.registry));
    let runs = part(|l| &l.runs);
    let tick = signal(|| 0u32);
    aio::kit::use_interval(std::time::Duration::from_secs(30), true, move || tick.update(|n| *n += 1));
    let when = move || {
        _ = tick.get();
        match (checking.get(), at.get()) {
            (true, _) => "Checking for updates…".to_string(),
            (_, 0) => "Not checked yet".into(),
            (_, t) => match (now() - t) / 60_000 {
                0 => "Checked just now".into(),
                m if m < 60 => format!("Checked {m} min ago"),
                m => format!("Checked {} h ago", m / 60),
            },
        }
    };
    let here = move || runs.with(|r| r.values().filter(|r| !r.commit.is_empty()).count());
    rsx! {
        footer { class: "foot", role: "status",
            span { "data-t": "checked", {when()} }
            span { class: "grow" }
            span { "data-t": "count", {format!("{} of {} apps installed", here(), list.with(Vec::len))} }
        }
    }
}
