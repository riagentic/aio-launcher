//! The tools builds and apps need: found, and installed when missing.
use super::repo::{is_rs, work_of};
use super::{
    Extra, Log, Res, cargo_bin, download, download_checked, home, remove, run, sh, tail, tools_dir, which, write,
};
use crate::apps::{AppDef, HOST};
use crate::needs::*;
use std::path::{Path, PathBuf};
use std::time::Duration;

const ARCH: &str = std::env::consts::ARCH;
const EXE: &str = std::env::consts::EXE_SUFFIX;

/// Says what a job does now.
pub type Say<'a> = &'a (dyn Fn(&str) + Send + Sync);

/// Apple ships /usr/bin/git as a stub: it works only once the Command Line Tools are in.
async fn apple_tools() -> bool {
    run("xcode-select", &["-p"], &home(), &Extra::default(), None).await.is_ok_and(|r| r.ok)
}

async fn present(tool: &str) -> bool {
    match which(tool, &[]) {
        Some(p) if HOST == "darwin" && p == Path::new("/usr/bin/git") => apple_tools().await,
        p => p.is_some(),
    }
}

fn package_manager() -> Option<&'static str> {
    BASE_PACKAGES.iter().map(|(pm, _)| *pm).find(|pm| which(pm, &[]).is_some())
}

/// How a person gets `tool` by hand.
fn how_to(tool: &str) -> String {
    match (tool, HOST) {
        ("deno" | "am", "windows") => {
            "irm https://raw.githubusercontent.com/riagentic/aio/main/install.ps1 | iex".into()
        }
        ("deno" | "am", _) => "curl -fsSL https://raw.githubusercontent.com/riagentic/aio/main/install.sh | sh".into(),
        (_, "windows") => "winget install Git.Git".into(),
        (_, "darwin") => "xcode-select --install".into(),
        _ => package_manager().map_or("your package manager".into(), |pm| sudo_line(&install_cmds(pm, &BASE_PACKAGES))),
    }
}

/// The tools an install needs that this machine lacks: (tool, how to get it by hand).
pub async fn missing() -> Vec<(String, String)> {
    let mut gone = vec![];
    for t in tools_for(HOST) {
        if !present(t).await {
            gone.push((t.to_string(), how_to(t)));
        }
    }
    gone
}

/// Install every missing tool, one step at a time. Err names what is still missing.
pub async fn setup(say: Say<'_>) -> Res {
    let log = Log::setup();
    tokio::fs::create_dir_all(tools_dir()).await.map_err(|e| e.to_string())?;
    let gone: Vec<String> = missing().await.into_iter().map(|m| m.0).collect();
    for step in plan_setup(HOST, &gone) {
        say(step_label(HOST, step));
        match step {
            Step::Packages => linux_packages(&log, &BASE_PACKAGES, "git and curl").await?,
            Step::Git if HOST == "windows" => min_git(&log).await?,
            Step::Git => apple_git().await?,
            Step::Aio => aio_installer(&log).await?,
        }
    }
    let left: Vec<String> = missing().await.into_iter().map(|m| m.0).collect();
    if left.is_empty() {
        Ok(())
    } else {
        Err(format!("still missing: {}. See {}", left.join(", "), log.file.display()))
    }
}

/// `packages` as root, through the desktop's own password window.
async fn linux_packages(log: &Log, packages: &Packages, what: &str) -> Res {
    let pm = package_manager().ok_or_else(|| format!("install {what} with your package manager, then try again"))?;
    let cmds = install_cmds(pm, packages);
    let by_hand = format!("Or run this in a terminal, then try again:\n{}", sudo_line(&cmds));
    if which("pkexec", &[]).is_none() {
        return Err(by_hand);
    }
    let line = cmds.join(" && ");
    let r = run("pkexec", &["/bin/sh", "-c", &line], &home(), &Extra::default(), Some(log)).await?;
    if r.ok { Ok(()) } else { Err(format!("installing {what} failed:\n{}\n{by_hand}", tail(&r.all, 3))) }
}

pub fn system32(exe: &str) -> String {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    format!(r"{root}\System32\{exe}")
}

