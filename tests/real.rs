//! Real apps from the internet, on this computer: run by hand or by the `check` workflow, never by
//! `cargo test` alone. It installs missing tools in your home, so give it a home of its own:
//!
//! `HOME=/tmp/h REAL="vju calcaio:source" cargo test --test real -- --ignored --nocapture`
//!
//! `REAL`: app ids, `:source` builds one here; `ready` = every app with a ready-made build.
use aio::Handle;
use aio_launcher::apps::{HOST, runs_on, tag_of};
use aio_launcher::{Launcher, LauncherCalls};
use std::time::{Duration, Instant};

fn until(h: &Handle<Launcher>, minutes: u64, what: &str, ok: impl Fn(&Launcher) -> bool) {
    let end = Instant::now() + Duration::from_secs(minutes * 60);
    while !ok(&h.state()) {
        assert!(Instant::now() < end, "never {what}");
        std::thread::sleep(Duration::from_millis(200));
    }
}

#[test]
#[ignore = "installs real apps: see the top of this file"]
fn real_apps_install_and_open() {
    let want = std::env::var("REAL").expect("REAL names the apps");
    let h = Handle::<Launcher>::memory();
    h.boot().unwrap(); // fills the list, then checks
    until(&h, 3, "checked", |l| l.checked_at > 0);
    let l = h.state();
    let ids: Vec<(String, bool)> = if want == "ready" {
        l.registry
            .iter()
            .filter(|d| l.runs.get(&d.id).is_some_and(|r| !r.release.is_empty()))
            .map(|d| (d.id.clone(), false))
            .collect()
    } else {
        want.split_whitespace()
            .map(|w| w.split_once(':').map_or((w.into(), false), |(id, _)| (id.into(), true)))
            .collect()
    };
    println!("{} apps; tools missing: {:?}", ids.len(), l.missing.iter().map(|m| &m.tool).collect::<Vec<_>>());
    if ids.iter().any(|(_, source)| *source) && !l.missing.is_empty() {
        h.install_tools().unwrap();
        until(&h, 15, "set up", |l| l.setup_step.is_empty());
        if !h.state().setup_error.is_empty() {
            println!(
                "{}",
                std::fs::read_to_string(aio_launcher::io::tools_dir().join("setup.log")).unwrap_or_default()
            );
        }
        assert_eq!((h.state().setup_error.as_str(), h.state().missing.len()), ("", 0));
    }
    let mut bad = vec![];
    for (id, source) in ids {
        let d = l.registry.iter().find(|d| d.id == id).expect("an app of the list");
        if !runs_on(d, HOST) {
            println!("- {id}: not for this system");
            continue;
        }
        let t = Instant::now();
        if source {
            h.switch(id.clone(), true).unwrap()
        } else {
            h.install(id.clone()).unwrap()
        }
        until(&h, 40, "installed", |l| !l.runs[&id].busy());
        let r = h.state().runs[&id].clone();
        let took = t.elapsed().as_secs();
        if r.artifact.is_empty() || tag_of(&r.commit).is_none() != source {
            println!("✗ {id}: {} {} in {took} s", r.commit, r.error);
            bad.push(id);
            continue;
        }
        // what it calls may need a password here: said, not a failure of the install
        println!("✓ {id} {} installed in {took} s {}", r.commit, r.error);
        h.open(id.clone()).unwrap();
        aio::rt().block_on(h.done(&format!("open:{id}")));
        match h.state().runs[&id].error.as_str() {
            e if e == r.error || e.is_empty() => println!("  opened"),
            e => {
                println!("  ✗ did not open: {e}");
                bad.push(id);
            }
        }
    }
    assert!(bad.is_empty(), "failed: {bad:?}");
}
