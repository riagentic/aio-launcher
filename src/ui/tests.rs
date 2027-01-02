use crate::App;
use crate::apps::{AppDef, Info, Run};
use crate::launcher::{Checked, Found, LauncherCalls, Missing};
use aio::testing::{Mount, TestUi};

fn install(l: &aio::Source<crate::Launcher>, id: &str, f: impl FnOnce(&mut Found)) {
    let mut found = Found { commit: "a".into(), artifact: "/x".into(), ..Found::default() };
    found.info = Info {
        rev: "a".into(),
        version: "0.3".into(),
        aio: "1.0.28".into(),
        date: "2026-10-25T00:00:00Z".into(),
        ..Info::default()
    };
    f(&mut found);
    l.found(id.into(), crate::io::default_root().to_string_lossy().into(), found).unwrap();
}

fn newer(l: &aio::Source<crate::Launcher>, id: &str) {
    let latest = Some(Info { rev: "b".into(), version: "0.4".into(), ..Info::default() });
    let c = Checked { head: "b".into(), latest, ..Checked::default() };
    l.checked_one(id.into(), crate::io::default_root().to_string_lossy().into(), c).unwrap();
}

/// The window on a launcher that started: the catalog is its list.
fn opened(m: Mount) -> TestUi {
    let mut ui = m.app(App);
    ui.run(|| crate::HANDLE.read_untracked().boot().unwrap());
    ui
}

/// calcaio is here and newest, gt has an update, all others are not installed.
fn app() -> TestUi {
    let mut ui = opened(Mount::default().size(1240, 6000));
    ui.run(|| {
        let l = crate::HANDLE.read_untracked();
        install(&l, "calcaio", |_| {});
        install(&l, "gt", |_| {});
        newer(&l, "gt");
    });
    ui
}

#[test]
fn each_card_says_what_its_button_does() {
    let ui = app();
    assert_eq!(ui.count(".app"), 28);
    assert_eq!(ui.text("go-calcaio"), "Open");
    assert_eq!(ui.text("go-gt"), "Update to v0.4");
    assert_eq!(ui.text("go-vju"), "Install");
    assert!(ui.text("app-gt").contains("v0.3 → v0.4"), "{}", ui.text("app-gt"));
    assert!(ui.text("app-calcaio").contains("Updated 25 Oct 2026"));
    assert_eq!(ui.text("count"), "2 of 28 apps installed");
    assert_eq!(ui.text("update-all"), "Update all (1)");
}

#[test]
fn search_filters_and_layout_narrow_the_list() {
    let mut ui = app();
    ui.press("window", "/");
    assert_eq!((ui.focused().as_deref(), ui.value("search").as_str()), (Some("search"), ""));
    ui.type_text("search", "globe");
    assert_eq!(ui.count(".app"), 1);
    ui.press("search", "Escape");
    assert_eq!(ui.count(".app"), 28);
    ui.click("css=.chip:nth-child(2)");
    assert_eq!(ui.count(".app"), 2);
    ui.type_text("search", "zzz");
    assert!(ui.present("none"));
    ui.click("ShowAllAppsButton");
    assert_eq!(ui.count(".app"), 28);
    ui.click("view-list");
    assert_eq!(ui.count(".apps.list"), 1);
    ui.select("sort", "status");
    assert_eq!(ui.attr("css=.app:first-child", "data-t").as_deref(), Some("app-gt"), "updates first");
}

#[test]
fn a_job_shows_its_step_and_an_error_stays_until_dismissed() {
    let mut ui = app();
    ui.run(|| {
        let l = crate::HANDLE.read_untracked();
        install(&l, "spacy", |f| f.lacks = vec!["ffmpeg".into()]);
        l.ended("gt".into(), "git fetch failed:\nno network".into()).unwrap();
    });
    assert_eq!(ui.text("fix-spacy"), "Fix");
    assert!(ui.text("app-gt").contains("no network"));
    ui.click("DismissTheErrorOfGlobeButton");
    assert!(!ui.text("app-gt").contains("no network"));
}

/// The card was drawn as not installed: its button and menu act on what it is now.
#[test]
fn a_card_acts_on_what_it_is_now() {
    let mut ui = app();
    ui.click("go-calcaio");
    ui.until_contains("app-calcaio", "its build is missing");
}

