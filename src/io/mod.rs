//! Everything outside the state: programs, files, downloads. Called from the cell's effects only.
pub mod info;
pub mod open;
pub mod own;
pub mod release;
pub mod repo;
pub mod tools;

use aio::process::Command;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

/// Why it failed, in words for the person.
pub type Res<T = ()> = Result<T, String>;

/// Each running job's newest output line, by app id (shown live, never saved).
pub static LINES: aio::ui::LiveValue<BTreeMap<String, String>> = aio::ui::LiveValue::new(BTreeMap::new());

static BASE: OnceLock<PathBuf> = OnceLock::new();

/// The launcher's own folder, from `main`; a test's is in its sandbox.
pub fn set_base(dir: &Path) {
    _ = BASE.set(dir.into());
}

pub fn base() -> PathBuf {
    BASE.get().cloned().unwrap_or_else(|| home().join(".aio-launcher"))
}

pub fn home() -> PathBuf {
    aio::paths::user_home()
}

/// What the launcher downloads: programs apps need (bin), its own ax, MinGit on Windows, the setup log.
pub fn tools_dir() -> PathBuf {
    base().join("tools")
}

pub fn default_root() -> PathBuf {
    base().join("apps")
}

/// The apps folder of a setting ("" = the default).
pub fn root_of(setting: &str) -> PathBuf {
    match setting.strip_prefix('~') {
        _ if setting.is_empty() => default_root(),
        Some(rest) => home().join(rest.trim_start_matches(['/', '\\'])),
        None => setting.into(),
    }
}

/// Where rustup puts cargo.
pub fn cargo_bin() -> PathBuf {
    std::env::var_os("CARGO_HOME").map_or_else(|| home().join(".cargo"), PathBuf::from).join("bin")
}

/// Where tools live when a desktop start (Finder, a menu) gave no shell PATH.
/// The launcher's own are last: a program the person installed wins.
fn tool_dirs() -> Vec<PathBuf> {
    let mut all = vec![home().join(".deno/bin"), cargo_bin(), home().join(".local/bin"), tools_dir().join("bin")];
    if cfg!(target_os = "macos") {
        all.extend(["/opt/homebrew/bin".into(), "/usr/local/bin".into()]);
    }
    if cfg!(windows) {
        all.push(tools_dir().join("git/cmd"));
    }
    all
}

/// Extra environment of a build: folders put before the PATH, and variables.
#[derive(Clone, Debug, Default)]
pub struct Extra {
    pub first: Vec<PathBuf>,
    pub vars: Vec<(String, String)>,
}

fn path_dirs(first: &[PathBuf]) -> Vec<PathBuf> {
    let have = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect::<Vec<_>>()).unwrap_or_default();
    let mut all: Vec<PathBuf> = vec![];
    // a test's stand-ins win over this machine's tools
    let stand_ins = if aio::paths::in_sandbox() { tool_dirs() } else { vec![] };
    for d in stand_ins.into_iter().chain(first.iter().cloned()).chain(have).chain(tool_dirs()) {
        if !d.as_os_str().is_empty() && !all.contains(&d) {
            all.push(d);
        }
    }
    all
}

/// The PATH a child gets.
pub fn path_env(first: &[PathBuf]) -> std::ffi::OsString {
    std::env::join_paths(path_dirs(first)).unwrap_or_default()
}

/// `cmd` on the PATH the launcher gives its children.
pub fn which(cmd: &str, first: &[PathBuf]) -> Option<PathBuf> {
    let exts: &[&str] = if cfg!(windows) { &[".exe", ".cmd", ".bat"] } else { &[""] };
    path_dirs(first).iter().flat_map(|d| exts.iter().map(move |x| d.join(format!("{cmd}{x}")))).find(|p| p.is_file())
}

/// Where a job's output goes: its log file, and (an app's) its card.
#[derive(Clone, Debug)]
pub struct Log {
    pub file: PathBuf,
    pub id: Option<String>,
}

impl Log {
    pub fn setup() -> Self {
        Log { file: tools_dir().join("setup.log"), id: None }
    }

