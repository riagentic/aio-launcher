//! One app: icon, screenshot, what it is, its one button and the "…" menu.
use super::{now, said};
use crate::apps::*;
use crate::io::{LINES, open::reveal, root_of};
use crate::launcher as state;
use crate::prelude::*;
use aio::kit::{Confirm, Menu, MenuItem, Tone, toast};

/// A file of this disk as the page loads it ("" = none).
fn image(path: &str) -> String {
    if path.is_empty() { String::new() } else { aio::ui::local_file_url(path) }
}

/// The app's icon; its first letter when it ships none, or it does not load.
#[component]
fn Logo(name: String, src: String) -> View {
    let broken = signal(|| false);
    let letter = name.chars().next().unwrap_or('?').to_uppercase().to_string();
    rsx! {
        if src.is_empty() || broken.get() {
            span { class: "logo letter", "aria-hidden": "true", "{letter}" }
        } else {
            img { class: "logo", src: "{src}", alt: "", onerror: move |_| broken.set(true) }
        }
    }
}

/// What a running job does, for how long, and its newest line of output.
#[component]
fn Progress(id: String, step: String, since: i64) -> View {
    let t = signal(now);
    aio::kit::use_interval(std::time::Duration::from_secs(1), true, move || t.set(now()));
    let lines = LINES.follow();
    rsx! {
        div { class: "progress", role: "status",
            p { class: "busy", "{step}" span { class: "clock", {elapsed(t.get() - since)} } }
            p { class: "line mono", {lines.with(|l| l.get(&id).cloned().unwrap_or_default())} }
        }
    }
}

/// Follows its own app only: a job's steps redraw one card.
#[component]
pub fn Card(id: String, onzoom: EventHandler<String>) -> View {
    let (list, runs) = (part(|l| &l.registry), part(|l| &l.runs));
    let (a, b) = (id.clone(), id.clone());
    let def = memo(move || list.with(|l| l.iter().find(|d| d.id == a).cloned()).unwrap_or_default());
    let run = memo(move || runs.with(|r| r.get(&b).cloned()).unwrap_or_default());
    // here, not in the face: a change of the app redraws that, and the question would close
    let asking = signal(|| false);
    // after the menu gave the focus back to its button: the question takes it, so Escape answers
    let ask = move || {
        spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(80)).await;
            asking.set(true);
        });
    };
    rsx! {
        { rsx! { Face { d: def.get(), r: run.get(), onzoom, onuninstall: move |_| ask() } } }
        Confirm { open: asking.get(), title: rsx! { "Uninstall " {def.with(|d| d.name.clone())} "?" }, danger: true, confirm_label: "Uninstall",
            message: "Deletes the downloaded code and the built app. Your data in it stays.",
            oncancel: move |_| asking.set(false),
            onconfirm: move |_| { asking.set(false); said(state().uninstall(id.clone())) }
        }
    }
}

