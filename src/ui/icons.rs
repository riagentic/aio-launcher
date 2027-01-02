//! Inline SVG icons (Lucide shapes) in the text's colour.
use crate::prelude::*;

fn icon(body: View) -> View {
    rsx! {
        svg { width: "20", height: "20", view_box: "0 0 24 24", fill: "none", stroke: "currentColor", stroke_width: "2",
            stroke_linecap: "round", stroke_linejoin: "round", "aria-hidden": "true", {body}
        }
    }
}

pub fn gear() -> View {
    icon(rsx! {
        path { d: "M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z" }
        circle { cx: "12", cy: "12", r: "3" }
    })
}

pub fn refresh() -> View {
    icon(rsx! { path { d: "M21 12a9 9 0 1 1-3-6.7L21 8" } path { d: "M21 3v5h-5" } })
}

pub fn back() -> View {
    icon(rsx! { path { d: "M19 12H5M12 19l-7-7 7-7" } })
}

pub fn search() -> View {
    icon(rsx! { circle { cx: "11", cy: "11", r: "7" } path { d: "m20 20-3.5-3.5" } })
}

/// A layout's icon.
pub fn layout(view: &str) -> View {
    let d = match view {
        "grid" => "M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z",
        "compact" => "M5 5h.01M12 5h.01M19 5h.01M5 12h.01M12 12h.01M19 12h.01M5 19h.01M12 19h.01M19 19h.01",
        _ => "M8 6h13M8 12h13M8 18h13M3 6h.01M3 12h.01M3 18h.01",
    };
    icon(rsx! { path { d: d } })
}

/// The launcher's own mark: assets/icon.svg, flat.
pub fn mark() -> View {
    rsx! {
        svg { class: "mark", width: "26", height: "26", view_box: "0 0 512 512", "aria-hidden": "true",
            rect { width: "512", height: "512", rx: "112", fill: "#161925" }
            rect { x: "96", y: "96", width: "148", height: "148", rx: "36", fill: "#38d9c0" }
            rect { x: "268", y: "96", width: "148", height: "148", rx: "36", fill: "#8b7bff" }
            rect { x: "96", y: "268", width: "148", height: "148", rx: "36", fill: "#4aa3ff" }
            rect { x: "268", y: "268", width: "148", height: "148", rx: "36", fill: "#ff9a52" }
            path { d: "M312 372 L372 312 M326 312 H372 V358", fill: "none", stroke: "#14161f", stroke_width: "22",
                stroke_linecap: "round", stroke_linejoin: "round" }
        }
    }
}
