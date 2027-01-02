//! The launcher's one cell: the app list (saved) and what is known of each app on this
//! machine (read again at every start). Jobs run as effects, one build at a time.
use crate::apps::*;
use crate::io::{self, LINES, Log, info, own, release, repo, root_of, tools};
use aio::prelude::*;
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Arc;

/// A tool installs need and this machine lacks.
#[data]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Missing {
    pub tool: String,
    /// How a person gets it by hand.
    pub how: String,
}

#[cell(persist, log_changes, id = "launcher", version = 5, migrate = migrate)]
#[serde(rename_all = "camelCase")]
pub struct Launcher {
    pub registry: Vec<AppDef>,
    /// Catalog ids added once already: one the user removed is not added again.
    pub offered: Vec<String>,
    /// Where apps go ("" = the default).
    pub apps_dir: String,
    /// Build every app from its source, also one with a ready-made build.
    pub from_source: bool,
    #[default("grid")]
    pub view: String,
    #[default("name")]
    pub sort: String,
    #[transient]
    pub runs: Runs,
    #[transient]
    pub checking: bool,
    /// The last finished update check (ms, 0 = never).
    #[transient]
    pub checked_at: i64,
    #[transient]
    pub missing: Vec<Missing>,
    /// What the setup of the missing tools does now ("" = nothing).
    #[transient]
    pub setup_step: String,
    #[transient]
    pub setup_error: String,
    /// Commits a run from source can take (an installed launcher: the `updates` cell).
    #[transient]
    pub behind: u32,
    #[transient]
    pub updating: bool,
    #[transient]
    pub update_error: String,
    /// The build cache's size in bytes (None = not measured).
    #[transient]
    pub cache: Option<u64>,
}

/// The defaults v2 of the aio launcher shipped: every later one is new to its store.
const V2: [&str; 13] = [
    "amui",
    "mdview",
    "bsv",
    "fixable",
    "mushradar",
    "cc",
    "spacy",
    "netmap",
    "machine",
    "llama-master",
    "protector",
    "writy",
    "fjssm",
];

/// The aio launcher's v1 to v4. Older entries lack fields: serde's defaults fill them, the catalog refreshes them.
fn migrate(mut old: Value, from: u32) -> std::result::Result<Launcher, String> {
    if from < 3 {
        old["offered"] = serde_json::json!(V2);
    }
    serde_json::from_value(old).map_err(|e| format!("the saved app list: {e}"))
}

/// One build at a time: parallel `am fix` runs race on aio's shared install, parallel builds swamp the machine.
static TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Job {
    Install,
    Reinstall,
    Uninstall,
    Fix,
}

/// How an app comes: its release's ready-made build, or its newest source built here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    Ready,
    Source,
    /// Ready-made when there is one.
    Best,
}

fn key(id: &str) -> String {
    format!("app:{id}")
}

/// What is on disk of one app.
#[data]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub commit: String,
    pub artifact: String,
    pub info: Info,
    pub lacks: Vec<String>,
}

/// What one app's update check found; `head` "" = it failed, `error` says why.
#[data]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Checked {
    pub head: String,
    /// The newest release with a build for this system ("" = none).
    pub release: String,
    pub error: String,
    pub latest: Option<Info>,
    pub lacks: Vec<String>,
}

const CHECK_FAILED: &str = "update check: ";

#[methods]
impl Launcher {
    #[on_start]
    pub fn boot(&mut self, cx: &Cx) -> Result {
        (self.registry, self.offered) = with_catalog(&self.registry, &self.offered);
        // a test starts the work it means to see
        if !aio::paths::in_sandbox() {
            self.scan(cx)?;
            self.check(cx)?;
            self.self_check(cx)?;
        }
        Ok(())
    }

    fn root(&self) -> PathBuf {
        root_of(&self.apps_dir)
    }

    fn def(&self, id: &str) -> Result<AppDef> {
        self.registry.iter().find(|d| d.id == id).cloned().ok_or_else(|| Rejected::new(format!("no app {id}")))
    }

    fn any_busy(&self) -> bool {
        self.runs.values().any(Run::busy)
    }

    // ── the list ────────────────────────────────────────────────────────────

    pub fn add_app(&mut self, cx: &Cx, d: AppDef) -> Result {
        check_def(&d, &self.registry).map_err(Rejected::new)?;
        self.registry.push(d);
        self.scan(cx)?;
        self.check(cx)
    }

