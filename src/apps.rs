//! The app list: the catalog, what a card shows, what its button does. Pure.
use crate::needs::NEEDS;
use aio::data;
use std::collections::BTreeMap;

/// Where an app can run: the desktops, then the phones (shown, not launched from here).
pub const OSES: [&str; 5] = ["linux", "darwin", "windows", "android", "ios"];
const DESKTOPS: [&str; 3] = ["linux", "darwin", "windows"];

/// This machine's OS, by the names above.
pub const HOST: &str = if cfg!(target_os = "macos") { "darwin" } else { std::env::consts::OS };

pub fn os_label(os: &str) -> &'static str {
    match os {
        "linux" => "Linux",
        "darwin" => "macOS",
        "windows" => "Windows",
        "android" => "Android",
        _ => "iOS",
    }
}

/// One entry of the app list.
#[data]
#[derive(Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct AppDef {
    pub id: String,
    pub name: String,
    pub repo: String,
    /// The app's folder inside the repo ("" = root).
    pub dir: String,
    pub about: String,
    /// Repos cloned beside it (build-time data).
    pub extras: Vec<String>,
    /// A deno task run before the build.
    pub prebuild: String,
    /// Where it runs ([] = every desktop).
    pub os: Vec<String>,
    /// What it needs beside git, deno and am.
    pub needs: Vec<String>,
}

/// What an app says about itself: its config, README and icon file.
#[data]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info {
    /// The commit it was read at ("" = never read).
    pub rev: String,
    /// Built on aio-rs (aio.toml), not aio (deno.json).
    pub rs: bool,
    /// Runs in a terminal (`mode = "cli"`), not in a window of its own.
    pub terminal: bool,
    pub version: String,
    /// The aio or aio-rs version it is built on.
    pub aio: String,
    /// Image files on this disk ("" = none).
    pub icon: String,
    pub shot: String,
    /// Commit date, ISO.
    pub date: String,
}

/// What the launcher knows about one app on this machine.
#[data]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    /// Checked-out HEADs, or [`RELEASE`] and a tag ("" = not installed).
    pub commit: String,
    /// The newest of the same kind, from the last check ("" = unknown).
    pub remote: String,
    /// The newest release with a ready-made build for this system ("" = none).
    pub release: String,
    /// What opens it ("" = not built).
    pub artifact: String,
    /// Needs this machine misses (installed apps only).
    pub lacks: Vec<String>,
    /// What a running job does now ("" = none runs).
    pub step: String,
    /// When that job started (ms).
    pub since: i64,
    pub error: String,
    /// From the installed copy.
    pub info: Info,
    /// From the remote HEAD.
    pub latest: Info,
}

impl Run {
    pub fn busy(&self) -> bool {
        !self.step.is_empty()
    }
}

/// How `Run::commit` starts for a ready-made build: the release's tag follows.
pub const RELEASE: &str = "release:";

/// The installed release's tag (None = built here, or not installed).
pub fn tag_of(commit: &str) -> Option<&str> {
    commit.strip_prefix(RELEASE)
}

pub type Runs = BTreeMap<String, Run>;

fn own(id: &str, name: &str, about: &str) -> AppDef {
    AppDef {
        id: id.into(),
        name: name.into(),
        about: about.into(),
        repo: format!("https://github.com/riagentic/{id}"),
        ..AppDef::default()
    }
}

fn strings(xs: &[&str]) -> Vec<String> {
    xs.iter().map(|x| x.to_string()).collect()
}

impl AppDef {
    fn on(mut self, os: &[&str]) -> Self {
        self.os = strings(os);
        self
    }
    fn needing(mut self, needs: &[&str]) -> Self {
        self.needs = strings(needs);
        self
    }
    fn prebuilt_by(mut self, task: &str) -> Self {
        self.prebuild = task.into();
        self
    }
}

