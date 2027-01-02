//! An app's source on this disk: cloned, moved to its newest commit, built, put back, removed.
use super::{Extra, Log, Res, clear, default_root, held, names, off, release, remove, run, sh, tail};
use crate::apps::{AppDef, HOST, pick_artifact, sources_of};
use std::path::{Path, PathBuf};

pub fn work_of(root: &Path, d: &AppDef) -> PathBuf {
    if d.dir.is_empty() { root.join(&d.id) } else { root.join(&d.id).join(&d.dir) }
}

pub fn log_of(root: &Path, d: &AppDef) -> Log {
    Log { file: root.join(format!("{}.log", d.id)), id: Some(d.id.clone()) }
}

pub fn read(at: &Path) -> Option<String> {
    std::fs::read_to_string(at).ok()
}

pub fn read_json(at: &Path) -> Option<serde_json::Value> {
    serde_json::from_str(&read(at)?).ok()
}

pub fn read_toml(at: &Path) -> Option<toml::Table> {
    read(at)?.parse().ok()
}

/// aio.toml's `[app]` string `key`.
pub fn app_key(work: &Path, key: &str) -> Option<String> {
    Some(read_toml(&work.join("aio.toml"))?.get("app")?.get(key)?.as_str()?.to_string())
}

pub fn is_rs(work: &Path) -> bool {
    work.join("aio.toml").is_file()
}

/// An aio-rs program for the terminal: no window to bundle, plain cargo builds it.
pub fn is_terminal(work: &Path) -> bool {
    app_key(work, "mode").as_deref() == Some("cli")
}

const MARK: &str = ".aio-launcher";

/// Clones are reset and deleted only inside a folder the launcher owns: marked, or empty when first used.
pub fn own(root: &Path) -> Res {
    if root.join(MARK).exists() {
        return Ok(());
    }
    // the check before the first install keeps pictures there already
    if names(root).iter().any(|n| n != ".media") && root != default_root() {
        return Err(format!("{} is not empty and not an AIO Launcher folder: choose an empty one", root.display()));
    }
    super::write(&root.join(MARK), "Managed by AIO Launcher: app clones here are reset and deleted.\n")
}

/// The newest commits: the HEADs of every repo the app needs, space-joined.
pub async fn remote_head(d: &AppDef) -> Res<String> {
    let mut heads = vec![];
    for (repo, _) in sources_of(d) {
        if aio::paths::in_sandbox() && !repo.starts_with('/') {
            return Err("a test reaches no network".into());
        }
        let r = run("git", &["ls-remote", "--", repo, "HEAD"], &super::home(), &Extra::default(), None).await?;
        let head = r.out.split_whitespace().next().filter(|_| r.ok).map(str::to_string);
        heads.push(head.ok_or_else(|| {
            let end = tail(&r.all, 2);
            super::git_why(&r.all).unwrap_or(if end.is_empty() { format!("{repo} has no HEAD") } else { end })
        })?);
    }
    Ok(heads.join(" "))
}

/// The checked-out commits ("" = not all there).
pub async fn local_head(root: &Path, d: &AppDef) -> String {
    if let Some(r) = release::installed(&root.join(&d.id)) {
        return release::commit(&r);
    }
    let mut heads = vec![];
    for (_, dir) in sources_of(d) {
        let at = root.join(dir);
        if !at.join(".git").exists() {
            return String::new(); // git would answer for a repo around it
        }
        match run("git", &["rev-parse", "HEAD"], &at, &Extra::default(), None).await {
            Ok(r) if r.ok => heads.push(r.out),
            _ => return String::new(),
        }
    }
    heads.join(" ")
}

/// Clone each repo, or move its clone to the remote HEAD. All commits come, without old
/// files: apps count their commits for their version.
pub async fn fetch(root: &Path, d: &AppDef) -> Res<String> {
    own(root)?;
    let (log, x) = (log_of(root, d), Extra::default());
    for (repo, dir) in sources_of(d) {
        let at = root.join(dir);
        let git = |args: Vec<&'static str>| {
            let (at, log, x) = (at.clone(), log.clone(), x.clone());
            async move { sh("git", &args, &at, &log, &format!("git {}", args[0]), &x).await }
        };
        if at.join(".git").exists() {
            // a leftover clone of a removed app may point elsewhere
            sh("git", &["remote", "set-url", "origin", repo], &at, &log, "git remote", &x).await?;
            let shallow = at.join(".git/shallow").exists();
            let more: &[&str] = if shallow { &["--unshallow"] } else { &[] };
            git([&["fetch", "--filter=tree:0"], more, &["origin", "HEAD"]].concat()).await?;
            git(vec!["reset", "--hard", "FETCH_HEAD"]).await?;
        } else {
            clear(&at).await?; // half a clone
            let to = at.to_string_lossy().into_owned();
            sh("git", &["clone", "--filter=tree:0", "--", repo, &to], root, &log, "git clone", &x).await?;
        }
    }
    let head = local_head(root, d).await;
    if head.is_empty() { Err("git left no commit to build".into()) } else { Ok(head) }
}