    /// Take an app off the list. What is installed of it stays on disk.
    pub fn remove_app(&mut self, id: String) -> Result {
        ensure!(!self.runs.get(&id).is_some_and(Run::busy), "{id} is busy");
        self.registry.retain(|d| d.id != id);
        self.runs.remove(&id);
        Ok(())
    }

    pub fn set_view(&mut self, view: String) -> Result {
        ensure!(VIEWS.iter().any(|v| v.0 == view), "no view {view}");
        self.view = view;
        Ok(())
    }

    pub fn set_sort(&mut self, sort: String) -> Result {
        ensure!(SORTS.iter().any(|s| s.0 == sort), "no order {sort}");
        self.sort = sort;
        Ok(())
    }

    pub fn set_apps_dir(&mut self, cx: &Cx, dir: String) -> Result {
        ensure!(!self.any_busy(), "wait for running installs");
        let dir = dir.trim();
        let b = dir.as_bytes();
        let drive = b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/');
        let ok = dir.is_empty() || dir == "~" || drive || ["/", "~/", "~\\"].iter().any(|p| dir.starts_with(p));
        ensure!(ok, "the install folder must be an absolute path (or start with ~/)");
        self.apps_dir = dir.into();
        self.runs.clear();
        self.cache = None;
        self.scan(cx)?;
        self.check(cx)
    }

    /// Build from source always, or take ready-made builds. Installed apps stay as they came.
    pub fn set_from_source(&mut self, cx: &Cx, on: bool) -> Result {
        self.from_source = on;
        self.check(cx)
    }

    // ── what is here, what is new ───────────────────────────────────────────

    /// Read what is installed and built from disk.
    pub fn scan(&mut self, cx: &Cx) -> Result {
        let (root, defs) = (self.root(), self.registry.clone());
        let idle: Vec<AppDef> = defs.into_iter().filter(|d| !self.runs.get(&d.id).is_some_and(Run::busy)).collect();
        cx.run(
            Effect::new("scan", move |h: Handle<Launcher>| async move {
                io::each(idle, 8, |d| {
                    let (h, root) = (h.clone(), root.clone());
                    async move {
                        // an update the computer went down in: the version before comes back.
                        // In turn: a job that began meanwhile owns that copy now
                        if root.join(".prev").join(&d.id).exists() {
                            let _turn = TURN.lock().await;
                            if !h.state().runs.get(&d.id).is_some_and(Run::busy) {
                                repo::restore(&root, &d).await;
                            }
                        }
                        let found = look(&root, &d).await;
                        _ = h.found(d.id, root.to_string_lossy().into(), found);
                    }
                })
                .await;
            })
            .mode(Mode::Newest),
        );
        Ok(())
    }

    /// `root`: where it was found; a folder left since is not news.
    pub fn found(&mut self, id: String, root: String, f: Found) {
        if root != self.root().to_string_lossy() || !self.registry.iter().any(|d| d.id == id) {
            return;
        }
        let r = self.runs.entry(id).or_default();
        if !r.busy() {
            (r.commit, r.artifact, r.info, r.lacks) = (f.commit, f.artifact, f.info, f.lacks);
        }
    }