/// Every public aio and aio-rs app of github.com/riagentic.
pub fn catalog() -> Vec<AppDef> {
    let linux = &["linux"];
    vec![
        AppDef {
            repo: "https://github.com/riagentic/aio".into(),
            dir: "amui".into(),
            ..own("amui", "amui", "aio app manager")
        },
        own("aipro", "aipro", "Local AI models for your apps, shared on your GPUs")
            .on(linux)
            .needing(&["ffmpeg", "uv"]),
        own("ayd", "ayd", "YouTube video downloader (yt-dlp)").needing(&["yt-dlp", "ffmpeg"]),
        AppDef {
            extras: strings(&["https://github.com/riagentic/word"]), // bible/word -> ../../word
            ..own("bsv", "bsv", "Bible Source Version reader")
                .prebuilt_by("text")
                .on(&["linux", "darwin", "windows", "android"])
        },
        own("calcaio", "calcaio", "Scientific calculator"),
        own("capture", "Capture", "Screen recorder and screenshots").on(linux).needing(&["ffmpeg"]),
        own("cc", "cc", "Claude Control: Claude Code across projects").on(linux).needing(&["claude"]),
        own("fixable", "fixable", "Linux desktop health checks").on(linux),
        own("fjssm", "fjssm", "Fuzzy job shop scheduling (FJSS Maker)"),
        own("gt", "Globe Today", "World news on a 3D globe"),
        own("guard", "guard", "Safety box for AI agents: files, secrets, network, undo").on(&["linux", "darwin"]),
        own("javis", "javis", "Visual map of Java and Spring projects"),
        own("llama-master", "llama.master", "Get, fit, run and chat with llama.cpp models"),
        // wasm: rebuilds src/syscalls.wasm with Rust; keeps the committed one without
        own("machine", "machine", "Live hardware monitor for your PC").prebuilt_by("wasm"),
        own("mcx", "mcx", "Two-panel file manager").on(&["linux", "darwin"]),
        own("mdview", "mdview", "Markdown viewer").on(&["linux", "darwin", "windows", "android"]),
        own("mushradar", "mushradar", "Mushroom forecast map of Czechia"),
        own("netmap", "netmap", "Local network and internet path map").needing(&["mtr"]),
        own("nvpulse", "nvpulse", "NVIDIA GPU monitor and tuner").on(linux), // NVML + pkexec + systemd
        // rust: protectord, its daemon
        own("protector", "protector", "Keeps your workstation from freezing")
            .prebuilt_by("service")
            .on(linux)
            .needing(&["rust"]),
        own("qwen-fitq", "Qwen FITQ", "Local Qwen chat on an NVIDIA card").on(linux),
        own("ricon", "ricon", "Terminal with vertical tabs for AI agent sessions").on(linux),
        own("rtide", "rtide", "IDE for the Rattle language").on(linux),
        own("skyhawk", "Skyhawk", "Small web browser other apps can drive"),
        own("space-invaders", "Space Invaders", "Neon arcade game"),
        own("spacy", "spacy", "Where your disk space went"),
        own("vju", "vju", "Opens any file"),
        own("writy", "writy", "Documents, sheets and slides in one .html file"),
    ]
}

/// Entries of the catalog are refreshed from it (its systems, needs, build step).
/// Ones not offered yet join the list; one the user removed stays removed.
pub fn with_catalog(registry: &[AppDef], offered: &[String]) -> (Vec<AppDef>, Vec<String>) {
    let all = catalog();
    let fresh = |d: &AppDef| all.iter().find(|x| x.id == d.id && x.repo == d.repo).unwrap_or(d).clone();
    let new = all.iter().filter(|d| !offered.contains(&d.id) && !registry.iter().any(|x| x.id == d.id));
    let list = registry.iter().map(fresh).chain(new.cloned()).collect();
    let seen = all.iter().map(|d| &d.id).filter(|id| !offered.contains(id));
    (list, offered.iter().chain(seen).cloned().collect())
}

/// Catalog apps that are not in the list (removed by the user).
pub fn removed(registry: &[AppDef]) -> Vec<AppDef> {
    catalog().into_iter().filter(|d| !registry.iter().any(|x| x.id == d.id)).collect()
}

pub fn runs_on(d: &AppDef, host: &str) -> bool {
    os_tags(d).contains(&host)
}

/// The OS tags a card shows, in OSES order.
pub fn os_tags(d: &AppDef) -> Vec<&'static str> {
    OSES.into_iter()
        .filter(|o| if d.os.is_empty() { DESKTOPS.contains(o) } else { d.os.iter().any(|x| x == o) })
        .collect()
}

/// The disabled button's text on an OS the app does not run on: "Linux only".
pub fn only_label(d: &AppDef) -> String {
    format!("{} only", os_tags(d).into_iter().map(os_label).collect::<Vec<_>>().join(" · "))
}

