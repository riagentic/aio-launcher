//! An app's ready-made build: the file of its newest GitHub release for this system.
//! It lands where the clone would be (`<root>/<id>`), with the config files the launcher reads.
use super::{Res, clear, get, info, keep_file, own_dir, repo, save_checked, write};
use crate::apps::{AppDef, HOST, ICONS, Info, RELEASE, github, pick_release, raw_of};
use aio::data;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// What is installed of a release, in the app's folder.
const FILE: &str = ".release.json";

/// The newest release's file for this system.
#[data]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Release {
    pub tag: String,
    /// The build's file name, in `dist/` once installed.
    pub file: String,
    pub url: String,
    pub sha256: String,
    /// When it came out, ISO.
    pub date: String,
    #[serde(default)]
    pub info: Info,
}

/// What is installed here, when it is a release.
pub fn installed(app: &Path) -> Option<Release> {
    serde_json::from_str(&repo::read(&app.join(FILE))?).ok()
}

/// GitHub's answer about a release, as far as it is for this system. Files without a checksum are not taken.
fn read_release(v: &serde_json::Value, os: &str, arch: &str) -> Option<Release> {
    let all: Vec<&serde_json::Value> = v["assets"].as_array()?.iter().collect();
    let plain = |n: &&str| !n.starts_with('.') && !n.contains(['/', '\\', '%']); // it names a file in our folder
    let names: Vec<&str> = all.iter().filter_map(|a| a["name"].as_str()).filter(plain).collect();
    let file = pick_release(&names, os, arch)?;
    let a = all.iter().find(|a| a["name"] == file)?;
    Some(Release {
        tag: v["tag_name"].as_str()?.into(),
        file: file.into(),
        url: a["browser_download_url"].as_str()?.into(),
        sha256: a["digest"].as_str()?.strip_prefix("sha256:")?.into(),
        date: v["published_at"].as_str().unwrap_or("").into(),
        info: Info::default(),
    })
}

/// A release page's file list in the words of GitHub's API: each download link, then its checksum and date.
fn read_page(html: &str, repo: &str, tag: &str) -> serde_json::Value {
    let link = format!("href=\"/{repo}/releases/download/{tag}/");
    let part = |s: &str, from: &str, to: char| Some(s.split_once(from)?.1.split(to).next()?.to_string());
    let assets: Vec<serde_json::Value> = html
        .split(&link)
        .skip(1)
        .filter_map(|s| {
            let name = s.split('"').next()?;
            let sum = s.split_once("sha256:")?.1.get(..64)?;
            let url = format!("https://github.com/{repo}/releases/download/{tag}/{name}");
            Some(serde_json::json!({"name": name, "digest": format!("sha256:{sum}"), "browser_download_url": url}))
        })
        .collect();
    serde_json::json!({"tag_name": tag, "published_at": part(html, "datetime=\"", '"'), "assets": assets})
}

/// The app's newest release for this system (None = it has none). The release page names the tag
/// for free; GitHub's API, 60 answers an hour, is asked once per new tag, then the page.
pub async fn newest(root: &Path, d: &AppDef) -> Res<Option<Release>> {
    let ask = Duration::from_secs(20);
    let known = root.join(".media").join(format!("{}.release.json", d.id));
    let body = if aio::paths::in_sandbox() {
        get(&format!("{}/release.json", d.repo), 1 << 20, ask).await?
    } else {
        let Some(at) = github(d).filter(|_| d.dir.is_empty()) else { return Ok(None) };
        let Some(tag) = super::redirect(&format!("https://github.com/{at}/releases/latest"), ask).await? else {
            return Ok(None);
        };
        let Some((_, tag)) = tag.split_once("/releases/tag/") else { return Ok(None) };
        match repo::read_json(&known) {
            Some(v) if v["tag_name"] == tag => Some(v.to_string().into_bytes()),
            _ => match get(&format!("https://api.github.com/repos/{at}/releases/latest"), 4 << 20, ask).await {
                // refused (60 an hour for a whole office): the release page says the same
                Err(_) => get(&format!("https://github.com/{at}/releases/expanded_assets/{tag}"), 4 << 20, ask)
                    .await?
                    .map(|b| read_page(&String::from_utf8_lossy(&b), &at, tag).to_string().into_bytes()),
                found => found?,
            },
        }
    };
    let Some(v) = body.and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()) else { return Ok(None) };
    write(&known, v.to_string())?;
    Ok(read_release(&v, HOST, std::env::consts::ARCH))
}