    /// Ask each repo for its newest commit: a newer one turns Open into Update.
    #[every("1h")]
    pub fn check(&mut self, cx: &Cx) -> Result {
        self.checking = true;
        let (root, defs, source) = (self.root(), self.registry.clone(), self.from_source);
        cx.run(
            Effect::new("check", move |h: Handle<Launcher>| async move {
                let missing = tools::missing().await;
                let git = !missing.iter().any(|m| m.0 == "git");
                _ = h.tools(missing.into_iter().map(|(tool, how)| Missing { tool, how }).collect());
                io::each(defs, 8, |d| {
                    let (h, root) = (h.clone(), root.clone());
                    async move {
                        let known = h.state().runs.get(&d.id).cloned().unwrap_or_default();
                        let mut c = Checked::default();
                        let ready = tag_of(&known.commit).is_some();
                        let newest = release::newest(&root, &d).await;
                        c.release = newest
                            .as_ref()
                            .map_or(known.release.clone(), |r| r.as_ref().map(|r| r.tag.clone()).unwrap_or_default());
                        match newest {
                            // what is here, or would come, is a release
                            Ok(Some(r)) if ready || (known.commit.is_empty() && !source) => {
                                c.head = release::commit(&r)
                            }
                            Err(e) if ready => c.error = format!("{CHECK_FAILED}{e}"),
                            _ if ready => {} // its release is gone: what is here still opens
                            _ => match repo::remote_head(&d).await {
                                Ok(head) => c.head = head,
                                Err(e) if git => c.error = format!("{CHECK_FAILED}{e}"),
                                Err(_) => {} // the setup banner says it once
                            },
                        }
                        let rev = tag_of(&c.head).unwrap_or(&c.head).split(' ').next().unwrap_or("");
                        let seen = known.latest.rev == rev && !known.latest.version.is_empty();
                        if !rev.is_empty() && !seen {
                            c.latest = info::remote(&root, &d, rev).await.ok(); // no info is still an update
                            if let (Some(i), Some(tag)) = (&mut c.latest, tag_of(&c.head)) {
                                i.version = tag.trim_start_matches('v').into();
                            }
                        }
                        if !known.commit.is_empty() {
                            c.lacks = tools::lacking(&d, ready).await;
                        }
                        _ = h.checked_one(d.id, root.to_string_lossy().into(), c);
                    }
                })
                .await;
                _ = h.checked();
            })
            .mode(Mode::Newest),
        );
        Ok(())
    }

    pub fn tools(&mut self, missing: Vec<Missing>) {
        if missing != self.missing {
            self.setup_error.clear(); // that failure is past
        }
        self.missing = missing;
    }

    pub fn checked_one(&mut self, id: String, root: String, c: Checked) {
        if root != self.root().to_string_lossy() || !self.registry.iter().any(|d| d.id == id) {
            return;
        }
        let r = self.runs.entry(id).or_default();
        if let Some(l) = c.latest {
            r.latest = l;
        }
        r.release = c.release;
        if r.busy() {
            return;
        }
        // installed another way while the check ran: that answer is about what was here before
        if !r.commit.is_empty() && !c.head.is_empty() && tag_of(&r.commit).is_some() != tag_of(&c.head).is_some() {
            return;
        }
        if !r.commit.is_empty() {
            r.lacks = c.lacks;
        }
        if !c.head.is_empty() {
            r.remote = c.head;
        }
        if r.error.is_empty() || r.error.starts_with(CHECK_FAILED) {
            r.error = c.error; // an install's error stays
        }
    }

    pub fn checked(&mut self, cx: &Cx) {
        self.checking = false;
        self.checked_at = cx.now();
    }

    // ── jobs on one app ─────────────────────────────────────────────────────

    fn start_job(&mut self, cx: &Cx, id: &str, job: Job, way: Way) -> Result {
        let (d, source) = (self.def(id)?, self.from_source);
        ensure!(job == Job::Uninstall || runs_on(&d, HOST), "{} does not run on this system", d.name);
        let r = self.runs.entry(id.into()).or_default();
        if r.busy() {
            return Ok(());
        }
        // an installed app stays as it came
        let way = match (way, r.commit.as_str()) {
            (Way::Best, "") if source => Way::Source,
            (Way::Best, "") => Way::Best,
            (Way::Best, c) if tag_of(c).is_some() => Way::Ready,
            (Way::Best, _) => Way::Source,
            (way, _) => way,
        };
        (r.step, r.since, r.error) = ("Waiting for its turn…".into(), cx.now(), String::new());
        let (root, all) = (self.root(), self.registry.clone());
        cx.run(Effect::new(&key(id), move |h: Handle<Launcher>| async move {
            let _turn = TURN.lock().await;
            let why = work(&h, &root, &d, &all, job, way).await.err().unwrap_or_default();
            LINES.update(|m| _ = m.remove(&d.id));
            _ = h.ended(d.id, why);
        }));
        Ok(())
    }

    /// Install or update: download its ready-made build, or clone or fetch and build; then what it calls at run time.
    pub fn install(&mut self, cx: &Cx, id: String) -> Result {
        self.start_job(cx, &id, Job::Install, Way::Best)
    }

    /// Install it from its source (`true`) or its ready-made build, over how it is here now.
    pub fn switch(&mut self, cx: &Cx, id: String, source: bool) -> Result {
        self.start_job(cx, &id, Job::Install, if source { Way::Source } else { Way::Ready })
    }