/// Build the app; what opens it. `x` = the environment its compilers need.
pub async fn build(root: &Path, d: &AppDef, x: &Extra) -> Res<PathBuf> {
    let (work, log) = (work_of(root, d), log_of(root, d));
    if is_rs(&work) {
        if !d.prebuild.is_empty() {
            return Err("a build step is a deno task: aio-rs apps have none".into());
        }
        let id = app_key(&work, "id").ok_or("its aio.toml names no [app] id")?;
        if is_terminal(&work) {
            cargo_build(root, &work, &id, &log, x).await?
        } else {
            ax_build(root, &work, &id, &log, x).await?
        }
    } else {
        deno_build(&work, d, &log, x).await?;
    }
    let at = artifact_of(&work).ok_or("the build finished but left nothing to open")?;
    Ok(at)
}

/// The build folder of the aio-rs app in `work`. Of the launcher's own: ax's shared one refuses a
/// second checkout of an app. One per aio-rs version: their prebuilt parts do not mix.
fn target_of(root: &Path, work: &Path) -> PathBuf {
    let kind = if is_terminal(work) { "terminal".into() } else { format!("aio-rs-{}", pin_of(work)) };
    root.join(".target").join(kind)
}

/// The aio-rs version the app in `work` is built with.
pub fn pin_of(work: &Path) -> String {
    crate::apps::rs_info(&toml::Table::new(), read_toml(&work.join("Cargo.toml")).as_ref()).aio
}

/// Delete the build folders no installed app of `all` builds in any more.
pub async fn prune(root: &Path, all: &[AppDef]) {
    let used: Vec<PathBuf> = all
        .iter()
        .map(|d| work_of(root, d))
        .filter(|w| is_rs(w) && release::installed(w).is_none())
        .map(|w| target_of(root, &w))
        .collect();
    for old in names(&root.join(".target")).iter().map(|n| root.join(".target").join(n)).filter(|p| !used.contains(p)) {
        _ = clear(&old).await;
    }
}

async fn ax_build(root: &Path, work: &Path, id: &str, log: &Log, x: &Extra) -> Res {
    let mut x = x.clone();
    let target = target_of(root, work).to_string_lossy().into_owned();
    x.vars.extend([("AIORT_TARGET_DIR".into(), target), ("AIORT_OUTPUT".into(), "text".into())]);
    // named: a repo may hold several programs; the bundle alone, whatever else the app ships
    sh("ax", &["build", id, "--targets", "desktop"], work, log, "ax build", &x).await.map(drop)
}

async fn cargo_build(root: &Path, work: &Path, id: &str, log: &Log, x: &Extra) -> Res {
    let target = target_of(root, work);
    let dir = target.to_string_lossy().into_owned();
    let args = ["build", "--release", "--locked", "--workspace", "--bin", id, "--target-dir", &dir];
    sh("cargo", &args, work, log, "cargo build", x).await?;
    let exe = format!("{id}{}", std::env::consts::EXE_SUFFIX);
    let (from, dist) = (target.join("release").join(&exe), work.join("dist"));
    let to = dist.join(&exe);
    off(move || {
        // a new file under the old name: the one that runs now stays as it is
        let part = dist.join(format!("{exe}.part"));
        std::fs::create_dir_all(&dist)
            .and_then(|_| std::fs::copy(&from, &part))
            .and_then(|_| std::fs::rename(&part, &to))
    })
    .await?
    .map_err(|e| format!("the built program could not be kept: {e}"))
}

/// `am fix` links aio (and installs Electron for an offline app), then the app's own build task.
async fn deno_build(work: &Path, d: &AppDef, log: &Log, x: &Extra) -> Res {
    let cfg = read_json(&work.join("deno.json")).ok_or("no deno.json or aio.toml: not an aio app")?;
    // an online app starts from the shared Electron: its build needs none of its own
    let online = cfg["build"]["electronRuntime"] == "online";
    let fix: &[&str] = if online { &["fix", "--no-download"] } else { &["fix"] };
    sh("am", fix, work, log, "am fix", x).await?;
    if !d.prebuild.is_empty() {
        sh("deno", &["task", &d.prebuild], work, log, &format!("deno task {}", d.prebuild), x).await?;
    }
    // not `compile`: its default target is per app
    let make = || sh("deno", &["task", "build", "--targets=electron"], work, log, "deno task build", x);
    match make().await {
        // Apple's disk-image tool fails now and then ("No space left" with plenty): once more settles it
        Err(e) if HOST == "darwin" && e.contains("hdiutil: ") => make().await.map(drop),
        r => r.map(drop),
    }
}