/// MinGit into tools/git: checksum first, unpacked by Windows' own tar.
async fn min_git(log: &Log) -> Res {
    let (url, sum) = mingit(ARCH).ok_or_else(|| format!("no git download for {ARCH}"))?;
    let (dir, part, zip) = (tools_dir().join("git"), tools_dir().join("git.part"), tools_dir().join("mingit.zip"));
    write(&zip, download_checked(url, sum).await?)?;
    super::clear(&part).await?;
    tokio::fs::create_dir_all(&part).await.map_err(|e| e.to_string())?;
    let args = ["-xf", &zip.to_string_lossy(), "-C", &part.to_string_lossy()];
    let done = sh(&system32("tar.exe"), &args, &home(), log, "unpacking git", &Extra::default()).await;
    _ = remove(&zip);
    done?;
    super::clear(&dir).await?;
    tokio::fs::rename(&part, &dir).await.map_err(|e| e.to_string())
}

/// Apple's installer window brings git and a C compiler; wait for it (up to 30 min).
async fn apple_git() -> Res {
    let r = run("xcode-select", &["--install"], &home(), &Extra::default(), None).await?; // opens the window, returns at once
    if !r.ok {
        return Err(format!("Apple's installer did not open:\n{}", tail(&r.all, 3)));
    }
    for _ in 0..360 {
        tokio::time::sleep(Duration::from_secs(5)).await;
        if apple_tools().await {
            return Ok(());
        }
    }
    Err("Apple's Command Line Tools did not finish installing: try again".into())
}

/// An official installer script: fetched whole, run, deleted.
async fn script(url: &str, shell: &str, args: &[&str], log: &Log, what: &str, x: &Extra) -> Res {
    let ps = shell == "powershell";
    let at = tools_dir().join(format!("installer-{}.{}", std::process::id(), if ps { "ps1" } else { "sh" }));
    write(&at, download(url).await?)?;
    let file = at.to_string_lossy().into_owned();
    let (cmd, first) = if ps {
        (
            system32(r"WindowsPowerShell\v1.0\powershell.exe"),
            vec!["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"],
        )
    } else {
        (shell.to_string(), vec![])
    };
    let args = [&first[..], &[file.as_str()], args].concat();
    let mut x = x.clone();
    if ps {
        // its tar unzips; the one Git or MSYS puts on a PATH does not, and Deno's installer asks for "tar"
        x.first.insert(0, system32("").into());
    }
    let done = sh(&cmd, &args, &home(), log, what, &x).await;
    _ = remove(&at);
    done.map(drop)
}

/// aio's own installer, as its README runs it: installs deno (checksummed) and am.
async fn aio_installer(log: &Log) -> Res {
    let (file, shell) = if HOST == "windows" { ("install.ps1", "powershell") } else { ("install.sh", "/bin/sh") };
    let url = format!("https://raw.githubusercontent.com/riagentic/aio/main/{file}");
    script(&url, shell, &[], log, "aio installer", &Extra::default()).await
}

// ── Rust ─────────────────────────────────────────────────────────────────────

/// The launcher's own ax: the person's, if any, is never replaced.
fn ax_dir() -> PathBuf {
    tools_dir().join("ax")
}

/// The environment Rust builds run in. Windows: a Rust of the launcher's own (gnu host, portable
/// gcc: no admin, no Visual Studio). Elsewhere the usual ~/.cargo, rustup's cargo before a
/// distro's: apps pin their toolchain.
fn rust() -> Extra {
    if HOST != "windows" {
        return Extra { first: vec![cargo_bin()], vars: vec![] };
    }
    let dir = tools_dir().join("rust");
    let var = |k: &str, sub: &str| (k.to_string(), dir.join(sub).to_string_lossy().into_owned());
    Extra {
        first: vec![dir.join("cargo").join("bin"), tools_dir().join("w64devkit").join("bin")],
        vars: vec![var("CARGO_HOME", "cargo"), var("RUSTUP_HOME", "rustup")],
    }
}