/// What the one button does now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Install,
    Update,
    Open,
    Busy,
}

impl Action {
    pub fn class(self) -> &'static str {
        match self {
            Action::Install => "install",
            Action::Update => "update",
            Action::Open => "open",
            Action::Busy => "busy",
        }
    }
}

pub fn action_of(r: &Run) -> Action {
    match r {
        r if r.busy() => Action::Busy,
        r if r.commit.is_empty() => Action::Install,
        r if !r.remote.is_empty() && r.remote != r.commit => Action::Update,
        r if r.artifact.is_empty() => Action::Install,
        _ => Action::Open,
    }
}

/// The button's text: "Update to v0.4" only when the version moves.
pub fn go_label(r: &Run) -> String {
    match action_of(r) {
        Action::Install => "Install".into(),
        Action::Open => "Open".into(),
        Action::Busy => "Cancel".into(),
        Action::Update if !r.latest.version.is_empty() && r.latest.version != r.info.version => {
            format!("Update to v{}", r.latest.version)
        }
        Action::Update => "Update".into(),
    }
}

/// The info a card shows: the installed copy's, else the remote's.
pub fn shown(r: &Run) -> &Info {
    if !r.commit.is_empty() && !r.info.rev.is_empty() { &r.info } else { &r.latest }
}

/// The version on a card: "v0.3", "v0.3 → v0.4".
pub fn version_label(r: &Run) -> String {
    let (now, next) = (&shown(r).version, &r.latest.version);
    if now.is_empty() {
        String::new()
    } else if action_of(r) == Action::Update && !next.is_empty() && next != now {
        format!("v{now} → v{next}")
    } else {
        format!("v{now}")
    }
}

/// "2026-10-25T…" as "25 Oct 2026" ("" = not a date).
pub fn day(iso: &str) -> String {
    const M: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let mut p = iso.get(..10).unwrap_or("").split('-').map(|x| x.parse::<usize>().unwrap_or(0));
    match (p.next(), p.next(), p.next()) {
        (Some(y), Some(m), Some(d)) if (1..=12).contains(&m) && d > 0 => format!("{d} {} {y}", M[m - 1]),
        _ => String::new(),
    }
}

/// "1:05" of a job's milliseconds.
pub fn elapsed(ms: i64) -> String {
    let s = ms.max(0) / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

pub fn size(bytes: u64) -> String {
    match bytes as f64 / 1e6 {
        mb if mb >= 1000.0 => format!("{:.1} GB", mb / 1000.0),
        mb => format!("{mb:.0} MB"),
    }
}

pub fn status(r: &Run) -> String {
    let date = day(&r.info.date);
    match r {
        r if r.commit.is_empty() => "Not installed".into(),
        r if r.artifact.is_empty() => "Downloaded, not built".into(),
        r if tag_of(&r.commit).is_some() => {
            format!("Ready-made build{}", if date.is_empty() { date } else { format!(" of {date}") })
        }
        _ if date.is_empty() => "Installed".into(),
        _ => format!("Updated {date}"),
    }
}

/// A name as an id: "Qwen FITQ" → "qwen-fitq".
pub fn id_of(name: &str) -> String {
    let dashed: String = name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    dashed.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-")
}

/// The folder an extra repo is cloned into, beside the apps: ".../word.git" → "word".
pub fn repo_name(url: &str) -> &str {
    let last = url.trim_end_matches('/').rsplit(['/', ':']).next().unwrap_or("");
    last.strip_suffix(".git").unwrap_or(last)
}

/// Every repo an app needs, with the folder (under the apps dir) it lives in.
pub fn sources_of(d: &AppDef) -> Vec<(&str, &str)> {
    std::iter::once((d.repo.as_str(), d.id.as_str()))
        .chain(d.extras.iter().map(|r| (r.as_str(), repo_name(r))))
        .collect()
}

fn is_repo(s: &str) -> bool {
    ["https://", "ssh://", "git@", "file://", "/"]
        .iter()
        .any(|p| s.strip_prefix(p).is_some_and(|rest| !rest.is_empty()))
        && !s.contains(|c: char| c.is_whitespace() || c.is_control())
}

/// A plain file name: no separators, no leading dash or dot.
fn is_name(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
        && s.chars().all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c))
}