    pub fn write(&self, line: &str) {
        let open = std::fs::OpenOptions::new().append(true).create(true).open(&self.file);
        _ = open.and_then(|mut f| writeln!(f, "{line}"));
    }

    fn heard(&self, line: &str) {
        let line = plain(line);
        self.write(&line);
        if let (Some(id), false) = (&self.id, line.trim().is_empty()) {
            LINES.update(|m| _ = m.insert(id.clone(), line.trim().into()));
        }
    }
}

/// `s` without terminal colours.
pub fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\x1b' && it.next_if_eq(&'[').is_some() {
            while it.next().is_some_and(|c| !c.is_ascii_alphabetic()) {}
        } else if c != '\x1b' {
            out.push(c);
        }
    }
    out
}

/// The last `n` lines with words in them.
pub fn tail(s: &str, n: usize) -> String {
    let all: Vec<&str> = s.lines().map(str::trim_end).filter(|l| !l.is_empty()).collect();
    all[all.len().saturating_sub(n)..].join("\n")
}

pub struct Out {
    pub ok: bool,
    /// stdout, trimmed.
    pub out: String,
    /// stdout, then stderr.
    pub all: String,
}

/// Run a program to its end. Dropped (a cancelled job), its whole process tree is killed.
pub async fn run(cmd: &str, args: &[&str], cwd: &Path, x: &Extra, log: Option<&Log>) -> Res<Out> {
    if !cwd.is_dir() {
        return Err(format!("folder not found: {}", cwd.display()));
    }
    let program = if Path::new(cmd).is_absolute() { Some(cmd.into()) } else { which(cmd, &x.first) };
    let program = program.ok_or_else(|| format!("{cmd} is not installed"))?;
    // no prompt may wait on a person: a git login window would hang the update check;
    // a stalled git transfer gives up instead of holding a check forever
    let quiet = [
        ("GIT_TERMINAL_PROMPT", "0"),
        ("GCM_INTERACTIVE", "never"),
        ("NO_COLOR", "1"),
        ("GIT_HTTP_LOW_SPEED_LIMIT", "1000"),
        ("GIT_HTTP_LOW_SPEED_TIME", "30"),
    ];
    let mut c = Command::new(program).args(args).cwd(cwd).env("PATH", path_env(&x.first));
    for (k, v) in quiet {
        c = c.env(k, v);
    }
    for (k, v) in &x.vars {
        c = c.env(k, v);
    }
    if let Some(log) = log.cloned() {
        log.write(&format!("$ {cmd} {}", args.join(" ")));
        c = c.on_line(move |l, _| log.heard(l));
    }
    let o = c.run(None).await.map_err(|e| e.to_string())?;
    let all = plain(&format!("{}\n{}", o.stdout, o.stderr));
    Ok(Out { ok: o.status.success(), out: plain(&o.stdout).trim().into(), all })
}

/// What git says when a repo needs a login (private) or does not exist.
pub fn git_why(all: &str) -> Option<String> {
    const NO: [&str; 5] = [
        "could not read Username",
        "Authentication failed",
        "Repository not found",
        "repository not found",
        "terminal prompts disabled",
    ];
    NO.iter().any(|m| all.contains(m)).then(|| "no access: the repo is private (needs a git login) or gone".into())
}

/// [`run`] with its output logged; a failure is `what` and the output's end.
pub async fn sh(cmd: &str, args: &[&str], cwd: &Path, log: &Log, what: &str, x: &Extra) -> Res<String> {
    let r = run(cmd, args, cwd, x, Some(log)).await?;
    if r.ok {
        return Ok(r.out);
    }
    let why = if cmd == "git" { git_why(&r.all) } else { None };
    Err(why.unwrap_or_else(|| format!("{what} failed:\n{}", tail(&r.all, 6))))
}

/// Work that blocks (files, a download), off the async threads.
pub async fn off<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Res<T> {
    tokio::task::spawn_blocking(f).await.map_err(|e| e.to_string())
}

