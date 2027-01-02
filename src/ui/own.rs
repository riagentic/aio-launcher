//! The launcher's own update: a button while one waits, progress while it installs.
use super::said;
use crate::prelude::*;
use aio::kit::{Tone, toast};
use aio::update::{Phase, ProgressOf, Updates, UpdatesCalls};

/// The `updates` cell's state, followed.
fn use_updates() -> Signal<Option<std::sync::Arc<Updates>>> {
    let s = signal(|| aio_shell::update::cell().map(|u| u.state()));
    // it changes off the views' thread: read again while the window lives
    aio::kit::use_interval(std::time::Duration::from_millis(500), true, move || {
        s.set(aio_shell::update::cell().map(|u| u.state()));
    });
    s
}

#[component]
pub fn OwnUpdate() -> View {
    let (behind, updating, error) = (part(|l| &l.behind), part(|l| &l.updating), part(|l| &l.update_error));
    let u = use_updates();
    on_change(
        move || error.get(),
        |e: &String, _| {
            if !e.is_empty() {
                toast(e.clone(), Tone::Error)
            }
        },
    );
    on_change(
        move || u.with(|u| u.as_ref().and_then(|u| u.error.clone())),
        |e: &Option<String>, _| {
            if let Some(e) = e {
                toast(e.clone(), Tone::Error);
            }
        },
    );
    let show = move || {
        if updating.get() {
            return rsx! { span { class: "self", role: "status", "Building the new launcher…" } };
        }
        if behind.get() > 0 {
            return rsx! {
                button { r#type: "button", class: "self", "data-t": "self", title: "It builds, then the launcher restarts",
                    onclick: |_| said(crate::launcher().self_update()), "Update launcher ({behind})"
                }
            };
        }
        let Some(u) = u.get() else { return rsx! {} };
        match (u.phase, &u.available, &u.blocked) {
            (Phase::Downloading, ..) => {
                let what = if u.progress_of == Some(ProgressOf::Runtime) {
                    "Getting its window engine"
                } else {
                    "Updating launcher"
                };
                let n = u.progress;
                rsx! { span { class: "self", role: "status", "{what}… {n}%" } }
            }
            (Phase::Installing | Phase::Restarting, ..) => {
                rsx! { span { class: "self", role: "status", "Restarting launcher…" } }
            }
            (_, Some(o), _) => {
                let (v, notes) =
                    (o.version.clone(), if o.notes.is_empty() { o.reason.clone() } else { o.notes.clone() });
                rsx! {
                    button { r#type: "button", class: "self", "data-t": "self", title: "{notes}. The launcher restarts.",
                        onclick: |_| if let Some(u) = aio_shell::update::cell() { said(u.apply()) },
                        "Update launcher to v{v}"
                    }
                }
            }
            (_, _, Some(b)) => {
                let (v, why) = (b.version.clone(), b.blockers.join("\n"));
                rsx! {
                    button { r#type: "button", class: "self", "data-t": "self", onclick: move |_| toast(why.clone(), Tone::Error),
                        "v{v} cannot install itself: why?"
                    }
                }
            }
            _ => rsx! {},
        }
    };
    rsx! { {show()} }
}