#[component]
fn Face(d: AppDef, r: Run, onzoom: EventHandler<String>, onuninstall: EventHandler<()>) -> View {
    let (act, ok, info) = (action_of(&r), runs_on(&d, HOST), shown(&r).clone());
    let (icon, shot, id) = (image(&info.icon), image(&info.shot), d.id.clone());
    let label = if ok { go_label(&r) } else { only_label(&d) };
    let look = if ok { act.class().to_string() } else { format!("{} off", act.class()) };
    let version = version_label(&r);
    let kind = if info.rs { "aio-rs" } else { "aio" };
    let built_on = if info.aio.is_empty() { String::new() } else { format!("{kind} {}", info.aio) };
    let tone = match act {
        Action::Update => "go warn",
        Action::Install if ok => "go primary",
        _ => "go",
    };
    let go = {
        let (id, name) = (id.clone(), d.name.clone());
        move |_| match act {
            Action::Open => {
                let r = state().open(id.clone());
                if r.is_ok() {
                    toast(format!("Opening {name}…"), Tone::Info);
                }
                said(r)
            }
            Action::Busy => said(state().cancel(id.clone())),
            _ => said(state().install(id.clone())),
        }
    };
    let pick = {
        let (d, r) = (d.clone(), r.clone());
        move |what: String| match what.as_str() {
            "open" => said(state().open(d.id.clone())),
            "reinstall" => said(state().reinstall(d.id.clone())),
            "source" => said(state().switch(d.id.clone(), true)),
            "ready" => said(state().switch(d.id.clone(), false)),
            "uninstall" => onuninstall.call(()),
            place => said(reveal(&root_of(&state().apps_dir), &d, &r.artifact, place)),
        }
    };
    let here = !r.busy() && !r.commit.is_empty();
    // the other way this app can come
    let other = if tag_of(&r.commit).is_some() || (r.commit.is_empty() && !r.release.is_empty()) {
        Some(MenuItem::new("source", "Build from source"))
    } else {
        (!r.release.is_empty()).then(|| MenuItem::new("ready", "Use the ready-made build"))
    };
    let off = |i: MenuItem, off: bool| if off { i.disabled() } else { i };
    let mut items = vec![
        off(MenuItem::new("open", "Open"), !ok || r.busy() || r.artifact.is_empty()),
        off(MenuItem::new("readme", "Readme"), readme_of(&d).is_none()),
        off(MenuItem::new("repo", "Repository"), web_of(&d.repo).is_none()),
        off(MenuItem::new("appDir", "App folder"), !here),
        off(MenuItem::new("profileDir", "Data folder"), !here),
        off(MenuItem::new("log", "Build log"), r.commit.is_empty() && r.error.is_empty()),
        off(MenuItem::new("reinstall", "Reinstall"), !ok || !here),
        off(MenuItem::new("uninstall", "Uninstall").danger(), !here),
    ];
    if let Some(i) = other {
        items.insert(items.len() - 1, off(i, !ok || r.busy()));
    }
    // the menu keeps the items it was made with: another set is another menu
    let way = if tag_of(&r.commit).is_some() { 'r' } else { 's' };
    let set: String =
        items.iter().map(|i| if i.disabled { '-' } else { '+' }).chain([way]).chain(r.artifact.chars()).collect();
    let (fix, dismiss) = (id.clone(), id.clone());
    let big = shot.clone();
    rsx! {
        article { class: "app {look}", "data-t": "app-{id}",
            if !icon.is_empty() { img { class: "glow", src: "{icon}", alt: "", "aria-hidden": "true" } }
            header {
                Logo { key: "{icon}", name: d.name.clone(), src: icon.clone() }
                div { class: "grow",
                    h3 { "{d.name}" if !version.is_empty() { span { class: "ver", "{version}" } } }
                    p { class: "about", title: "{d.about}", "{d.about}" }
                }
            }
            if shot.is_empty() {
                div { class: "shot none", "aria-hidden": "true", Logo { key: "{icon}", name: d.name.clone(), src: icon.clone() } }
            } else {
                button { r#type: "button", class: "shot", "aria-label": "Screenshot of {d.name}", onclick: move |_| onzoom.call(big.clone()),
                    img { src: "{shot}", alt: "", loading: "lazy" }
                }
            }
            p { class: "tags",
                for o in os_tags(&d) { span { key: "{o}", class: if o == HOST { "tag here" } else { "tag" }, {os_label(o)} } }
                if info.terminal { span { class: "tag term", title: "Opens in a terminal", "Terminal" } }
                if !r.release.is_empty() && r.commit.is_empty() { span { class: "tag ready", title: "Installs in seconds: nothing is built on this computer", "Ready-made" } }
                if !built_on.is_empty() { span { class: "tag plain", "{built_on}" } }
            }
            if r.busy() {
                Progress { id: id.clone(), step: r.step.clone(), since: r.since }
            } else {
                p { class: "status", {status(&r)} }
            }
            if !r.error.is_empty() {
                div { class: "failed", role: "alert",
                    pre { class: "error", "{r.error}" }
                    button { r#type: "button", class: "x", "aria-label": "Dismiss the error of {d.name}",
                        onclick: move |_| said(state().dismiss_error(dismiss.clone())), "×"
                    }
                }
            }
            if !r.lacks.is_empty() && !r.busy() {
                p { class: "lacks", span { class: "grow", "Needs " {r.lacks.join(", ")} }
                    button { r#type: "button", "data-t": "fix-{id}", "aria-label": "Fix {d.name}", onclick: move |_| said(state().fix(fix.clone())), "Fix" }
                }
            }
            div { class: "actions",
                button { r#type: "button", class: tone, "data-t": "go-{id}", "aria-label": "{label} {d.name}", disabled: !ok, onclick: go, "{label}" }
                Menu { key: "{set}", class: "more", label: "More actions for {d.name}", trigger: rsx! { "…" }, items, onselect: pick }
            }
        }
    }
}
