//! Starting built apps and opening an app's places.
use super::repo::{app_key, is_rs, is_terminal, log_of, read, read_json, work_of};
use super::{Extra, Res, home, names, off, path_env, run, tail, which, write};
use crate::apps::{AppDef, HOST, profile_id, readme_of, web_of};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

/// The launcher's own settings must not reach the apps it starts.
fn ours(key: &str) -> bool {
    ["AIO_", "AIORT_", "ELECTRON_"].iter().any(|p| key.starts_with(p))
        || ["APPIMAGE", "APPDIR", "ARGV0", "OWD"].contains(&key)
}

fn command(exe: &Path) -> Command {
    let mut c = Command::new(exe);
    aio::lifecycle::scrub(&mut c, false);
    for (k, _) in std::env::vars_os().filter(|(k, _)| k.to_str().is_some_and(ours)) {
        c.env_remove(k);
    }
    c.env("PATH", path_env(&[]));
    c
}

/// An AppImage mounts itself with FUSE; where FUSE is missing it can unpack and run instead.
fn no_fuse() -> bool {
    HOST == "linux"
        && !(Path::new("/dev/fuse").exists() && ["fusermount3", "fusermount"].iter().any(|f| which(f, &[]).is_some()))
}

/// Unpack `archive` into `dir` (again when it changed). Never into dist/: the next build empties it.
async fn unpack(dir: &Path, archive: &Path) -> Res {
    let made = tokio::fs::metadata(archive).await.and_then(|m| m.modified()).map_err(|e| e.to_string())?;
    let want = format!("{} {made:?}", archive.display());
    let stamp = dir.join(".from");
    if read(&stamp).as_deref() == Some(&want) {
        return Ok(());
    }
    super::clear(dir).await?;
    tokio::fs::create_dir_all(dir).await.map_err(|e| e.to_string())?;
    let (from, to) = (archive.to_string_lossy().into_owned(), dir.to_string_lossy().into_owned());
    let x = async |cmd: &str, args: &[&str]| {
        let r = run(cmd, args, dir, &Extra::default(), None).await?;
        if r.ok { Ok(()) } else { Err(format!("{cmd} failed:\n{}", tail(&r.all, 4))) }
    };
    if from.ends_with(".dmg") {
        let mnt = format!("{to}.mnt");
        x("hdiutil", &["attach", "-nobrowse", "-readonly", "-mountpoint", &mnt, &from]).await?;
        let done = x("sh", &["-c", "cp -R \"$1\"/*.app \"$2\"/", "sh", &mnt, &to]).await;
        _ = x("hdiutil", &["detach", &mnt]).await;
        done?;
    } else if from.ends_with(".zip") && HOST == "windows" {
        x(&super::tools::system32("tar.exe"), &["-xf", &from, "-C", &to]).await?;
    } else if from.ends_with(".zip") {
        x("ditto", &["-x", "-k", &from, &to]).await?;
    } else {
        x("tar", &["-xzf", &from, "-C", &to]).await?;
    }
    write(&stamp, want)
}

/// The program inside an unpacked bundle: a .app's (run directly: `open` would drop our
/// environment), or `<id>` at the top or in a folder; on Windows its only .exe otherwise.
fn program_in(dir: &Path, id: &str) -> Option<PathBuf> {
    let all = names(dir);
    if let Some(app) = all.iter().find(|n| n.ends_with(".app")) {
        let bin = dir.join(app).join("Contents/MacOS");
        return names(&bin).iter().map(|n| bin.join(n)).find(|p| p.is_file());
    }
    let exe = format!("{id}{}", std::env::consts::EXE_SUFFIX);
    let named = std::iter::once(dir.join(&exe)).chain(all.iter().map(|n| dir.join(n).join(&exe))).find(|p| p.is_file());
    let exes: Vec<&String> = all.iter().filter(|n| n.ends_with(".exe")).collect();
    named.or_else(|| if let [one] = exes[..] { Some(dir.join(one)) } else { None })
}

fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