    /// Delete the app's files, then install it fresh.
    pub fn reinstall(&mut self, cx: &Cx, id: String) -> Result {
        self.start_job(cx, &id, Job::Reinstall, Way::Best)
    }

    /// Delete the app's files; its profile stays.
    pub fn uninstall(&mut self, cx: &Cx, id: String) -> Result {
        self.start_job(cx, &id, Job::Uninstall, Way::Best)
    }

    /// Install what an installed app still misses.
    pub fn fix(&mut self, cx: &Cx, id: String) -> Result {
        self.start_job(cx, &id, Job::Fix, Way::Best)
    }

    /// Update every app that has one: all queue, one builds at a time.
    pub fn update_all(&mut self, cx: &Cx) -> Result {
        let none = Run::default();
        let new = |d: &&AppDef| has_update(d, self.runs.get(&d.id).unwrap_or(&none));
        let ids: Vec<String> = self.registry.iter().filter(new).map(|d| d.id.clone()).collect();
        ids.iter().try_for_each(|id| self.start_job(cx, id, Job::Install, Way::Best))
    }

    /// Stop an app's job. An update goes back to the version before.
    pub fn cancel(&mut self, cx: &Cx, id: String) -> Result {
        let (d, root) = (self.def(&id)?, self.root());
        let Some(r) = self.runs.get_mut(&id).filter(|r| r.busy()) else { return Ok(()) };
        r.step = "Cancelling…".into();
        cx.abort(&key(&id)); // dropped, it kills what it runs
        cx.run(
            Effect::new(&format!("{}:undo", key(&id)), move |h: Handle<Launcher>| async move {
                let _turn = TURN.lock().await;
                repo::restore(&root, &d).await;
                LINES.update(|m| _ = m.remove(&d.id));
                _ = h.ended(d.id.clone(), String::new());
                _ = h.found(d.id.clone(), root.to_string_lossy().into(), look(&root, &d).await);
            })
            .mode(Mode::First),
        );
        Ok(())
    }

    pub fn step(&mut self, id: String, step: String) {
        if let Some(r) = self.runs.get_mut(&id).filter(|r| r.busy()) {
            r.step = step;
        }
    }

    /// The source is here (and not built yet).
    pub fn fetched(&mut self, id: String, commit: String, info: Info) {
        let r = self.runs.entry(id).or_default();
        (r.remote, r.commit, r.info) = (commit.clone(), commit, info);
        r.artifact.clear();
    }

    pub fn built(&mut self, id: String, artifact: String, info: Info) {
        let r = self.runs.entry(id).or_default();
        (r.artifact, r.info) = (artifact, info);
    }

    /// The version before is back; `remote` stays, so the update is offered again.
    pub fn restored(&mut self, id: String, f: Found) {
        let r = self.runs.entry(id).or_default();
        (r.commit, r.artifact, r.info, r.lacks) = (f.commit, f.artifact, f.info, f.lacks);
    }

    pub fn lacks(&mut self, id: String, lacks: Vec<String>) {
        self.runs.entry(id).or_default().lacks = lacks;
    }

    /// Nothing of it is on disk any more.
    pub fn gone(&mut self, id: String) {
        let r = self.runs.entry(id).or_default();
        (r.commit, r.artifact, r.info, r.lacks) = Default::default();
    }

    pub fn ended(&mut self, id: String, error: String) {
        if let Some(r) = self.runs.get_mut(&id) {
            r.step.clear();
            r.error = error;
        }
    }

    pub fn dismiss_error(&mut self, id: String) {
        if let Some(r) = self.runs.get_mut(&id) {
            r.error.clear();
        }
    }

    pub fn open(&mut self, cx: &Cx, id: String) -> Result {
        let (d, root) = (self.def(&id)?, self.root());
        ensure!(runs_on(&d, HOST), "{} does not run on this system", d.name);
        let Some(r) = self.runs.get_mut(&id).filter(|r| !r.artifact.is_empty()) else {
            reject!("{} is not built", d.name)
        };
        ensure!(!r.busy(), "{} is busy", d.name);
        r.error.clear();
        let artifact = PathBuf::from(&r.artifact);
        cx.run(
            Effect::new(&format!("open:{id}"), move |h: Handle<Launcher>| async move {
                if let Err(e) = io::open::open(&root, &d, &artifact).await {
                    _ = h.open_failed(d.id, e);
                }
            })
            .mode(Mode::First),
        );
        Ok(())
    }