/// Why the entry is refused (a bad repo or folder would reach git and the filesystem).
pub fn check_def(d: &AppDef, list: &[AppDef]) -> Result<(), String> {
    const REPO: &str = "must be an https://, ssh://, git@ or local path";
    let unique = |xs: &[String], of: &[&str]| {
        xs.iter().enumerate().all(|(i, x)| of.contains(&x.as_str()) && !xs[..i].contains(x))
    };
    let no = |why: String| Err(why);
    if d.id.is_empty() || d.id != id_of(&d.id) {
        return no("the name needs a letter or digit".into());
    }
    if d.name.trim().is_empty() {
        return no("the app needs a name".into());
    }
    if list.iter().any(|x| x.id == d.id) {
        return no(format!("\"{}\" is already in the list", d.id));
    }
    if !is_repo(&d.repo) {
        return no(format!("the repository {REPO}"));
    }
    if !d.dir.is_empty() && !d.dir.split('/').all(is_name) {
        return no("the subfolder must be a plain relative path".into());
    }
    if !d.extras.iter().all(|e| is_repo(e) && is_name(repo_name(e)) && repo_name(e) != d.id) {
        return no(format!("an extra repo {REPO}, not named like the app"));
    }
    if !d.prebuild.is_empty() && !(is_name(&d.prebuild.replace(':', "_"))) {
        return no("the build step must be a deno task name".into());
    }
    if !unique(&d.os, &OSES) {
        return no(format!("systems must be some of {}", OSES.join(", ")));
    }
    if !unique(&d.needs, &NEEDS) {
        return no(format!("needs must be some of {}", NEEDS.join(", ")));
    }
    let taken = |(repo, dir): &(&str, &str)| list.iter().flat_map(sources_of).any(|(r, x)| x == *dir && r != *repo);
    if sources_of(d).iter().any(taken) {
        return no("a folder it needs is already used by another app".into());
    }
    Ok(())
}

/// Browser URL of a repo (None = not a web host): git@host:a/b.git → https://host/a/b.
pub fn web_of(repo: &str) -> Option<String> {
    let rest = ["https://", "ssh://git@", "git@"].iter().find_map(|p| repo.strip_prefix(p))?;
    let (host, path) = rest.split_once(['/', ':'])?;
    let path = path.trim_end_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    (!host.is_empty() && !path.is_empty()).then(|| format!("https://{host}/{path}"))
}

/// "owner/repo" of an app on GitHub.
pub fn github(d: &AppDef) -> Option<String> {
    web_of(&d.repo)?.strip_prefix("https://github.com/").map(str::to_string)
}

fn sub(d: &AppDef) -> String {
    if d.dir.is_empty() { String::new() } else { format!("{}/", d.dir) }
}

/// The app's README page (GitHub only).
pub fn readme_of(d: &AppDef) -> Option<String> {
    github(d).map(|p| format!("https://github.com/{p}/blob/HEAD/{}README.md", sub(d)))
}

/// Where the app folder's raw files are at `rev` (GitHub only): a not-installed app's info comes from there.
pub fn raw_of(d: &AppDef, rev: &str) -> Option<String> {
    github(d).map(|p| format!("https://raw.githubusercontent.com/{p}/{rev}/{}", sub(d)))
}

/// Where apps keep their icon, best first.
pub const ICONS: [&str; 6] =
    ["src/icon.svg", "src/icon.png", "assets/icon.svg", "assets/icon.png", "icon.svg", "icon.png"];

/// The first local image a README shows: the app's own screenshot (its icon is not one).
pub fn shot_of(readme: &str) -> Option<String> {
    let md = readme.match_indices("](").map(|(i, _)| (i, &readme[i + 2..], [')', ' ', '>'].as_slice()));
    let html = readme.match_indices("src=\"").map(|(i, _)| (i, &readme[i + 5..], ['"'].as_slice()));
    let mut all: Vec<_> = md.chain(html).collect();
    all.sort_by_key(|(i, ..)| *i);
    all.into_iter().find_map(|(_, rest, end)| {
        let src = rest.trim_start_matches([' ', '<']).split(end).next()?.trim_start_matches("./");
        let low = src.to_lowercase();
        let image = [".png", ".jpg", ".jpeg", ".webp", ".gif"].iter().any(|e| low.ends_with(e));
        let local =
            !src.contains(':') && !src.starts_with('/') && !src.contains("..") && !src.contains(char::is_whitespace);
        (image && local && !ICONS.contains(&src)).then(|| src.to_string())
    })
}