/// The script a terminal runs: the program, and a shell with it on the PATH when it ended at
/// once (a command-line tool that printed its help), so what it said stays readable.
pub fn terminal_script(exe: &Path) -> String {
    let (dir, exe) = (exe.parent().unwrap_or(exe).to_string_lossy(), exe.to_string_lossy());
    format!(
        "#!/bin/sh\nPATH={}:\"$PATH\"; export PATH\ncd || exit\nt=$(date +%s)\n{} \"$@\"\n\
         [ $(($(date +%s) - t)) -gt 2 ] || exec \"${{SHELL:-/bin/sh}}\"\n",
        quote(&dir),
        quote(&exe)
    )
}

/// The person's terminal and how it is told what to run.
fn terminal() -> Option<(PathBuf, &'static [&'static str])> {
    const ALL: [(&str, &[&str]); 11] = [
        ("x-terminal-emulator", &["-e"]),
        ("gnome-terminal", &["--"]),
        ("ptyxis", &["--"]),
        ("konsole", &["-e"]),
        ("xfce4-terminal", &["-x"]),
        ("mate-terminal", &["-x"]),
        ("kitty", &[]),
        ("alacritty", &["-e"]),
        ("foot", &[]),
        ("wezterm", &["start", "--"]),
        ("xterm", &["-e"]),
    ];
    ALL.iter().find_map(|(cmd, args)| Some((which(cmd, &[])?, *args)))
}

/// Start a built app so it outlives the launcher. Err when it quits failing right away.
pub async fn open(root: &Path, d: &AppDef, artifact: &Path) -> Res {
    let (work, dir) = (work_of(root, d), root.join(".open").join(&d.id));
    if !artifact.is_file() {
        return Err("its build is missing: reinstall it from the … menu".into());
    }
    let file = artifact.to_string_lossy();
    let exe = if [".tar.gz", ".zip", ".dmg"].iter().any(|e| file.ends_with(e)) {
        unpack(&dir, artifact).await?;
        let id = app_key(&work, "id").unwrap_or_else(|| d.id.clone());
        program_in(&dir, &id).ok_or_else(|| format!("no program inside {file}"))?
    } else {
        artifact.into()
    };
    let mut c = if is_terminal(&work) {
        let script = dir.join(format!("{}.command", d.id));
        write(&script, terminal_script(&exe))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            _ = tokio::fs::set_permissions(&script, PermissionsExt::from_mode(0o755)).await;
        }
        if HOST == "darwin" {
            let mut c = command(Path::new("open"));
            c.args(["-a", "Terminal"]).arg(script);
            c
        } else {
            let (term, args) = terminal().ok_or("no terminal found: install one (gnome-terminal, konsole, xterm…)")?;
            let mut c = command(&term);
            c.args(args).arg(script);
            c
        }
    } else {
        command(&exe)
    };
    // its own folder: aio looks for <cwd>/dist/app.js before the app's own copy
    c.current_dir(&work);
    c.env("AIO_MOVE_TO_APPLICATIONS", "never").env("AIORT_MOVE_TO_APPLICATIONS", "never");
    if HOST == "linux" && file.ends_with(".AppImage") {
        // an AppImage unpacks into TMPDIR before the app starts, and /tmp is everyone's
        c.env("TMPDIR", private_tmp(root, &d.id)?);
        if no_fuse() {
            c.env("APPIMAGE_EXTRACT_AND_RUN", "1");
        }
    }
    let log = log_of(root, d).file.with_extension("run.log");
    let (name, ready) = (d.name.clone(), super::release::installed(&work).is_some());
    off(move || {
        let out = std::fs::File::create(&log).ok();
        let mut child = aio::process::spawn_detached(&mut c, out.as_ref(), out.as_ref())
            .map_err(|e| format!("{name} did not start: {e}"))?;
        let end = Instant::now() + Duration::from_secs(4);
        while Instant::now() < end {
            match child.try_wait() {
                Ok(Some(s)) if !s.success() => {
                    let said = tail(&super::plain(&read(&log).unwrap_or_default()), 6);
                    let hint = if ready && said.contains("GLIBC") {
                        "\nIts ready-made build needs a newer system: choose “Build from source” in its … menu."
                    } else {
                        ""
                    };
                    return Err(format!("{name} quit at start ({s})\n{said}{hint}"));
                }
                Ok(Some(_)) => return Ok(()), // handed over to the one already running
                _ => std::thread::sleep(Duration::from_millis(100)),
            }
        }
        // reaped when it ends: a zombie would stay for as long as the launcher runs
        std::thread::spawn(move || child.wait());
        Ok(())
    })
    .await?
}