async fn compiler() -> bool {
    match HOST {
        "darwin" => apple_tools().await,
        "windows" => which("gcc", &rust().first).is_some(),
        _ => which("cc", &[]).is_some(),
    }
}

fn rustup() -> bool {
    ["rustup", "cargo"].iter().all(|c| which(c, &rust().first).is_some())
}

async fn install_rust(say: Say<'_>, log: &Log) -> Res {
    if !compiler().await {
        match HOST {
            "windows" => {
                say("Downloading a C compiler…");
                let at = tools_dir().join("w64devkit.7z.exe");
                write(&at, download_checked(W64DEVKIT.0, W64DEVKIT.1).await?)?;
                let to = format!("-o{}", tools_dir().display());
                let done =
                    sh(&at.to_string_lossy(), &["-y", &to], &home(), log, "unpacking w64devkit", &Extra::default())
                        .await;
                _ = remove(&at);
                done?;
                // Rust links -lgcc_eh; this static gcc has it inside libgcc, so an empty archive satisfies it
                write(&tools_dir().join("w64devkit").join("lib").join("libgcc_eh.a"), "!<arch>\n")?;
            }
            "darwin" => {
                say("Installing a C compiler: finish Apple's installer window…");
                apple_git().await?;
            }
            _ => {
                say("Installing a C compiler: enter your password…");
                linux_packages(log, &RUST_PACKAGES, "a C compiler").await?;
            }
        }
    }
    if rustup() {
        return Ok(());
    }
    say("Installing Rust…");
    let mut x = rust();
    x.vars.push(("RUSTUP_INIT_SKIP_PATH_CHECK".into(), "yes".into()));
    let args = ["-y", "--profile", "minimal"];
    if HOST != "windows" {
        return script("https://sh.rustup.rs", "/bin/sh", &args, log, "Rust installer", &x).await;
    }
    let url = "https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-gnu/rustup-init.exe";
    let sum = String::from_utf8(download(&format!("{url}.sha256")).await?).unwrap_or_default();
    let at = tools_dir().join("rustup-init.exe");
    write(&at, download_checked(url, sum.split_whitespace().next().unwrap_or("")).await?)?;
    let args = [&args[..], &["--no-modify-path", "--default-host", "x86_64-pc-windows-gnu"]].concat();
    let done = sh(&at.to_string_lossy(), &args, &home(), log, "Rust installer", &x).await;
    _ = remove(&at);
    done.map(drop)
}

/// The folder of an ax at least as new as `want`: the launcher's own, else the person's.
async fn ax_for(want: Option<[u64; 3]>) -> Option<PathBuf> {
    let own = ax_dir().join("bin").join(format!("ax{EXE}"));
    for at in [Some(own).filter(|p| p.is_file()), which("ax", &rust().first)].into_iter().flatten() {
        let out = run(&at.to_string_lossy(), &["--version"], &home(), &rust(), None).await;
        if let Some(v) = out.ok().and_then(|r| version_in(&r.all))
            && want.is_none_or(|w| v >= w)
        {
            return at.parent().map(Path::to_path_buf);
        }
    }
    None
}

/// An ax that builds the app in `work`; the newest release is built once when there is none.
async fn install_ax(work: &Path, say: Say<'_>, log: &Log) -> Res<PathBuf> {
    let want = version_in(&super::repo::pin_of(work));
    if let Some(dir) = ax_for(want).await {
        return Ok(dir);
    }
    say("Building aio-rs's tool (minutes, once)…");
    let root = ax_dir().to_string_lossy().into_owned();
    let first = ["install", "--locked", "--force", "--root", &root, "aio-rs-cli"];
    let released = sh("cargo", &first, &home(), log, "building ax", &rust()).await;
    if let Some(dir) = ax_for(want).await {
        return Ok(dir);
    }
    // an app may pin a tag that is not on crates.io
    let Some([a, b, c]) = want else { return Err(released.err().unwrap_or("ax did not install".into())) };
    let tag = format!("v{a}.{b}.{c}");
    let git = [
        "install",
        "--locked",
        "--force",
        "--root",
        &root,
        "--git",
        "https://github.com/riagentic/aio-rs",
        "--tag",
        &tag,
        "aio-rs-cli",
    ];
    sh("cargo", &git, &home(), log, "building ax", &rust()).await?;
    ax_for(want).await.ok_or_else(|| format!("no ax for aio-rs {tag}"))
}