fn clean(v: Option<&str>) -> String {
    let v = v.unwrap_or("");
    v.strip_prefix('v').unwrap_or(v).to_string()
}

/// An aio app's info from its deno.json; `root`: the repo's own, for an app in a subfolder
/// (one inside the aio repo is on that repo's version).
pub fn aio_info(cfg: &serde_json::Value, root: Option<&serde_json::Value>) -> Info {
    let in_aio = root.filter(|r| r["name"] == "@riagentic/aio").and_then(|r| r["version"].as_str());
    Info {
        version: clean(cfg["version"].as_str()),
        aio: clean(cfg["aioVersion"].as_str().or(in_aio)),
        ..Info::default()
    }
}

/// An aio-rs app's info: aio.toml's [app], and aio-rs's version from Cargo.toml's dependency (tag, else version).
pub fn rs_info(cfg: &toml::Table, cargo: Option<&toml::Table>) -> Info {
    let app = cfg.get("app");
    let get = |k: &str| app.and_then(|a| a.get(k)).and_then(|v| v.as_str());
    let deps = |t: &toml::Table| t.get("dependencies").and_then(|d| d.as_table()).cloned();
    let pin = cargo.and_then(|c| {
        let all = [deps(c), c.get("workspace").and_then(|w| w.as_table()).and_then(deps)];
        all.into_iter().flatten().flatten().find_map(|(k, v)| {
            let ours = k == "aio-rs" || v.get("package").and_then(|p| p.as_str()) == Some("aio-rs");
            let field = |f: &str| v.get(f).and_then(|x| x.as_str());
            let pin = v.as_str().or_else(|| field("tag")).or_else(|| field("version"))?;
            ours.then(|| clean(Some(pin.trim_start_matches(['=', '^', '~']))))
        })
    });
    Info {
        rs: true,
        terminal: get("mode") == Some("cli"),
        version: clean(get("version")),
        aio: pin.unwrap_or_default(),
        ..Info::default()
    }
}

/// aio's app id rule (appId, title, package name, folder), slugged: the profile is ~/.<id>.
pub fn profile_id(cfg: &serde_json::Value, folder: &str) -> String {
    let name = cfg["name"].as_str().and_then(|n| n.rsplit('/').next());
    let id = [cfg["appId"].as_str(), cfg["title"].as_str(), name].into_iter().flatten().find(|s| !s.is_empty());
    id_of(id.unwrap_or(folder))
}

/// The build that opens an app on `os`, best first.
pub fn pick_artifact<'a>(files: &[&'a str], os: &str) -> Option<&'a str> {
    let ends: &[&str] = match os {
        // a bundle runs as it is; an AppImage needs FUSE, and an aio-rs one updates itself behind our back
        "linux" => &["-linux-x64.tar.gz", "-linux-arm64.tar.gz", ".AppImage"],
        "windows" => &[".exe"],
        _ => &[".app.tar.gz", ".zip", ".dmg"],
    };
    ends.iter().find_map(|e| files.iter().find(|f| f.ends_with(e)).copied())
}

/// The file of a release that runs on `os` and `arch`, best first.
pub fn pick_release<'a>(files: &[&'a str], os: &str, arch: &str) -> Option<&'a str> {
    let (oses, ends): (&[&str], &[&str]) = match os {
        "linux" => (&["linux", ".appimage"], &[".tar.gz", ".AppImage"]),
        "windows" => (&["-win"], &[".exe", ".zip"]),
        _ => (&["-mac", "darwin"], &[".app.tar.gz", ".zip", ".tar.gz", ".dmg"]),
    };
    let arches: &[&str] = if arch == "aarch64" { &["aarch64", "arm64"] } else { &["x86_64", "x64", "amd64"] };
    let has = |f: &str, any: &[&str]| any.iter().any(|x| f.to_lowercase().contains(x));
    let ours: Vec<&str> = files.iter().copied().filter(|f| has(f, oses) && has(f, arches)).collect();
    ends.iter().find_map(|e| ours.iter().find(|f| f.ends_with(e)).copied())
}

