//! What an app says about itself: version, icon, screenshot, from its clone or from GitHub.
use super::repo::{is_rs, read, read_json, read_toml, work_of};
use super::{Extra, Res, get, release, run};
use crate::apps::{AppDef, ICONS, Info, aio_info, raw_of, rs_info, shot_of};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// `rel` in `dir` as a file with symlinks resolved; None when it leaves `dir` (a repo can ship a symlink).
fn inside(dir: &Path, rel: &str) -> Option<String> {
    let (base, p) = (dir.canonicalize().ok()?, dir.join(rel).canonicalize().ok()?);
    (p.starts_with(&base) && p.is_file()).then(|| display(&p))
}

/// A path as the page can load it (Windows: without the `\\?\` canonicalize adds).
fn display(p: &Path) -> String {
    let s = p.to_string_lossy();
    s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
}

/// Info from the installed copy.
pub async fn local(root: &Path, d: &AppDef) -> Info {
    let (repo, work) = (root.join(&d.id), work_of(root, d));
    let git = async |args: &[&str]| match run("git", args, &repo, &Extra::default(), None).await {
        Ok(r) if r.ok => r.out,
        _ => String::new(),
    };
    let base = if is_rs(&work) {
        rs_info(&read_toml(&work.join("aio.toml")).unwrap_or_default(), read_toml(&work.join("Cargo.toml")).as_ref())
    } else {
        let top = (!d.dir.is_empty()).then(|| read_json(&repo.join("deno.json"))).flatten();
        aio_info(&read_json(&work.join("deno.json")).unwrap_or_default(), top.as_ref())
    };
    if let Some(r) = release::installed(&work) {
        return release::info_of(&work, &r, base);
    }
    Info {
        rev: git(&["rev-parse", "HEAD"]).await,
        date: git(&["log", "-1", "--format=%cI"]).await,
        ..images(&work, base)
    }
}

/// `base` with the icon and screenshot files in `work`.
pub fn images(work: &Path, base: Info) -> Info {
    // aio's generated icon, for an app that ships none
    let made = work.join(".aio/build/AppDir");
    let made_icon = || super::names(&made).iter().find(|n| n.ends_with(".png")).and_then(|n| inside(&made, n));
    let shot = shot_of(&read(&work.join("README.md")).unwrap_or_default());
    Info {
        icon: ICONS.iter().find_map(|i| inside(work, i)).or_else(made_icon).unwrap_or_default(),
        shot: shot
            .iter()
            .map(String::as_str)
            .chain(["docs/screenshot.png"])
            .find_map(|s| inside(work, s))
            .unwrap_or_default(),
        ..base
    }
}

/// A README image bigger than this is no thumbnail.
const MAX: u64 = 8 << 20;

async fn fetch(url: &str) -> Option<Vec<u8>> {
    get(url, MAX, Duration::from_secs(20)).await.ok().flatten()
}

async fn text(url: &str) -> Option<String> {
    String::from_utf8(fetch(url).await?).ok()
}

/// Info from the remote at `rev` (GitHub only); its icon and screenshot land in the media cache.
pub async fn remote(root: &Path, d: &AppDef, rev: &str) -> Res<Info> {
    let base = raw_of(d, rev).ok_or("not on GitHub")?;
    let deno = get(&format!("{base}deno.json"), MAX, Duration::from_secs(20)).await?;
    let info = if let Some(cfg) = deno.and_then(|b| serde_json::from_slice(&b).ok()) {
        let top = raw_of(&AppDef { dir: String::new(), ..d.clone() }, rev).filter(|_| !d.dir.is_empty());
        let top = match top {
            Some(u) => text(&format!("{u}deno.json")).await.and_then(|t| serde_json::from_str(&t).ok()),
            None => None,
        };
        aio_info(&cfg, top.as_ref())
    } else {
        let cfg = text(&format!("{base}aio.toml")).await.and_then(|t| t.parse().ok());
        let cargo = text(&format!("{base}Cargo.toml")).await.and_then(|t| t.parse().ok());
        rs_info(&cfg.ok_or_else(|| format!("no deno.json or aio.toml in {}", d.repo))?, cargo.as_ref())
    };
    let dir = root.join(".media").join(&d.id);
    let keep = async |path: &str| -> Option<String> {
        let b = fetch(&format!("{base}{path}")).await?;
        // named by its commit: a changed image is a new file, so the page never shows the old one
        let at: PathBuf = dir.join(format!("{}-{}", rev.get(..8).unwrap_or(rev), path.replace('/', "_")));
        super::write(&at, b).ok().map(|_| display(&at))
    };
    let old: Vec<PathBuf> = super::names(&dir).iter().map(|n| dir.join(n)).collect();
    let (mut icon, mut shot) = (None, None);
    for i in ICONS {
        icon = keep(i).await;
        if icon.is_some() {
            break;
        }
    }
    let readme = shot_of(&text(&format!("{base}README.md")).await.unwrap_or_default());
    for s in readme.iter().map(String::as_str).chain(["docs/screenshot.png"]) {
        shot = keep(s).await;
        if shot.is_some() {
            break;
        }
    }
    let new = [icon.clone().unwrap_or_default(), shot.clone().unwrap_or_default()];
    for p in old.iter().filter(|p| !new.contains(&display(p))) {
        _ = super::remove(p);
    }
    Ok(Info { rev: rev.into(), icon: icon.unwrap_or_default(), shot: shot.unwrap_or_default(), ..info })
}