/// What the build of `d` needs, installed when missing: the environment to build in.
pub async fn for_build(root: &Path, d: &AppDef, say: Say<'_>, log: &Log) -> Res<Extra> {
    let work = work_of(root, d);
    let rs = is_rs(&work);
    if !rs && !d.needs.iter().any(|n| n == "rust") {
        return Ok(Extra::default());
    }
    tokio::fs::create_dir_all(tools_dir()).await.map_err(|e| e.to_string())?;
    install_rust(say, log).await?;
    let mut x = rust();
    if rs && !super::repo::is_terminal(&work) {
        x.first.insert(0, install_ax(&work, say, log).await?);
    }
    Ok(x)
}

// ── programs apps call ───────────────────────────────────────────────────────

fn put_bin(name: &str, b: Vec<u8>) -> Res {
    let at = tools_dir().join("bin").join(format!("{name}{EXE}"));
    let part = at.with_extension("part");
    write(&part, b)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&part, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    }
    std::fs::rename(&part, &at).map_err(|e| format!("{}: {e}", at.display()))
}

async fn install(need: &str, say: Say<'_>, log: &Log) -> Res {
    match need {
        "rust" => install_rust(say, log).await,
        "yt-dlp" => {
            let file = ytdlp_file(HOST, ARCH).ok_or_else(|| format!("no yt-dlp download for {HOST} {ARCH}"))?;
            say("Downloading yt-dlp…");
            let sums = String::from_utf8(download(&format!("{YTDLP}SHA2-256SUMS")).await?).unwrap_or_default();
            let sum = sum_of(&sums, file).ok_or("yt-dlp's release lists no checksum: not installed")?;
            put_bin("yt-dlp", download_checked(&format!("{YTDLP}{file}"), sum).await?)
        }
        "ffmpeg" => {
            let [at, a, b] = ffmpeg_files(HOST, ARCH).ok_or_else(|| format!("no ffmpeg download for {HOST} {ARCH}"))?;
            say("Downloading ffmpeg…");
            put_bin("ffmpeg", download_checked(&format!("{FFMPEG}ffmpeg-{at}"), a).await?)?;
            put_bin("ffprobe", download_checked(&format!("{FFMPEG}ffprobe-{at}"), b).await?)
        }
        "mtr" => {
            say("Installing mtr: enter your password…");
            linux_packages(log, &MTR_PACKAGES, "mtr").await
        }
        "claude" => {
            say("Installing Claude Code…");
            script("https://claude.ai/install.sh", "bash", &[], log, "Claude Code's installer", &Extra::default()).await
        }
        "uv" => {
            say("Installing uv…");
            script("https://astral.sh/uv/install.sh", "/bin/sh", &[], log, "uv's installer", &Extra::default()).await
        }
        n => Err(format!("unknown need {n}")),
    }
}

/// The app's needs this machine misses; `ready`: a ready-made build, which needs no compiler.
pub async fn lacking(d: &AppDef, ready: bool) -> Vec<String> {
    let mut gone = vec![];
    for n in needs_on(&d.needs, HOST).into_iter().filter(|n| !ready || n != "rust") {
        let have = match n.as_str() {
            "rust" => compiler().await && rustup(),
            n => programs(n).iter().any(|g| g.iter().all(|p| which(p, &[]).is_some())),
        };
        if !have {
            gone.push(n);
        }
    }
    gone
}

/// Install every missing need; each is tried, the failures come together.
pub async fn provide(d: &AppDef, ready: bool, say: Say<'_>, log: &Log) -> Res {
    tokio::fs::create_dir_all(tools_dir()).await.map_err(|e| e.to_string())?;
    let mut failed = vec![];
    for n in lacking(d, ready).await {
        if let Err(e) = install(&n, say, log).await {
            failed.push(e);
        }
    }
    if failed.is_empty() { Ok(()) } else { Err(failed.join("\n")) }
}