/// GET `url`, at most `max` bytes; None = it is not there (404).
pub async fn get(url: &str, max: u64, limit: Duration) -> Res<Option<Vec<u8>>> {
    use aio::ureq;
    let url = url.to_string();
    if aio::paths::in_sandbox() {
        return Ok(tokio::fs::read(url).await.ok()); // a test reaches no network: a file stands in
    }
    off(move || {
        let cfg = ureq::Agent::config_builder().timeout_global(Some(limit)).build();
        match aio::capabilities::agent("launcher", cfg).get(&url).call() {
            Err(ureq::Error::StatusCode(404)) => Ok(None),
            Err(e) => Err(format!("{url}: {e}")),
            Ok(mut r) => {
                r.body_mut().with_config().limit(max).read_to_vec().map(Some).map_err(|e| format!("{url}: {e}"))
            }
        }
    })
    .await?
}

/// Where `url` sends its caller (None = nowhere, or it is not there).
pub async fn redirect(url: &str, limit: Duration) -> Res<Option<String>> {
    use aio::ureq;
    let url = url.to_string();
    off(move || {
        let cfg = ureq::Agent::config_builder().timeout_global(Some(limit)).max_redirects(0).build();
        match aio::capabilities::agent("launcher", cfg).get(&url).call() {
            Err(ureq::Error::StatusCode(404)) => Ok(None),
            Err(e) => Err(format!("{url}: {e}")),
            Ok(r) => Ok(r.headers().get("location").and_then(|l| l.to_str().ok()).map(str::to_string)),
        }
    })
    .await?
}

/// Save a small file that may not be there; whether it was.
pub async fn keep_file(url: &str, to: &Path) -> bool {
    match get(url, 8 << 20, Duration::from_secs(20)).await {
        Ok(Some(b)) => write(to, b).is_ok(),
        _ => false,
    }
}

/// Sets its flag when dropped: a cancelled download stops reading.
struct Gone(Arc<AtomicBool>);

impl Drop for Gone {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// Download `url` into `to` (at most 1 GB, an hour), refused unless it has the SHA-256 `want`.
/// `told` hears each whole percent.
pub async fn save_checked(url: &str, want: &str, to: &Path, told: &(dyn Fn(u64) + Send + Sync)) -> Res {
    use aio::ureq;
    let (url, to, want) = (url.to_string(), to.to_path_buf(), want.to_string());
    let gone = Gone(Arc::default());
    let (stop, (tx, mut rx)) = (gone.0.clone(), tokio::sync::mpsc::unbounded_channel());
    let work = off(move || -> Res {
        let say = |e: &dyn std::fmt::Display| format!("{url}: {e}");
        std::fs::create_dir_all(to.parent().unwrap_or(&to)).map_err(|e| say(&e))?;
        let (mut from, all): (Box<dyn Read>, u64) = if aio::paths::in_sandbox() {
            let f = std::fs::File::open(&url).map_err(|e| say(&e))?;
            let n = f.metadata().map_or(0, |m| m.len());
            (Box::new(f), n)
        } else {
            let cfg = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(3600))).build();
            let r = aio::capabilities::agent("launcher", cfg).get(&url).call().map_err(|e| say(&e))?;
            let n = r.body().content_length().unwrap_or(0);
            (Box::new(r.into_body().into_with_config().limit(1 << 30).reader()), n)
        };
        let (mut out, mut sum) = (std::fs::File::create(&to).map_err(|e| say(&e))?, Sha256::new());
        let (mut buf, mut done, mut last) = (vec![0; 1 << 16], 0u64, 0);
        loop {
            if stop.load(Ordering::Relaxed) {
                return Err("cancelled".into());
            }
            let n = from.read(&mut buf).map_err(|e| say(&e))?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n]).map_err(|e| say(&e))?;
            sum.update(&buf[..n]);
            done += n as u64;
            let now = (done * 100).checked_div(all).unwrap_or(0);
            if now > last {
                last = now;
                _ = tx.send(now);
            }
        }
        out.sync_all().map_err(|e| say(&e))?;
        same_sum(&url, &want, sum)
    });
    let mut work = std::pin::pin!(work);
    loop {
        tokio::select! {
            r = &mut work => return r?,
            Some(n) = rx.recv() => told(n),
        }
    }
}