/// What opens the built app: the file its build manifest names, or a terminal program.
pub fn artifact_of(work: &Path) -> Option<PathBuf> {
    let dist = work.join("dist");
    if let Some(r) = release::installed(work) {
        return Some(dist.join(r.file)).filter(|p| p.is_file());
    }
    if is_terminal(work) {
        let exe = format!("{}{}", app_key(work, "id")?, std::env::consts::EXE_SUFFIX);
        return Some(dist.join(exe)).filter(|p| p.is_file());
    }
    let all = names(&dist);
    let name =
        all.iter().find(|n| *n == "manifest.json").or_else(|| all.iter().find(|n| n.ends_with(".manifest.json")))?;
    let m = read_json(&dist.join(name))?;
    let targets = m["targets"].as_array()?.iter().filter(|t| {
        let kind = t["target"].as_str().unwrap_or("");
        t["ok"] == true && ["electron", "desktop", "appimage"].iter().any(|k| kind.starts_with(k))
    });
    let files: Vec<&str> = targets
        .flat_map(|t| t["artifacts"].as_array().into_iter().flatten())
        .filter_map(|a| a["file"].as_str())
        .filter(|f| dist.join(f).is_file())
        .collect();
    pick_artifact(&files, HOST).map(|f| dist.join(f))
}

/// The working build, set aside while a new one is made.
fn kept(root: &Path, d: &AppDef) -> PathBuf {
    root.join(".prev").join(&d.id)
}

/// Move the app's whole folder aside: another kind of install takes its place. [`restore`] puts it back.
pub async fn set_aside(root: &Path, d: &AppDef) -> Res {
    let (at, app) = (kept(root, d), root.join(&d.id));
    clear(&at).await?;
    if app.exists() {
        tokio::fs::create_dir_all(&at).await.map_err(|e| e.to_string())?;
        tokio::fs::rename(app, at.join("app")).await.map_err(|e| held(&d.name, e.to_string()))?;
    }
    Ok(())
}

/// Set the working build aside: [`restore`] puts it and its source back.
pub async fn keep(root: &Path, d: &AppDef, commit: &str) {
    let (at, dist) = (kept(root, d), work_of(root, d).join("dist"));
    _ = clear(&at).await;
    // Windows refuses to move a folder something runs from: then there is nothing to put back
    if super::write(&at.join("commit"), commit).is_ok() {
        _ = tokio::fs::rename(dist, at.join("dist")).await;
    }
}

pub async fn drop_kept(root: &Path, d: &AppDef) {
    _ = clear(&kept(root, d)).await;
}

/// Put the build set aside back, with its source: after a failed or cancelled update, or one
/// the computer went down in. Whether there was one and it is back.
pub async fn restore(root: &Path, d: &AppDef) -> bool {
    let (at, dist) = (kept(root, d), work_of(root, d).join("dist"));
    _ = clear(&root.join(".new").join(&d.id)).await; // half a download
    if at.join("app").is_dir() {
        let app = root.join(&d.id);
        let back = clear(&app).await.is_ok() && tokio::fs::rename(at.join("app"), &app).await.is_ok();
        if back {
            drop_kept(root, d).await;
        }
        return back;
    }
    let Some(commit) = read(&at.join("commit")).filter(|_| at.join("dist").is_dir()) else {
        drop_kept(root, d).await;
        return false;
    };
    for ((_, dir), head) in sources_of(d).into_iter().zip(commit.split_whitespace()) {
        let r = run("git", &["reset", "--hard", head], &root.join(dir), &Extra::default(), None).await;
        if !r.is_ok_and(|r| r.ok) {
            return false; // kept: the next start tries again
        }
    }
    let back = clear(&dist).await.is_ok() && tokio::fs::rename(at.join("dist"), &dist).await.is_ok();
    if back {
        drop_kept(root, d).await;
    }
    back
}

/// Delete an app's clone and everything the launcher made for it, and its extra repos no other
/// app in `all` uses. Its profile stays.
pub fn uninstall(root: &Path, d: &AppDef, all: &[AppDef]) -> Res {
    own(root)?;
    let shared = |dir: &str| all.iter().filter(|x| x.id != d.id).flat_map(sources_of).any(|(_, x)| x == dir);
    let dirs = sources_of(d).into_iter().map(|(_, dir)| dir).filter(|x| !shared(x)).map(|x| root.join(x));
    let made = [".open", ".tmp", ".media", ".prev", ".new"].map(|x| root.join(x).join(&d.id));
    for p in dirs.chain(made).chain([root.join(format!("{}.log", d.id))]) {
        remove(&p).map_err(|e| held(&d.name, e))?;
    }
    Ok(())
}
