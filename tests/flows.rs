//! The launcher's jobs from start to end: real git repos, real processes, and stand-ins for
//! the build tools (`am`, `deno`, `ax`) in a sandboxed home.
#![cfg(unix)]
use aio::Handle;
use aio::testing::TestCells;
use aio_launcher::apps::{Action, AppDef, HOST, Run, action_of};
use aio_launcher::io::home;
use aio_launcher::{Launcher, LauncherCalls};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

fn put(at: &Path, text: &str) {
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(at, text).unwrap();
}

fn tool(name: &str, script: &str) {
    use std::os::unix::fs::PermissionsExt;
    let at = home().join(".deno/bin").join(name);
    put(&at, &format!("#!/bin/sh\n{script}\n"));
    std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn git(dir: &Path, args: &[&str]) -> String {
    let id = ["-c", "user.name=t", "-c", "user.email=t@example.org", "-c", "commit.gpgsign=false"];
    let o = Command::new("git").args(id).args(args).current_dir(dir).output().unwrap();
    assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8(o.stdout).unwrap().trim().into()
}

/// One test's launcher, in folders of its own: the tests run side by side in one sandbox.
struct World {
    root: PathBuf,
    h: Handle<Launcher>,
    repo: PathBuf,
    _sandbox: aio::paths::Sandbox,
}

/// A launcher with one aio app, "demo", in a local repo.
fn world(name: &str) -> World {
    let sandbox = aio::paths::sandbox().unwrap();
    let h = Handle::<Launcher>::memory(); // its jobs run in real time, as the app's do
    let (repo, root) = (home().join(name).join("src/demo"), home().join(name).join("apps"));
    put(&repo.join("deno.json"), r#"{"title":"Demo","version":"0.1","aioVersion":"v1.0.28"}"#);
    put(&repo.join("README.md"), "![shot](docs/a.png)");
    put(&repo.join("docs/a.png"), "png");
    put(&repo.join("src/icon.svg"), "<svg/>");
    git(&repo, &["init", "-q", "-b", "main"]);
    commit(&repo, "0.1");
    static TOOLS: std::sync::Once = std::sync::Once::new();
    TOOLS.call_once(|| {
        tool("am", "exit 0");
        tool("deno", BUILD);
    });
    h.set_apps_dir(root.to_string_lossy().into()).unwrap();
    let d = AppDef { id: "demo".into(), name: "Demo".into(), repo: repo.to_string_lossy().into(), ..AppDef::default() };
    h.add_app(d).unwrap();
    World { root, h, repo, _sandbox: sandbox }
}

/// A build: the app is a script that says its version.
const BUILD: &str = r##"[ -f broken ] && { echo "error: does not compile" >&2; exit 1; }
[ -f slow ] && { echo "Compiling slowly"; sleep 60; }
mkdir -p dist; v=$(git rev-list --count HEAD)
say="#!/bin/sh\necho 'demo $v' > opened\n"
if [ "$(uname)" = Darwin ]; then
  file=demo-$v.app.tar.gz; bin=dist/demo.app/Contents/MacOS; mkdir -p $bin
  printf "$say" > $bin/demo; chmod +x $bin/demo; tar -czf dist/$file -C dist demo.app; rm -r dist/demo.app
else
  file=demo-$v.AppImage; printf "$say" > dist/$file; chmod +x dist/$file
fi
printf '{"targets":[{"target":"electron","ok":true,"artifacts":[{"file":"%s"}]}]}' "$file" > dist/manifest.json"##;

fn commit(repo: &Path, version: &str) {
    put(&repo.join("deno.json"), &format!(r#"{{"title":"Demo","version":"{version}","aioVersion":"v1.0.28"}}"#));
    git(repo, &["add", "-A"]);
    git(repo, &["commit", "-q", "--allow-empty", "-m", version]);
}

impl World {
    fn run(&self) -> Run {
        self.h.state().runs.get("demo").cloned().unwrap_or_default()
    }

    /// Until `ok`, in real time: the jobs run real programs.
    fn until(&self, what: &str, ok: impl Fn(&Run) -> bool) -> Run {
        let end = Instant::now() + Duration::from_secs(30);
        loop {
            std::thread::sleep(Duration::from_millis(20));
            let r = self.run();
            if ok(&r) {
                return r;
            }
            assert!(Instant::now() < end, "never {what}: {r:#?}");
        }
    }

    fn install(&self) -> Run {
        self.h.install("demo".into()).unwrap();
        self.until("installed", |r| !r.busy() && !r.commit.is_empty())
    }
}

#[test]
fn an_app_installs_updates_opens_and_goes() {
    let w = world("life");
    let r = w.install();
    assert_eq!(r.error, "");
    assert_eq!((action_of(&r), r.info.version.as_str(), r.info.aio.as_str()), (Action::Open, "0.1", "1.0.28"));
    assert!(r.info.icon.ends_with("src/icon.svg") && r.info.shot.ends_with("docs/a.png"), "{:?}", r.info);

    w.h.open("demo".into()).unwrap();
    aio::rt().block_on(w.h.done("open:demo"));
    assert_eq!(
        std::fs::read_to_string(w.root.join("demo/opened")).unwrap_or_default().trim(),
        "demo 1",
        "{}",
        w.run().error
    );

    commit(&w.repo, "0.2");
    w.h.check().unwrap();
    w.until("an update", |r| action_of(r) == Action::Update);
    w.h.update_all().unwrap();
    let r = w.until("updated", |r| action_of(r) == Action::Open);
    assert_eq!(r.info.version, "0.2");
    assert!(r.artifact.contains("dist/demo-2."), "the whole history came: {}", r.artifact);

    w.h.uninstall("demo".into()).unwrap();
    w.until("gone", |r| !r.busy() && r.commit.is_empty());
    assert!(!w.root.join("demo").exists() && !w.root.join("demo.log").exists());
}

#[test]
fn an_update_that_does_not_build_keeps_the_version_you_had() {
    let w = world("fail");
    let had = w.install();
    put(&w.repo.join("broken"), "");
    commit(&w.repo, "0.2");
    w.h.install("demo".into()).unwrap();
    let r = w.until("failed", |r| !r.busy());
    assert!(r.error.contains("does not compile") && r.error.contains("is kept"), "{}", r.error);
    assert_eq!((&r.commit, &r.artifact, &r.info), (&had.commit, &had.artifact, &had.info));
    assert!(Path::new(&r.artifact).is_file());
    assert_eq!(action_of(&r), Action::Update, "still offered");
}

#[test]
fn a_cancelled_update_goes_back_and_stops_its_programs() {
    let w = world("cancel");
    let had = w.install();
    put(&w.repo.join("slow"), "");
    commit(&w.repo, "0.2");
    w.h.install("demo".into()).unwrap();
    w.until("building", |r| r.step == "Building…");
    let t = Instant::now();
    w.h.cancel("demo".into()).unwrap();
    let r = w.until("back", |r| !r.busy() && !r.artifact.is_empty());
    assert!(t.elapsed() < Duration::from_secs(20), "it did not wait for the build");
    assert_eq!((&r.commit, &r.artifact, r.error.as_str()), (&had.commit, &had.artifact, ""));
}

#[test]
fn a_crash_in_an_update_is_undone_at_the_next_start() {
    let w = world("crash");
    let had = w.install();
    // as a power cut leaves it: the build set aside, the new source checked out
    let (root, clone) = (w.root.clone(), w.root.join("demo"));
    put(&root.join(".prev/demo/commit"), &had.commit);
    std::fs::rename(clone.join("dist"), root.join(".prev/demo/dist")).unwrap();
    commit(&w.repo, "0.2");
    git(&clone, &["pull", "-q"]);
    w.h.scan().unwrap();
    aio::rt().block_on(w.h.done("scan"));
    let r = w.run();
    assert_eq!((&r.commit, &r.artifact, r.info.version.as_str()), (&had.commit, &had.artifact, "0.1"));
    assert_eq!(git(&clone, &["rev-parse", "HEAD"]), had.commit, "its source too");
    assert!(Path::new(&r.artifact).is_file() && !root.join(".prev/demo").exists());
}

/// Put a release with a ready-made build on the demo's repo; `sum`: its checksum, when not the true one.
fn release(w: &World, tag: &str, sum: Option<&str>) {
    let os = if HOST == "darwin" { "macos" } else { "linux" };
    let name = format!("demo-{tag}-{os}-{}.tar.gz", if cfg!(target_arch = "aarch64") { "arm64" } else { "x64" });
    let made = w.repo.parent().unwrap().join(tag);
    put(&made.join("demo/demo"), &format!("#!/bin/sh\necho 'ready {tag}' > opened\n"));
    let pack = format!("chmod +x demo/demo && tar -czf {name} demo");
    assert!(Command::new("sh").args(["-c", &pack]).current_dir(&made).status().unwrap().success());
    let real: String =
        Sha256::digest(std::fs::read(made.join(&name)).unwrap()).iter().map(|x| format!("{x:02x}")).collect();
    let json = serde_json::json!({"tag_name": tag, "published_at": "2026-12-01T00:00:00Z", "assets": [{
        "name": name, "browser_download_url": made.join(&name),
        "digest": format!("sha256:{}", sum.unwrap_or(&real)),
    }]});
    put(&w.repo.join("release.json"), &json.to_string());
}

#[test]
fn a_ready_made_build_installs_without_a_build_and_updates_by_release() {
    let w = world("ready");
    release(&w, "v1.0.0", None);
    let r = w.install();
    assert_eq!((r.error.as_str(), r.commit.as_str(), r.info.version.as_str()), ("", "release:v1.0.0", "1.0.0"));
    assert!(!w.root.join("demo/.git").exists(), "nothing was cloned");
    w.h.open("demo".into()).unwrap();
    aio::rt().block_on(w.h.done("open:demo"));
    assert_eq!(
        std::fs::read_to_string(w.root.join("demo/opened")).unwrap_or_default().trim(),
        "ready v1.0.0",
        "{}",
        w.run().error
    );

    commit(&w.repo, "9.9"); // a commit is no update of a release
    w.h.check().unwrap();
    aio::rt().block_on(w.h.done("check"));
    assert_eq!(action_of(&w.run()), Action::Open);
    release(&w, "v1.1.0", None);
    w.h.check().unwrap();
    w.until("an update", |r| action_of(r) == Action::Update);
    w.h.update_all().unwrap();
    let r = w.until("updated", |r| action_of(r) == Action::Open);
    assert_eq!((r.commit.as_str(), r.info.version.as_str()), ("release:v1.1.0", "1.1.0"));

    w.h.scan().unwrap();
    aio::rt().block_on(w.h.done("scan"));
    assert_eq!((&w.run().commit, &w.run().artifact), (&r.commit, &r.artifact), "the next start finds it");
    w.h.uninstall("demo".into()).unwrap();
    w.until("gone", |r| !r.busy() && r.commit.is_empty());
    assert!(!w.root.join("demo").exists());
}

#[test]
fn a_download_with_another_checksum_is_refused_and_the_old_one_stays() {
    let w = world("sum");
    release(&w, "v1.0.0", None);
    let had = w.install();
    release(&w, "v1.1.0", Some(&"0".repeat(64)));
    w.h.install("demo".into()).unwrap();
    let r = w.until("refused", |r| !r.busy());
    assert!(r.error.contains("does not match its checksum"), "{}", r.error);
    assert_eq!((&r.commit, &r.artifact), (&had.commit, &had.artifact));
    assert!(Path::new(&r.artifact).is_file());
}

#[test]
fn an_app_moves_between_its_release_and_its_source() {
    let w = world("switch");
    release(&w, "v1.0.0", None);
    w.h.set_from_source(true).unwrap();
    let r = w.install();
    assert!(r.error.is_empty() && r.commit.len() == 40, "built here: {r:#?}");
    w.h.switch("demo".into(), false).unwrap();
    let r = w.until("ready-made", |r| !r.busy());
    assert_eq!((r.commit.as_str(), r.error.as_str()), ("release:v1.0.0", ""));

    // back to the source, which does not build: the ready-made one stays
    put(&w.repo.join("broken"), "");
    commit(&w.repo, "0.2");
    w.h.switch("demo".into(), true).unwrap();
    let r = w.until("failed", |r| !r.busy());
    assert!(r.error.contains("does not compile") && r.error.contains("is kept"), "{}", r.error);
    assert!(r.commit == "release:v1.0.0" && Path::new(&r.artifact).is_file());

    std::fs::remove_file(w.repo.join("broken")).unwrap();
    commit(&w.repo, "0.3");
    w.h.switch("demo".into(), true).unwrap();
    let r = w.until("built", |r| !r.busy());
    assert_eq!((r.commit.len(), r.info.version.as_str(), r.error.as_str()), (40, "0.3", ""));
    assert!(!w.root.join(".prev/demo").exists());
}

#[test]
fn a_folder_with_other_files_is_never_taken_over() {
    let w = world("folder");
    let dir = home().join("folder/documents");
    put(&dir.join("letter.txt"), "dear");
    w.h.set_apps_dir(dir.to_string_lossy().into()).unwrap();
    w.h.install("demo".into()).unwrap();
    let r = w.until("refused", |r| !r.busy() && !r.error.is_empty());
    assert!(r.error.contains("not empty"), "{}", r.error);
    assert_eq!(std::fs::read_to_string(dir.join("letter.txt")).unwrap(), "dear");
    assert!(w.h.set_apps_dir("relative/dir".into()).is_err());
}

#[test]
fn an_app_for_another_system_is_refused() {
    let w = world("other");
    let other = if HOST == "linux" { "windows" } else { "linux" };
    let d =
        AppDef { id: "x".into(), name: "X".into(), repo: "/src/x".into(), os: vec![other.into()], ..AppDef::default() };
    w.h.add_app(d).unwrap();
    assert!(w.h.install("x".into()).unwrap_err().why.contains("does not run on this system"));
}

#[test]
fn the_build_cache_is_measured_and_cleaned() {
    let w = world("cache");
    put(&w.root.join(".target/release/x.o"), &"x".repeat(5000));
    w.h.measure().unwrap();
    aio::rt().block_on(w.h.done("cache"));
    assert_eq!(w.h.state().cache, Some(5000));
    w.h.clean_cache().unwrap();
    aio::rt().block_on(w.h.done("cache"));
    assert_eq!(w.h.state().cache, Some(0));
    assert!(!w.root.join(".target").exists());
}

/// What the aio (Deno) launcher v0.1 to v0.3 saved opens here with its list and folder.
#[test]
fn the_aio_launchers_settings_come_along() {
    let mut t = TestCells::new();
    let mine = serde_json::json!({"id":"mine","name":"Mine","repo":"https://example.org/mine","dir":"","about":""});
    let vju = serde_json::json!({"id":"amui","name":"amui","repo":"https://github.com/riagentic/aio","dir":"amui","about":"old words"});
    let h = t.saved::<Launcher>(1, serde_json::json!({"registry":[mine, vju],"appsDir":"/srv/apps"})).unwrap();
    let s = h.state();
    assert_eq!(s.apps_dir, "/srv/apps");
    assert_eq!((s.registry[0].id.as_str(), s.registry[1].about.as_str()), ("mine", "aio app manager"));
    assert!(!s.registry.iter().any(|d| d.id == "mdview"), "in v2's list, removed there by the user");
    assert!(s.registry.iter().any(|d| d.id == "skyhawk"), "new since");
    assert_eq!((s.view.as_str(), s.sort.as_str()), ("grid", "name"));
}

/// A field renamed or removed by mistake fails here, not in a release.
#[test]
fn the_saved_shape_is_as_kept() {
    aio::testing::saved_shape("saved-shape.json").cell::<Launcher>().check();
}