/// The toolbar's filter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Show {
    #[default]
    All,
    Installed,
    Updates,
    New,
}

impl Show {
    pub const ALL: [(Show, &str); 4] =
        [(Show::All, "All"), (Show::Installed, "Installed"), (Show::Updates, "Updates"), (Show::New, "Not installed")];

    pub fn takes(self, d: &AppDef, r: &Run) -> bool {
        match self {
            Show::All => true,
            Show::Installed => !r.commit.is_empty(),
            Show::Updates => has_update(d, r),
            Show::New => r.commit.is_empty(),
        }
    }
}

pub fn has_update(d: &AppDef, r: &Run) -> bool {
    runs_on(d, HOST) && action_of(r) == Action::Update
}

pub const SORTS: [(&str, &str); 3] =
    [("name", "Name (A–Z)"), ("status", "Updates first"), ("updated", "Recently updated")];
pub const VIEWS: [(&str, &str); 3] = [("grid", "Grid view"), ("compact", "Compact view"), ("list", "List view")];

/// Filter, then sort: the ids to show, in order.
pub fn view_of(defs: &[AppDef], runs: &Runs, q: &str, show: Show, sort: &str) -> Vec<String> {
    let none = Run::default();
    let run = |d: &AppDef| runs.get(&d.id).unwrap_or(&none);
    let q = q.trim().to_lowercase();
    let mut hits: Vec<&AppDef> = defs
        .iter()
        .filter(|d| show.takes(d, run(d)) && format!("{} {} {}", d.id, d.name, d.about).to_lowercase().contains(&q))
        .collect();
    let rank = |d: &AppDef| match action_of(run(d)) {
        Action::Update => 0,
        Action::Busy => 1,
        Action::Open => 2,
        Action::Install => 3,
    };
    hits.sort_by_key(|d| d.name.to_lowercase());
    match sort {
        "status" => hits.sort_by_key(|d| rank(d)),
        "updated" => hits.sort_by(|a, b| shown(run(b)).date.cmp(&shown(run(a)).date)),
        _ => {}
    }
    hits.into_iter().map(|d| d.id.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn run(commit: &str, remote: &str, artifact: &str) -> Run {
        Run { commit: commit.into(), remote: remote.into(), artifact: artifact.into(), ..Run::default() }
    }

    #[test]
    fn every_catalog_entry_is_valid_beside_the_others() {
        let all = catalog();
        for (i, d) in all.iter().enumerate() {
            let others: Vec<_> = all.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, d)| d.clone()).collect();
            assert_eq!(check_def(d, &others), Ok(()), "{}", d.id);
        }
        assert_eq!(all.len(), 28);
    }

    #[test]
    fn the_catalog_adds_new_apps_once_and_respects_a_removal() {
        let (list, offered) = with_catalog(&[], &["amui".into()]);
        assert!(!list.iter().any(|d| d.id == "amui"), "removed by the user");
        assert!(list.iter().any(|d| d.id == "skyhawk"));
        assert_eq!(with_catalog(&list, &offered), (list.clone(), offered));
        assert_eq!(removed(&list)[0].id, "amui");
    }

    #[test]
    fn a_catalog_entry_is_refreshed_and_a_users_own_is_kept() {
        let old = AppDef { needs: vec![], ..catalog().into_iter().find(|d| d.id == "ayd").unwrap() };
        let mine = AppDef { repo: "/src/vju".into(), ..own("vju", "my vju", "a fork") };
        let (list, _) = with_catalog(&[old, mine.clone()], &[]);
        assert_eq!(list[0].needs, ["yt-dlp", "ffmpeg"]);
        assert_eq!(list[1], mine);
    }

    #[test]
    fn the_button_follows_the_state() {
        assert_eq!(action_of(&run("", "", "")), Action::Install);
        assert_eq!(action_of(&run("a", "a", "x")), Action::Open);
        assert_eq!(action_of(&run("a", "", "x")), Action::Open, "offline: what is here opens");
        assert_eq!(action_of(&run("a", "b", "x")), Action::Update);
        assert_eq!(action_of(&run("a", "a", "")), Action::Install);
        assert_eq!(action_of(&Run { step: "Building…".into(), ..run("a", "b", "x") }), Action::Busy);
    }

    #[test]
    fn the_version_shows_where_an_update_goes() {
        let mut r = run("a", "b", "x");
        r.info = Info { rev: "a".into(), version: "0.3".into(), ..Info::default() };
        r.latest = Info { rev: "b".into(), version: "0.4".into(), ..Info::default() };
        assert_eq!((version_label(&r).as_str(), go_label(&r).as_str()), ("v0.3 → v0.4", "Update to v0.4"));
        r.latest.version = "0.3".into();
        assert_eq!((version_label(&r).as_str(), go_label(&r).as_str()), ("v0.3", "Update"));
    }

    #[test]
    fn a_bad_entry_is_refused_with_its_reason() {
        let ok = own("x", "x", "");
        let bad = |d: AppDef, why: &str| {
            let e = check_def(&d, &catalog()).unwrap_err();
            assert!(e.contains(why), "{e}");
        };
        assert_eq!(check_def(&ok, &catalog()), Ok(()));
        bad(AppDef { id: "../x".into(), ..ok.clone() }, "letter or digit");
        bad(AppDef { repo: "--upload-pack=evil".into(), ..ok.clone() }, "repository");
        bad(AppDef { repo: "ext::sh -c evil".into(), ..ok.clone() }, "repository");
        bad(AppDef { dir: "../up".into(), ..ok.clone() }, "subfolder");
        bad(AppDef { dir: "/etc".into(), ..ok.clone() }, "subfolder");
        bad(AppDef { prebuild: "-A evil".into(), ..ok.clone() }, "build step");
        bad(AppDef { extras: vec!["https://h/..".into()], ..ok.clone() }, "extra repo");
        bad(AppDef { extras: vec!["https://other.org/word".into()], ..ok.clone() }, "already used");
        bad(AppDef { os: vec!["beos".into()], ..ok.clone() }, "systems");
        bad(AppDef { needs: vec!["rust".into(), "rust".into()], ..ok }, "needs");
        bad(own("vju", "vju", ""), "already in the list");
    }

    #[test]
    fn repo_urls_become_pages() {
        assert_eq!(web_of("git@github.com:a/b.git").as_deref(), Some("https://github.com/a/b"));
        assert_eq!(web_of("https://github.com/a/b/").as_deref(), Some("https://github.com/a/b"));
        assert_eq!(web_of("/home/me/b"), None);
        assert_eq!(
            readme_of(&catalog()[0]).as_deref(),
            Some("https://github.com/riagentic/aio/blob/HEAD/amui/README.md")
        );
        assert_eq!(repo_name("git@h:a/word.git"), "word");
    }

    #[test]
    fn the_screenshot_is_the_readmes_first_own_image() {
        assert_eq!(shot_of("![ci](https://x/y.png) ![a](./docs/a.png \"t\")").as_deref(), Some("docs/a.png"));
        assert_eq!(
            shot_of("<img src=\"src/icon.png\"> ![Capture](art/screenshot.png)").as_deref(),
            Some("art/screenshot.png")
        );
        assert_eq!(shot_of("![x](../../etc/a.png) ![y](/etc/a.png) [z](a.md)"), None);
    }

    #[test]
    fn versions_come_from_each_frameworks_files() {
        let i = aio_info(&json!({"version": "v0.2", "aioVersion": "v1.0.28"}), None);
        assert_eq!((i.version.as_str(), i.aio.as_str(), i.rs), ("0.2", "1.0.28", false));
        let i = aio_info(&json!({"version": "0.1.0"}), Some(&json!({"name": "@riagentic/aio", "version": "1.0.28"})));
        assert_eq!(i.aio, "1.0.28");
        let cfg = "[app]\nid='r'\nmode='cli'\nversion='0.7'".parse().unwrap();
        let tag = "[dependencies]\naio = { package = 'aio-rs', git = 'x', tag = 'v0.4.1' }".parse().unwrap();
        let i = rs_info(&cfg, Some(&tag));
        assert_eq!((i.version.as_str(), i.aio.as_str(), i.rs, i.terminal), ("0.7", "0.4.1", true, true));
        let ws = "[dependencies]\naio = { workspace = true }\n[workspace.dependencies]\naio = { package = 'aio-rs', version = '0.7.2' }";
        assert_eq!(rs_info(&cfg, Some(&ws.parse().unwrap())).aio, "0.7.2");
    }

    #[test]
    fn the_profile_is_named_as_aio_names_it() {
        assert_eq!(profile_id(&json!({"title": "Globe Today", "name": "@x/gt"}), "gt"), "globe-today");
        assert_eq!(profile_id(&json!({"name": "@x/calc"}), "f"), "calc");
        assert_eq!(profile_id(&json!({}), "f"), "f");
    }

    #[test]
    fn the_artifact_is_this_systems() {
        let all = [
            "a.deb",
            "a-x86_64.AppImage",
            "a-1-linux-x64.tar.gz",
            "a-mac-arm64.dmg",
            "a-mac-arm64.app.tar.gz",
            "a.exe",
        ];
        assert_eq!(pick_artifact(&all, "linux"), Some("a-1-linux-x64.tar.gz"));
        assert_eq!(pick_artifact(&all[..2], "linux"), Some("a-x86_64.AppImage"));
        assert_eq!(pick_artifact(&all, "darwin"), Some("a-mac-arm64.app.tar.gz"));
        assert_eq!(pick_artifact(&all, "windows"), Some("a.exe"));
    }

    #[test]
    fn the_release_file_is_this_systems() {
        let aio = [
            "m-0.3.10-mac-x64.dmg",
            "SHA256SUMS",
            "m-0.3.10-mac-arm64.app.tar.gz",
            "m-0.3.10-mac-arm64.dmg",
            "m-0.3.10-win-x64.zip",
            "m-0.3.10-win-x64.exe",
            "m-0.3.10-x86_64.AppImage",
        ];
        assert_eq!(pick_release(&aio, "linux", "x86_64"), Some("m-0.3.10-x86_64.AppImage"));
        assert_eq!(pick_release(&aio, "linux", "aarch64"), None);
        assert_eq!(pick_release(&aio, "windows", "x86_64"), Some("m-0.3.10-win-x64.exe"));
        assert_eq!(pick_release(&aio, "darwin", "aarch64"), Some("m-0.3.10-mac-arm64.app.tar.gz"));
        assert_eq!(pick_release(&aio, "darwin", "x86_64"), Some("m-0.3.10-mac-x64.dmg"));
        let rs = ["v-linux-x64.tar.gz", "v-linux-x64.tar.gz.sha256", "v-windows-x64.zip", "v-macos-arm64.zip"];
        assert_eq!(pick_release(&rs, "linux", "x86_64"), Some("v-linux-x64.tar.gz"));
        assert_eq!(pick_release(&rs, "windows", "x86_64"), Some("v-windows-x64.zip"));
        assert_eq!(pick_release(&rs, "darwin", "aarch64"), Some("v-macos-arm64.zip"));
        let triple = ["g-aarch64-apple-darwin.tar.gz", "g-aarch64-unknown-linux-gnu.tar.gz"];
        assert_eq!(pick_release(&triple, "windows", "aarch64"), None, "darwin is no win");
        assert_eq!(pick_release(&triple, "darwin", "aarch64"), Some(triple[0]));
    }

    #[test]
    fn the_toolbar_filters_and_sorts() {
        let defs = [own("b", "Beta", "maps"), own("a", "alpha", "music"), own("c", "Gamma", "maps")];
        let mut runs = Runs::new();
        runs.insert("c".into(), run("1", "2", "x"));
        runs.insert("b".into(), run("1", "1", "x"));
        assert_eq!(view_of(&defs, &runs, "", Show::All, "name"), ["a", "b", "c"]);
        assert_eq!(view_of(&defs, &runs, "", Show::All, "status"), ["c", "b", "a"]);
        assert_eq!(view_of(&defs, &runs, " MAPS ", Show::All, "name"), ["b", "c"]);
        assert_eq!(view_of(&defs, &runs, "", Show::Updates, "name"), ["c"]);
        assert_eq!(view_of(&defs, &runs, "", Show::New, "name"), ["a"]);
    }

    #[test]
    fn words_for_people() {
        assert_eq!(day("2026-10-25T10:00:00+02:00"), "25 Oct 2026");
        assert_eq!(day("soon"), "");
        assert_eq!(elapsed(65_400), "1:05");
        assert_eq!((size(4_200_000_000).as_str(), size(12_000_000).as_str()), ("4.2 GB", "12 MB"));
        assert_eq!(id_of(" Qwen  FITQ! "), "qwen-fitq");
    }
}