    pub fn open_failed(&mut self, id: String, error: String) {
        if let Some(r) = self.runs.get_mut(&id) {
            r.error = error;
        }
    }

    // ── the tools, the cache, the launcher itself ───────────────────────────

    /// Install the tools `missing` names.
    pub fn install_tools(&mut self, cx: &Cx) -> Result {
        if !self.setup_step.is_empty() {
            return Ok(());
        }
        (self.setup_step, self.setup_error) = ("Starting…".into(), String::new());
        cx.run(Effect::new("setup", |h: Handle<Launcher>| async move {
            let say = |s: &str| _ = h.setup_says(s.into());
            let why = tools::setup(&say).await.err().unwrap_or_default();
            let left = tools::missing().await.into_iter().map(|(tool, how)| Missing { tool, how }).collect();
            _ = h.setup_ended(why, left);
        }));
        Ok(())
    }

    pub fn setup_says(&mut self, step: String) {
        self.setup_step = step;
    }

    pub fn setup_ended(&mut self, cx: &Cx, error: String, left: Vec<Missing>) -> Result {
        self.setup_step.clear();
        (self.setup_error, self.missing) = (error, left);
        if self.missing.is_empty() { self.check(cx) } else { Ok(()) }
    }

    pub fn dismiss_setup(&mut self) {
        self.setup_error.clear();
    }

    /// Measure the build cache.
    pub fn measure(&mut self, cx: &Cx) -> Result {
        let at = self.root().join(".target");
        cx.run(
            Effect::new("cache", |h: Handle<Launcher>| async move {
                _ = h.measured(io::off(move || io::size_of(&at)).await.unwrap_or(0));
            })
            .mode(Mode::First),
        );
        Ok(())
    }

    pub fn measured(&mut self, bytes: u64) {
        self.cache = Some(bytes);
    }

    /// Delete what Rust builds left: the next one starts from nothing, no app is touched.
    pub fn clean_cache(&mut self, cx: &Cx) -> Result {
        ensure!(!self.any_busy(), "wait for running installs");
        self.cache = None;
        let at = self.root().join(".target");
        cx.run(Effect::new("cache", |h: Handle<Launcher>| async move {
            let _turn = TURN.lock().await;
            let left = io::off(move || {
                _ = io::remove(&at);
                io::size_of(&at)
            });
            _ = h.measured(left.await.unwrap_or(0));
        }));
        Ok(())
    }

    /// A run from source: how many commits its upstream is ahead.
    #[every("6h")]
    pub fn self_check(&mut self, cx: &Cx) -> Result {
        cx.run(
            Effect::new("self-check", |h: Handle<Launcher>| async move {
                if let Some(dir) = own::checkout().filter(|_| !crate::installed()) {
                    match own::behind(&dir).await {
                        Ok(n) => _ = h.self_checked(n),
                        Err(e) => Log::setup().write(&e), // offline is no news
                    }
                }
            })
            .mode(Mode::First),
        );
        Ok(())
    }

    pub fn self_checked(&mut self, behind: u32) {
        self.behind = behind;
    }

    /// A run from source: take the new commits, build, and restart into them.
    pub fn self_update(&mut self, cx: &Cx) -> Result {
        ensure!(!self.any_busy(), "wait for running installs, then update the launcher");
        if self.updating {
            return Ok(());
        }
        (self.updating, self.update_error) = (true, String::new());
        cx.run(Effect::new("self-update", |h: Handle<Launcher>| async move {
            let _turn = TURN.lock().await;
            let done = match own::checkout() {
                Some(dir) => own::update(&dir).await,
                None => Err("this launcher does not run from its source".into()),
            };
            _ = h.self_updated(done.err().unwrap_or_default());
        }));
        Ok(())
    }

    /// Built and starting (`error` ""), or why not.
    pub fn self_updated(&mut self, error: String) {
        if error.is_empty() {
            self.behind = 0;
        }
        self.updating = false;
        self.update_error = error;
    }
}