fn same_sum(url: &str, want: &str, sum: Sha256) -> Res {
    let got: String = sum.finalize().iter().map(|x| format!("{x:02x}")).collect();
    if got.eq_ignore_ascii_case(want) {
        Ok(())
    } else {
        Err(format!("{url} does not match its checksum: not installed"))
    }
}

/// Download a tool or an installer (at most 1 GB, 20 minutes).
pub async fn download(url: &str) -> Res<Vec<u8>> {
    get(url, 1 << 30, Duration::from_secs(1200)).await?.ok_or_else(|| format!("{url}: not found"))
}

/// [`download`], refused unless it has this SHA-256.
pub async fn download_checked(url: &str, want: &str) -> Res<Vec<u8>> {
    let b = download(url).await?;
    same_sum(url, want, Sha256::new_with_prefix(&b)).map(|()| b)
}

pub fn write(at: &Path, b: impl AsRef<[u8]>) -> Res {
    let dir = at.parent().unwrap_or(at);
    std::fs::create_dir_all(dir).and_then(|_| std::fs::write(at, b)).map_err(|e| format!("{}: {e}", at.display()))
}

/// Delete a file or folder that may not be there.
pub fn remove(at: &Path) -> Res {
    let gone = match std::fs::symlink_metadata(at) {
        Ok(m) if m.is_dir() => std::fs::remove_dir_all(at),
        Ok(_) => std::fs::remove_file(at),
        Err(_) => return Ok(()),
    };
    gone.map_err(|e| format!("{}: {e}", at.display()))
}

/// [`remove`] of what may be big, off the async threads.
pub async fn clear(at: &Path) -> Res {
    let at = at.to_path_buf();
    off(move || remove(&at)).await?
}

/// Windows keeps a running app's folder: said so instead of by its number.
pub fn held(name: &str, e: String) -> String {
    let held = cfg!(windows) && ["os error 5)", "os error 32)"].iter().any(|x| e.contains(x));
    if held { format!("{name} is running: close it, then try again") } else { e }
}

pub use repo::own as own_dir;

/// The `[app] id` of the aio-rs app in `dir`.
fn read_id(dir: &Path) -> Option<String> {
    repo::app_key(dir, "id")
}

/// The names in a folder (none = no folder).
pub fn names(dir: &Path) -> Vec<String> {
    let all = std::fs::read_dir(dir).into_iter().flatten().flatten();
    all.map(|e| e.file_name().to_string_lossy().into_owned()).collect()
}

/// A folder's size on disk, symlinks not followed.
pub fn size_of(dir: &Path) -> u64 {
    std::fs::read_dir(dir).into_iter().flatten().flatten().fold(0, |sum, e| {
        sum + match e.metadata() {
            Ok(m) if m.is_dir() => size_of(&e.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        }
    })
}

/// Run `f` on every item at once, at most `width` at a time.
pub async fn each<T, F>(items: Vec<T>, width: usize, f: impl Fn(T) -> F)
where
    F: Future<Output = ()> + Send + 'static,
{
    let turns = Arc::new(tokio::sync::Semaphore::new(width));
    let mut set = tokio::task::JoinSet::new();
    for i in items {
        let (turns, work) = (turns.clone(), f(i));
        set.spawn(async move {
            let _turn = turns.acquire_owned().await;
            work.await;
        });
    }
    while set.join_next().await.is_some() {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_reads_as_a_terminal_shows_it() {
        assert_eq!(plain("\x1b[1;32mok\x1b[0m done"), "ok done");
        assert_eq!(tail("a\n\nb\nc\n", 2), "b\nc");
    }

    #[test]
    fn the_install_folder_setting_reads_home() {
        let _world = aio::paths::sandbox();
        assert_eq!(root_of("~/apps"), home().join("apps"));
        assert_eq!(root_of("/srv/apps"), PathBuf::from("/srv/apps"));
        assert!(root_of("").ends_with(".aio-launcher/apps"));
    }

    #[test]
    fn a_private_repo_is_said_in_words() {
        assert!(git_why("fatal: could not read Username for 'https://github.com'").is_some());
        assert!(git_why("fatal: unable to access").is_none());
    }
}