fn private_tmp(root: &Path, id: &str) -> Res<PathBuf> {
    let dir = root.join(".tmp").join(id);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?;
    }
    Ok(dir)
}

/// Hand a URL, file or folder to the desktop.
pub fn launch(target: &str) -> Res {
    if std::env::var_os("AIORT_NO_OPEN").is_some_and(|v| !v.is_empty()) || aio::paths::in_sandbox() {
        return Err(format!("not opened (a contained run): {target}"));
    }
    let opener = match HOST {
        "darwin" => "open",
        "windows" => "explorer",
        _ => "xdg-open",
    };
    let exe = which(opener, &[]).ok_or_else(|| format!("{opener} is not installed"))?;
    let mut child = aio::process::spawn_detached(command(&exe).arg(target), None, None).map_err(|e| e.to_string())?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// The places the "…" menu opens.
pub fn reveal(root: &Path, d: &AppDef, artifact: &str, what: &str) -> Res {
    let work = work_of(root, d);
    let there = |p: PathBuf, why: String| if p.exists() { Ok(p.to_string_lossy().into_owned()) } else { Err(why) };
    let none = || format!("{} has no web page", d.repo);
    let target = match what {
        "readme" => readme_of(d).ok_or_else(none)?,
        "repo" => web_of(&d.repo).ok_or_else(none)?,
        "log" => there(log_of(root, d).file, format!("{} was never built here", d.name))?,
        "appDir" => {
            let built = Path::new(artifact).parent().filter(|p| !artifact.is_empty() && p.exists());
            there(built.map_or(work, Path::to_path_buf), format!("{} is not installed", d.name))?
        }
        "profileDir" => {
            let why = format!("{} has no profile yet: open it once", d.name);
            there(profile_of(&work).ok_or_else(|| why.clone())?, why)?
        }
        _ => return Err(format!("unknown place {what}")),
    };
    launch(&target)
}

/// Where the app keeps its data.
fn profile_of(work: &Path) -> Option<PathBuf> {
    if !is_rs(work) {
        let folder = work.file_name()?.to_string_lossy().into_owned();
        return Some(home().join(format!(".{}", profile_id(&read_json(&work.join("deno.json"))?, &folder))));
    }
    let plain =
        |id: &String| !id.starts_with('.') && id.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    if let Some(aio) = app_key(work, "port_of").filter(plain) {
        return Some(home().join(format!(".{aio}"))); // a port lives in its aio app's home
    }
    let data = match HOST {
        "windows" => std::env::var_os("LOCALAPPDATA").map_or_else(|| home().join("AppData/Local"), PathBuf::from),
        "darwin" => home().join("Library/Application Support"),
        _ => aio::paths::xdg_data_home(),
    };
    Some(data.join("aio-rt/apps").join(app_key(work, "id").filter(plain)?))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    /// A tool that ends at once leaves a shell that finds it; one that ran ends the terminal.
    #[test]
    fn a_terminal_tool_stays_readable() {
        let _world = aio::paths::sandbox();
        let dir = home().join("it's here");
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("tool");
        write(&exe, "#!/bin/sh\necho hello\n").unwrap();
        let sh = |c: &mut Command| assert!(c.status().unwrap().success());
        sh(Command::new("chmod").arg("+x").arg(&exe));
        write(&dir.join("run"), terminal_script(&exe)).unwrap();
        let fake = dir.join("shell");
        write(&fake, "#!/bin/sh\ncommand -v tool\n").unwrap();
        sh(Command::new("chmod").arg("+x").arg(&fake));
        let out = Command::new("sh").arg(dir.join("run")).env("SHELL", &fake).env("HOME", home()).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout), format!("hello\n{}\n", exe.display()));
    }
}