/// What is on disk of `d`.
async fn look(root: &std::path::Path, d: &AppDef) -> Found {
    let commit = repo::local_head(root, d).await;
    if commit.is_empty() {
        return Found::default();
    }
    let ready = tag_of(&commit).is_some();
    let artifact = repo::artifact_of(&repo::work_of(root, d)).map(|p| p.to_string_lossy().into_owned());
    Found {
        commit,
        artifact: artifact.unwrap_or_default(),
        info: info::local(root, d).await,
        lacks: tools::lacking(d, ready).await,
    }
}

/// One job, start to end; what it returns is the card's error.
async fn work(h: &Handle<Launcher>, root: &std::path::Path, d: &AppDef, all: &[AppDef], job: Job, way: Way) -> io::Res {
    let (id, log) = (d.id.clone(), repo::log_of(root, d));
    let say: Arc<dyn Fn(&str) + Send + Sync> = Arc::new({
        let (h, id) = (h.clone(), id.clone());
        move |s: &str| {
            LINES.update(|m| _ = m.remove(&id));
            _ = h.step(id.clone(), s.into());
        }
    });
    if matches!(job, Job::Uninstall | Job::Reinstall) {
        say("Removing…");
        let (root, d, all) = (root.to_path_buf(), d.clone(), all.to_vec());
        io::off(move || repo::uninstall(&root, &d, &all)).await??;
        _ = h.gone(id.clone());
    }
    match job {
        Job::Uninstall => return Ok(()),
        Job::Fix => say("Fixing…"),
        Job::Install | Job::Reinstall => {
            let found = match way {
                Way::Source => None,
                Way::Ready => {
                    let r = release::newest(root, d).await?;
                    Some(r.ok_or_else(|| format!("{} has no ready-made build for this system", d.name))?)
                }
                Way::Best => match release::newest(root, d).await {
                    Ok(r) => r,
                    Err(e) if !tools::missing().await.is_empty() => return Err(e), // nor can it be built yet
                    Err(_) => None,
                },
            };
            match found {
                Some(r) => download(h, root, d, &r, &*say).await?,
                None => build(h, root, d, &*say, &log).await?,
            }
        }
    }
    repo::prune(root, all).await;
    // what it calls at run time; a failure leaves the app installed, with a Fix button
    let ready = release::installed(&root.join(&d.id)).is_some();
    let done = tools::provide(d, ready, &*say, &log).await;
    _ = h.lacks(id, tools::lacking(d, ready).await);
    done
}

/// Take the ready-made build; until it is whole, what was here stays.
async fn download(
    h: &Handle<Launcher>,
    root: &std::path::Path,
    d: &AppDef,
    r: &release::Release,
    say: tools::Say<'_>,
) -> io::Res {
    say("Downloading…");
    repo::own(root)?;
    io::write(&repo::log_of(root, d).file, "")?;
    let at = release::install(root, d, r, say).await?;
    let info = info::local(root, d).await;
    _ = h.fetched(d.id.clone(), release::commit(r), info.clone());
    _ = h.built(d.id.clone(), at.to_string_lossy().into(), info);
    Ok(())
}

async fn build(h: &Handle<Launcher>, root: &std::path::Path, d: &AppDef, say: tools::Say<'_>, log: &Log) -> io::Res {
    let gone: Vec<String> = tools::missing().await.into_iter().map(|m| m.0).collect();
    if !gone.is_empty() {
        return Err(format!("{} missing: press “Install” at the top first", gone.join(", ")));
    }
    let had = h.state().runs.get(&d.id).cloned().unwrap_or_default();
    say("Downloading…");
    repo::own(root)?;
    io::write(&log.file, "")?; // this build's own log
    if tag_of(&had.commit).is_some() {
        repo::set_aside(root, d).await?; // a clone takes its place
    } else if !had.artifact.is_empty() {
        repo::keep(root, d, &had.commit).await;
    }
    let made: io::Res = async {
        let commit = repo::fetch(root, d).await?;
        _ = h.fetched(d.id.clone(), commit, info::local(root, d).await);
        let x = tools::for_build(root, d, say, log).await?;
        say("Building…");
        let at = repo::build(root, d, &x).await?;
        _ = h.built(d.id.clone(), at.to_string_lossy().into(), info::local(root, d).await);
        Ok(())
    }
    .await;
    match made {
        Err(e) if repo::restore(root, d).await => {
            _ = h.restored(d.id.clone(), look(root, d).await);
            Err(format!("{e}\nThe version you had is kept."))
        }
        r => {
            repo::drop_kept(root, d).await;
            r
        }
    }
}
