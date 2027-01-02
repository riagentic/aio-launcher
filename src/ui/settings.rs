//! Settings: where apps go, the build cache, start at login, and the app list.
use super::{icons, said};
use crate::Link;
use crate::apps::{AppDef, OSES, id_of, os_label, removed, size};
use crate::launcher as state;
use crate::needs::NEEDS;
use crate::prelude::*;
use aio::kit::{Field, Input, Switch};
use aio_shell::desktop::{start_at_login, starts_at_login};

#[component]
pub fn Settings() -> View {
    once(|| _ = act!(measure()));
    rsx! {
        div { class: "settings",
            header { class: "page-head",
                // the apps' scroll position is not this page's
                onmounted: |e| { let el = e.data(); spawn(async move { _ = el.scroll_to(ScrollBehavior::Instant).await; }); },
                Link { to: "/", class: "icon", "aria-label": "Back to apps", title: "Back to apps", {icons::back()} }
                h1 { "Settings" }
            }
            General {}
            Apps {}
            AddApp {}
            p { class: "muted small", "data-t": "version", "AIO Launcher v" {aio::app_version!()} " · MIT · built on aio-rs" }
        }
    }
}

#[component]
fn General() -> View {
    let (saved, cache, source) = (part(|l| &l.apps_dir), part(|l| &l.cache), part(|l| &l.from_source));
    let draft = signal(|| None::<String>); // None = not edited: the saved value shows
    let login = signal(starts_at_login);
    rsx! {
        section { class: "panel",
            h2 { "General" }
            form { class: "row", onsubmit: move |e: FormEvent| {
                    e.prevent_default();
                    let r = state().set_apps_dir(draft.get_untracked().unwrap_or_default());
                    if r.is_ok() { draft.set(None) }
                    said(r)
                },
                Field { label: "Install folder", hint: "An empty folder. Apps already installed stay in the old one.",
                    Input { "data-t": "dir", placeholder: "~/.aio-launcher/apps (default)", value: draft.get().unwrap_or_else(|| saved.get()),
                        oninput: move |v| draft.set(Some(v)) }
                }
                button { r#type: "submit", class: "primary", "data-t": "dir-save", disabled: draft.with(Option::is_none), "Save" }
            }
            Switch { label: "Use ready-made builds when an app has one (off: always build from source)", checked: !source.get(), "data-t": "ready",
                onchange: move |on: bool| said(state().set_from_source(!on))
            }
            div { class: "row",
                div { class: "grow",
                    b { "Build cache" }
                    p { class: "muted small", "Makes the next builds faster. Safe to delete: no app is touched." }
                }
                span { class: "mono", "data-t": "cache", {cache.get().map_or("…".into(), size)} }
                button { r#type: "button", "data-t": "cache-clean", disabled: cache.get().is_none_or(|b| b == 0),
                    onclick: |_| said(state().clean_cache()), "Clean"
                }
            }
            Switch { label: "Start with the computer, in the tray", checked: login.get(),
                onchange: move |on| { said(start_at_login(on, on)); login.set(starts_at_login()) }
            }
        }
    }
}

#[component]
fn Apps() -> View {
    let list = part(|l| &l.registry);
    let gone = memo(move || list.with(|l| removed(l)));
    rsx! {
        section { class: "panel",
            h2 { "Apps" }
            ul { class: "list",
                for d in list.get() { Entry { key: "{d.id}", d } }
            }
            if !gone.with(Vec::is_empty) {
                div { class: "row gone",
                    span { class: "muted small", "Removed:" }
                    for d in gone.get() {
                        button { key: "{d.id}", r#type: "button", class: "chip", "data-t": "back-{d.id}", "aria-label": "Add {d.name} back",
                            onclick: { let d = d.clone(); move |_| said(state().add_app(d.clone())) }, "+ {d.name}"
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn Entry(d: AppDef) -> View {
    let mut more = vec![d.repo.clone()];
    more.extend((!d.dir.is_empty()).then(|| format!("folder {}", d.dir)));
    more.extend(d.extras.iter().map(|e| format!("with {e}")));
    more.extend((!d.prebuild.is_empty()).then(|| format!("deno task {}", d.prebuild)));
    more.extend((!d.needs.is_empty()).then(|| format!("needs {}", d.needs.join(", "))));
    let id = d.id.clone();
    rsx! {
        li { class: "row",
            div { class: "grow", b { "{d.name}" } span { class: "muted small", " {d.about}" } p { class: "muted small mono", {more.join(" · ")} } }
            button { r#type: "button", class: "ghost", "aria-label": "Remove {d.name}", title: "Take it off the list. Its files stay.",
                onclick: move |_| said(state().remove_app(id.clone())), "Remove"
            }
        }
    }
}

#[component]
fn AddApp() -> View {
    let form = signal(AppDef::default);
    let extras = signal(String::new);
    let toggle = |list: &mut Vec<String>, all: &[&str], x: &str| {
        let on = !list.iter().any(|y| y == x);
        *list = all
            .iter()
            .filter(|y| if **y == x { on } else { list.iter().any(|z| z == *y) })
            .map(|y| y.to_string())
            .collect();
    };
    let add = move |e: FormEvent| {
        e.prevent_default();
        let f = form.get_untracked();
        let t = |s: &str| s.trim().to_string();
        let d = AppDef {
            id: id_of(&f.name),
            name: t(&f.name),
            repo: t(&f.repo),
            dir: t(&f.dir).trim_end_matches('/').into(),
            about: t(&f.about),
            extras: extras
                .get_untracked()
                .split([' ', ',', '\n'])
                .filter(|x| !x.is_empty())
                .map(String::from)
                .collect(),
            prebuild: t(&f.prebuild),
            ..f
        };
        let r = state().add_app(d);
        if r.is_ok() {
            form.set(AppDef::default());
            extras.set(String::new());
        }
        said(r)
    };
    let ready = memo(move || form.with(|f| !f.name.trim().is_empty() && !f.repo.trim().is_empty()));
    rsx! {
        section { class: "panel",
            h2 { "Add an app" }
            p { class: "muted small", "Any aio or aio-rs app in a git repository. Installing it runs its own build code: add only what you trust." }
            form { onsubmit: add,
                div { class: "cols",
                    Field { label: "Name", Input { "data-t": "add-name", placeholder: "mdview", value: form.with(|f| f.name.clone()), oninput: move |v| form.update(|f| f.name = v) } }
                    Field { label: "Repository", Input { "data-t": "add-repo", placeholder: "https://github.com/you/app", value: form.with(|f| f.repo.clone()), oninput: move |v| form.update(|f| f.repo = v) } }
                    Field { label: "Description", Input { value: form.with(|f| f.about.clone()), oninput: move |v| form.update(|f| f.about = v) } }
                }
                details {
                    summary { "More options" }
                    div { class: "cols",
                        Field { label: "Subfolder", hint: "When the app is not at the top", Input { placeholder: "amui", value: form.with(|f| f.dir.clone()), oninput: move |v| form.update(|f| f.dir = v) } }
                        Field { label: "Extra repositories", hint: "Cloned beside the app", Input { value: extras.get(), oninput: move |v| extras.set(v) } }
                        Field { label: "Build step", hint: "A deno task run before the build", Input { value: form.with(|f| f.prebuild.clone()), oninput: move |v| form.update(|f| f.prebuild = v) } }
                    }
                    fieldset { legend { "Runs on (none ticked: Linux, macOS, Windows)" }
                        for o in OSES {
                            label { key: "{o}", input { r#type: "checkbox", checked: form.with(|f| f.os.iter().any(|x| x == o)), onchange: move |_| form.update(|f| toggle(&mut f.os, &OSES, o)) } {os_label(o)} }
                        }
                    }
                    fieldset { legend { "Needs (installed with the app when missing)" }
                        for n in NEEDS {
                            label { key: "{n}", input { r#type: "checkbox", checked: form.with(|f| f.needs.iter().any(|x| x == n)), onchange: move |_| form.update(|f| toggle(&mut f.needs, &NEEDS, n)) } "{n}" }
                        }
                    }
                }
                button { r#type: "submit", class: "primary", "data-t": "add", disabled: !ready.get(), "Add" }
            }
        }
    }
}
