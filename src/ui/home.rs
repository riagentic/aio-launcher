//! The apps: what the machine still needs, the toolbar, one card per app.
use super::{card::Card, icons, said};
use crate::Link;
use crate::apps::{Run, SORTS, Show, VIEWS, has_update, view_of};
use crate::prelude::*;
use aio::kit::use_global_key;
use std::rc::Rc;

/// The search and the filter, kept while the settings show.
static QUERY: Global<String> = Global::new(String::new);
static SHOW: Global<Show> = Global::new(Show::default);

#[component]
pub fn Home() -> View {
    let (list, runs) = (part(|l| &l.registry), part(|l| &l.runs));
    let (view, sort) = (part(|l| &l.view), part(|l| &l.sort));
    let zoom = signal(String::new);
    let empty = memo(move || list.with(Vec::is_empty));
    let ids = memo(move || list.with(|l| runs.with(|r| view_of(l, r, &QUERY.get(), SHOW.get(), &sort.get()))));
    rsx! {
        Setup {}
        if empty.get() {
            p { class: "muted empty", "No apps in the list. Add some in " Link { to: "/settings", "Settings" } "." }
        } else {
            Toolbar {}
            if ids.with(Vec::is_empty) {
                div { class: "empty", "data-t": "none",
                    p { class: "muted", "No app matches." }
                    button { r#type: "button", onclick: |_| { QUERY.set(String::new()); SHOW.set(Show::All) }, "Show all apps" }
                }
            }
            div { class: "apps {view}", "data-t": "apps",
                for id in ids.get() { Card { key: "{id}", id: id.clone(), onzoom: move |src| zoom.set(src) } }
            }
        }
        if !zoom.with(String::is_empty) { Lightbox { src: zoom.get(), onclose: move |_| zoom.set(String::new()) } }
    }
}

#[component]
fn Toolbar() -> View {
    let (list, runs) = (part(|l| &l.registry), part(|l| &l.runs));
    let (view, sort) = (part(|l| &l.view), part(|l| &l.sort));
    let field = signal(|| None::<Rc<MountedData>>);
    let focus = move || {
        spawn(async move {
            if let Some(el) = field.get_untracked() {
                _ = el.set_focus(true).await;
            }
        });
    };
    use_global_key("/", move |e| {
        e.prevent_default();
        focus()
    });
    use_global_key("mod+f", move |_| focus());
    let count = move |s: Show| {
        let none = Run::default();
        list.with(|l| runs.with(|r| l.iter().filter(|d| s.takes(d, r.get(&d.id).unwrap_or(&none))).count()))
    };
    let updates = memo(move || {
        let none = Run::default();
        list.with(|l| runs.with(|r| l.iter().filter(|d| has_update(d, r.get(&d.id).unwrap_or(&none))).count()))
    });
    rsx! {
        div { class: "toolbar",
            div { class: "chips", role: "group", "aria-label": "Show",
                for (s, label) in Show::ALL {
                    button { key: "{label}", r#type: "button", class: "chip", "aria-pressed": if SHOW.get() == s { "true" } else { "false" },
                        onclick: move |_| SHOW.set(s), "{label} " b { {count(s).to_string()} }
                    }
                }
            }
            span { class: "grow" }
            if updates.get() > 0 {
                button { r#type: "button", class: "warn", "data-t": "update-all", onclick: |_| said(crate::launcher().update_all()),
                    "Update all ({updates})"
                }
            }
            label { class: "find",
                {icons::search()}
                input { r#type: "search", "data-t": "search", "aria-label": "Search apps", placeholder: "Search ( / )", value: "{QUERY}",
                    onmounted: move |e| *field.write() = Some(e.data()),
                    oninput: |e| QUERY.set(e.value()),
                    onkeydown: |e: KeyboardEvent| if e.key() == Key::Escape { QUERY.set(String::new()) }
                }
            }
            select { "data-t": "sort", "aria-label": "Sort apps", onchange: |e| said(crate::launcher().set_sort(e.value())),
                for (v, label) in SORTS { option { key: "{v}", value: v, selected: sort.with(|s| s == v), "{label}" } }
            }
            div { class: "seg", role: "group", "aria-label": "Layout",
                for (v, label) in VIEWS {
                    button { key: "{v}", r#type: "button", "data-t": "view-{v}", "aria-label": label, title: label,
                        "aria-pressed": if view.with(|x| x == v) { "true" } else { "false" },
                        onclick: move |_| said(crate::launcher().set_view(v.into())), {icons::layout(v)}
                    }
                }
            }
        }
    }
}

/// A screenshot, full size.
#[component]
fn Lightbox(src: String, onclose: EventHandler<()>) -> View {
    rsx! {
        div { class: "lightbox", role: "dialog", "aria-modal": "true", "aria-label": "Screenshot", tabindex: "0", "data-t": "zoom",
            onmounted: |e| { let el = e.data(); spawn(async move { _ = el.set_focus(true).await; }); },
            onkeydown: move |e: KeyboardEvent| if matches!(e.key(), Key::Escape | Key::Enter) { onclose.call(()) },
            onclick: move |_| onclose.call(()),
            img { src: "{src}", alt: "Screenshot" }
        }
    }
}

/// First run: one button installs the tools apps are built with.
#[component]
fn Setup() -> View {
    let (missing, step, error) = (part(|l| &l.missing), part(|l| &l.setup_step), part(|l| &l.setup_error));
    let any =
        memo(move || !missing.with(Vec::is_empty) || !step.with(String::is_empty) || !error.with(String::is_empty));
    let names = move || missing.with(|m| m.iter().map(|m| m.tool.as_str()).collect::<Vec<_>>().join(", "));
    rsx! {
        if any.get() {
            section { class: "setup", role: "alert", "data-t": "setup",
                if !step.with(String::is_empty) {
                    p { class: "busy", "{step}" }
                } else if missing.with(Vec::is_empty) {
                    button { r#type: "button", onclick: |_| said(crate::launcher().dismiss_setup()), "Dismiss" }
                } else {
                    div { class: "row",
                        div { class: "grow",
                            b { "Some apps are built on your computer" }
                            p { class: "muted", "That still needs: " {names()} ". Apps marked “Ready-made” install without it." }
                        }
                        button { r#type: "button", class: "primary", "data-t": "setup-go",
                            onclick: |_| said(crate::launcher().install_tools()), "Install"
                        }
                    }
                    details {
                        summary { "Or install by hand" }
                        for m in missing.get() { p { key: "{m.tool}", "{m.tool}: " code { "{m.how}" } } }
                    }
                }
                if !error.with(String::is_empty) { pre { class: "error", "{error}" } }
            }
        }
    }
}