/// Download `r` beside the installed copy, whole and checked, then put it in its place.
/// Until that last step a failure or a cancel leaves what was there as it was.
pub async fn install(root: &Path, d: &AppDef, r: &Release, say: super::tools::Say<'_>) -> Res<PathBuf> {
    own_dir(root)?;
    let (new, app, log) = (root.join(".new").join(&d.id), root.join(&d.id), repo::log_of(root, d));
    clear(&new).await?;
    let base = if aio::paths::in_sandbox() { Some(format!("{}/", d.repo)) } else { raw_of(d, &r.tag) };
    let base = base.ok_or("its releases are not on GitHub")?;
    let mut found = false;
    for f in ["aio.toml", "deno.json", "Cargo.toml", "README.md"] {
        if let Some(b) = get(&format!("{base}{f}"), 4 << 20, Duration::from_secs(20)).await? {
            write(&new.join(f), b)?;
            found |= f != "Cargo.toml" && f != "README.md";
        }
    }
    if !found {
        return Err(format!("no deno.json or aio.toml in {} at {}", d.repo, r.tag));
    }
    let shots = crate::apps::shot_of(&repo::read(&new.join("README.md")).unwrap_or_default());
    for of in [ICONS.to_vec(), shots.iter().map(String::as_str).chain(["docs/screenshot.png"]).collect()] {
        for f in of {
            if keep_file(&format!("{base}{f}"), &new.join(f)).await {
                break;
            }
        }
    }
    log.write(&format!("{} {}: {}", d.name, r.tag, r.url));
    let to = new.join("dist").join(&r.file);
    save_checked(&r.url, &r.sha256, &to, &|n| say(&format!("Downloading… {n}%"))).await?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        tokio::fs::set_permissions(&to, PermissionsExt::from_mode(0o755)).await.map_err(|e| e.to_string())?;
    }
    write(&new.join(FILE), serde_json::to_string_pretty(r).map_err(|e| e.to_string())?)?;
    repo::set_aside(root, d).await?;
    if let Err(e) = tokio::fs::rename(&new, &app).await {
        repo::restore(root, d).await;
        return Err(format!("{} could not be put in place: {e}", d.name));
    }
    repo::drop_kept(root, d).await;
    repo::artifact_of(&app).ok_or_else(|| "the download left nothing to open".into())
}

/// Info of an installed release: its own files', with the release's version and date.
pub fn info_of(app: &Path, r: &Release, base: Info) -> Info {
    let version = r.tag.trim_start_matches('v').to_string();
    Info { rev: r.tag.clone(), version, date: r.date.clone(), ..info::images(app, base) }
}

/// `r` as an installed commit is written.
pub fn commit(r: &Release) -> String {
    format!("{RELEASE}{}", r.tag)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_release_is_read_for_its_system_and_never_without_a_checksum() {
        let sum = "ab".repeat(32);
        let asset = |name: &str, digest: serde_json::Value| serde_json::json!({"name": name, "digest": digest, "browser_download_url": format!("https://x/{name}")});
        let v = serde_json::json!({"tag_name": "v1.2.3", "published_at": "2026-12-01T00:00:00Z", "assets": [
            asset("a-1.2.3-linux-x64.tar.gz", format!("sha256:{sum}").into()),
            asset("a-1.2.3-win-x64.exe", serde_json::Value::Null),
        ]});
        let r = read_release(&v, "linux", "x86_64").unwrap();
        assert_eq!(
            (r.tag.as_str(), r.sha256.as_str(), r.url.as_str()),
            ("v1.2.3", sum.as_str(), "https://x/a-1.2.3-linux-x64.tar.gz")
        );
        assert_eq!(read_release(&v, "windows", "x86_64"), None, "no checksum");
        assert_eq!(read_release(&v, "darwin", "aarch64"), None, "no file");
        let up = serde_json::json!({"tag_name": "v1", "assets": [asset("../../a-linux-x64.tar.gz", format!("sha256:{sum}").into())]});
        assert_eq!(read_release(&up, "linux", "x86_64"), None, "it would leave its folder");
    }

    #[test]
    fn a_release_page_says_what_the_api_does() {
        let (a, b) = ("ab".repeat(32), "cd".repeat(32));
        let html = format!(
            r#"<a href="/o/r/releases/download/v1.0/SHA256SUMS">x</a><span>sha256:{a}</span><relative-time datetime="2026-12-22T20:12:58Z">
            <a href="/o/r/releases/download/v1.0/r-1.0-linux-x64.tar.gz">y</a><span>sha256:{b}</span> value="sha256:{b}""#
        );
        let r = read_release(&read_page(&html, "o/r", "v1.0"), "linux", "x86_64").unwrap();
        assert_eq!(
            (r.file.as_str(), r.sha256.as_str(), r.date.as_str()),
            ("r-1.0-linux-x64.tar.gz", b.as_str(), "2026-12-22T20:12:58Z")
        );
        assert_eq!(r.url, "https://github.com/o/r/releases/download/v1.0/r-1.0-linux-x64.tar.gz");
        assert_eq!(read_release(&read_page("<html>", "o/r", "v1.0"), "linux", "x86_64"), None);
    }
}
