//! The launcher's own update when it runs from a git checkout (`ax start`, `ax dev`).
//! An installed one updates from its signed releases instead (aio-rs's `updates` cell).
use super::{Extra, Log, Res, read_id, run, sh, tail};
use std::path::{Path, PathBuf};

/// The checkout this run was started from, if any.
pub fn checkout() -> Option<PathBuf> {
    let cwd = std::env::current_dir().ok()?;
    cwd.ancestors()
        .find(|d| d.join(".git").exists() && read_id(d).as_deref() == Some("aio-launcher"))
        .map(Path::to_path_buf)
}

async fn git(dir: &Path, args: &[&str]) -> Res<super::Out> {
    run("git", args, dir, &Extra::default(), None).await
}

/// Commits a fast-forward can take from upstream (0: none, no upstream, or commits of its own).
pub async fn behind(dir: &Path) -> Res<u32> {
    if !git(dir, &["rev-parse", "--verify", "-q", "@{u}"]).await?.ok {
        return Ok(0);
    }
    let f = git(dir, &["fetch", "-q"]).await?;
    if !f.ok {
        return Err(format!("launcher update check: {}", tail(&f.all, 2)));
    }
    let r = git(dir, &["rev-list", "--left-right", "--count", "HEAD...@{u}"]).await?;
    let mut n = r.out.split_whitespace().map(|x| x.parse().unwrap_or(0));
    Ok(match (n.next(), n.next()) {
        (Some(0), Some(behind)) if r.ok => behind,
        _ => 0,
    })
}

/// Fast-forward, see that it compiles, and restart into it. A version that does not
/// compile puts the checkout back: this launcher runs on, and its source with it.
pub async fn update(dir: &Path) -> Res {
    let (log, x) = (Log::setup(), Extra { first: vec![super::cargo_bin()], vars: vec![] });
    if !git(dir, &["status", "--porcelain", "--untracked-files=no"]).await?.out.is_empty() {
        return Err("the launcher's folder has changes of its own: commit or stash them, then update".into());
    }
    if behind(dir).await? == 0 {
        return Ok(());
    }
    let ax = super::which("ax", &x.first).ok_or("ax is not installed")?;
    let was = git(dir, &["rev-parse", "HEAD"]).await?.out;
    sh("git", &["merge", "-q", "--ff-only", "@{u}"], dir, &log, "git merge", &x).await?;
    // `ax restart` stops this launcher before it builds: a broken version would leave none
    let what = "building the new launcher";
    if let Err(e) = sh("cargo", &["check", "--locked", "--workspace", "-q"], dir, &log, what, &x).await {
        sh("git", &["reset", "-q", "--keep", &was], dir, &log, "git reset", &x).await?;
        return Err(format!("{e}\nThe version you had is kept."));
    }
    let mut c = std::process::Command::new(ax);
    c.args(["restart", "aio-launcher"]).current_dir(dir).env("PATH", super::path_env(&x.first));
    // it outlives this launcher
    aio::process::spawn_detached(&mut c, None, None).map(drop).map_err(|e| e.to_string())
}