#[test]
fn a_card_offers_the_other_way_an_app_can_come() {
    let mut ui = app();
    ui.run(|| {
        let l = crate::HANDLE.read_untracked();
        let c = Checked { head: "a".into(), release: "v1.0.0".into(), ..Checked::default() };
        let root = crate::io::default_root().to_string_lossy().into_owned();
        l.checked_one("calcaio".into(), root.clone(), c.clone()).unwrap();
        l.checked_one("vju".into(), root, c).unwrap();
    });
    assert!(ui.text("app-vju").contains("Ready-made"));
    ui.click("app-calcaio/menuTrigger");
    assert!(ui.present("ready"), "built here: the ready-made one");
    ui.press("ready", "Escape");
    ui.wait(std::time::Duration::from_millis(200));
    ui.click("app-vju/menuTrigger");
    assert!(ui.present("source"));
}

/// A card low in a small window: the whole menu shows, not its first lines.
#[test]
fn a_menu_stays_inside_the_window() {
    let (w, h) = (900, 640);
    let mut ui = opened(Mount::default().size(w, h));
    for id in ["amui", "aipro"] {
        ui.click(&format!("app-{id}/menuTrigger"));
        ui.wait(std::time::Duration::from_millis(200));
        let r = ui.rect("css=.aio-menu__list");
        assert!(r.y >= 0.0 && r.y + r.height <= h as f64 && r.x >= 0.0 && r.x + r.width <= w as f64, "{id}: {r:?}");
        ui.press("readme", "Escape");
        ui.wait(std::time::Duration::from_millis(200));
    }
}

#[test]
fn uninstall_asks_first() {
    let mut ui = app();
    ui.click("app-calcaio/menuTrigger");
    ui.click("uninstall");
    ui.wait(std::time::Duration::from_millis(200));
    assert!(ui.present("confirmOk"));
    let focus = ui.focused();
    assert_ne!(focus.as_deref(), Some("app-calcaio/menuTrigger"), "the question has the keyboard");
    ui.click("confirmCancel");
    assert_eq!(ui.text("go-calcaio"), "Open");
}

#[test]
fn the_first_run_offers_the_missing_tools() {
    let mut ui = app();
    assert!(ui.absent("setup"));
    ui.run(|| _ = crate::HANDLE.read_untracked().tools(vec![Missing { tool: "git".into(), how: "get git".into() }]));
    assert!(ui.text("setup").contains("That still needs: git"));
    assert!(ui.present("setup-go"));
}

#[test]
fn settings_add_remove_and_bring_back() {
    let mut ui = app();
    ui.click("SettingsLink");
    ui.type_text("add-name", "My App");
    assert!(ui.disabled("add"));
    ui.type_text("add-repo", "nonsense");
    ui.click("add");
    assert_eq!(ui.run(aio::kit::toasts).len(), 1, "a bad address is said");
    ui.set_value("add-repo", "https://example.org/my-app");
    ui.click("add");
    assert!(ui.run(|| crate::launcher().registry.iter().any(|d: &AppDef| d.id == "my-app")));
    ui.click("RemoveVjuButton");
    ui.click("back-vju");
    assert!(ui.run(|| crate::launcher().registry.iter().any(|d| d.id == "vju")));
    ui.click("BackToAppsLink");
    assert!(ui.present("app-my-app"));
}

#[test]
fn a_new_launcher_is_offered_and_taken() {
    use aio::update::{Found, Offer};
    let offer = Offer { version: "0.5.1".into(), notes: "Faster".into(), ..Offer::default() };
    let u = aio_shell::update::stub("0.4.1", Found::Offer(offer));
    let mut ui = app();
    assert!(ui.absent("self"));
    ui.click("check");
    // the check runs on the page's own runtime: only a page that is driven gets it done
    let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while u.busy("check") {
        assert!(std::time::Instant::now() < end, "the check ends");
        ui.wait(std::time::Duration::from_millis(20));
    }
    ui.wait(std::time::Duration::from_millis(700));
    assert_eq!(ui.text("self"), "Update launcher to v0.5.1");
    ui.click("self");
    ui.wait(std::time::Duration::from_millis(700));
    assert!(ui.absent("self"), "it restarts");
}

#[test]
fn people_can_read_and_reach_everything() {
    for dark in [false, true] {
        let m = Mount::default().size(1240, 6000);
        let mut ui = opened(if dark { m.dark() } else { m });
        ui.run(|| {
            let l = crate::HANDLE.read_untracked();
            install(&l, "gt", |f| f.lacks = vec!["mtr".into()]);
            newer(&l, "gt");
            _ = l.ended("gt".into(), "it failed".into());
        });
        assert_eq!(ui.contrast(), Vec::<String>::new(), "dark: {dark}");
        assert_eq!(ui.a11y(), Vec::<String>::new());
        ui.click("SettingsLink");
        assert_eq!(ui.contrast(), Vec::<String>::new(), "settings, dark: {dark}");
        assert_eq!(ui.a11y(), Vec::<String>::new());
    }
}

#[test]
fn an_idle_run_is_not_busy() {
    assert!(!Run::default().busy());
}
