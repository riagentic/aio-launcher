//! What apps need beside git, deno and am, and what the first run installs.
//! Pure: names, pinned downloads, version rules.

/// rust: rustup + a C compiler (+ ax for an aio-rs app). The rest: programs an app calls.
pub const NEEDS: [&str; 6] = ["rust", "yt-dlp", "ffmpeg", "mtr", "claude", "uv"];

/// The programs that satisfy a need: any one group, whole. Empty for `rust`.
pub fn programs(need: &str) -> &'static [&'static [&'static str]] {
    match need {
        "yt-dlp" => &[&["yt-dlp"]],
        "ffmpeg" => &[&["ffmpeg", "ffprobe"]],
        "mtr" => &[&["mtr"], &["traceroute"]],
        "claude" => &[&["claude"]],
        "uv" => &[&["uv"]],
        _ => &[],
    }
}

/// What `needs` means on `os`: macOS and Windows ship a traceroute of their own.
pub fn needs_on(needs: &[String], os: &str) -> Vec<String> {
    needs.iter().filter(|n| *n != "mtr" || os == "linux").cloned().collect()
}

pub const YTDLP: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/";

/// yt-dlp's self-contained build (no Python needed).
pub fn ytdlp_file(os: &str, arch: &str) -> Option<&'static str> {
    Some(match (os, arch) {
        ("linux", "x86_64") => "yt-dlp_linux",
        ("linux", "aarch64") => "yt-dlp_linux_aarch64",
        ("darwin", _) => "yt-dlp_macos",
        ("windows", "aarch64") => "yt-dlp_arm64.exe",
        ("windows", _) => "yt-dlp.exe",
        _ => return None,
    })
}

/// The SHA-256 a `SHA2-256SUMS` file lists for `file`.
pub fn sum_of<'a>(sums: &'a str, file: &str) -> Option<&'a str> {
    sums.lines().find_map(|l| {
        let (sum, name) = l.trim().split_once(char::is_whitespace)?;
        (name.trim_start().trim_start_matches('*') == file).then_some(sum)
    })
}

pub const FFMPEG: &str = "https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1/";

/// Static ffmpeg and ffprobe, pinned: (asset suffix, ffmpeg's SHA-256, ffprobe's), as GitHub lists them.
pub fn ffmpeg_files(os: &str, arch: &str) -> Option<[&'static str; 3]> {
    Some(match (os, arch) {
        ("linux", "x86_64") => [
            "linux-x64",
            "e7e7fb30477f717e6f55f9180a70386c62677ef8a4d4d1a5d948f4098aa3eb99",
            "4f231a1960d83e403d08f7971e271707bec278a9ae18e21b8b5b03186668450d",
        ],
        ("linux", "aarch64") => [
            "linux-arm64",
            "6bb182d0d75d23028db82e9e4f723ca69b853d055698486e6984ddb2c06fb8ce",
            "d17ae9b4c297d48e2521ba14e417bb0537c6ff77c584cdbcd6bb0d8d0307a2e8",
        ],
        ("darwin", "x86_64") => [
            "darwin-x64",
            "ebdddc936f61e14049a2d4b549a412b8a40deeff6540e58a9f2a2da9e6b18894",
            "fa3add0ce901f7241abe0dfc0155d958fc834aca3f8ce61f87cc712ae669c1e0",
        ],
        ("darwin", "aarch64") => [
            "darwin-arm64",
            "a90e3db6a3fd35f6074b013f948b1aa45b31c6375489d39e572bea3f18336584",
            "bb2db6f5d8cef919da12fbf592119a987202a8c060a886f3cab091f9cab90b64",
        ],
        ("windows", _) => [
            "win32-x64",
            "04e1307997530f9cf2fe35cba2ca7e8875ca91da02f89d6c7243df819c94ad00",
            "3a7e2dc003dc2cd1472827e4c7c4f056ae1ae0ae7c5bbc580c99b49827351ba4",
        ],
        _ => return None,
    })
}

/// Windows' C compiler for Rust's gnu toolchain: portable, no admin.
pub const W64DEVKIT: (&str, &str) = (
    "https://github.com/skeeto/w64devkit/releases/download/v2.11.0/w64devkit-x64-2.11.0.7z.exe",
    "54c2bb9962e8a30c8270e34c5efc3d5fee579f53087fa7d435b95fbba2af7b2b",
);

/// Git for Windows' portable build: (URL, SHA-256).
pub fn mingit(arch: &str) -> Option<(&'static str, &'static str)> {
    Some(match arch {
        "x86_64" => (
            "https://github.com/git-for-windows/git/releases/download/v2.56.0.windows.4/MinGit-2.56.0.4-64-bit.zip",
            "e3bf78351fe777fba47ddee5950082f8a98bb0f02604fdc7ba3ee2cb68ffa877",
        ),
        "aarch64" => (
            "https://github.com/git-for-windows/git/releases/download/v2.56.0.windows.4/MinGit-2.56.0.4-arm64.zip",
            "70f7649f78088c1db1d2f3571ca46a04d5bef06e4e9d56d8ed7f9829e8c6c4db",
        ),
        _ => return None,
    })
}

/// major.minor.patch of the first version in `text` ("ax 0.8.4", "v0.8.4").
pub fn version_in(text: &str) -> Option<[u64; 3]> {
    text.split(|c: char| !c.is_ascii_digit() && c != '.').find_map(|w| {
        let mut n = w.split('.').map(str::parse);
        let v = [n.next()?.ok()?, n.next()?.ok()?, n.next()?.ok()?];
        n.next().is_none().then_some(v)
    })
}

/// The tools an install needs on `os`: aio's installer itself needs git (and curl, unzip on Linux).
pub fn tools_for(os: &str) -> &'static [&'static str] {
    if os == "linux" { &["git", "curl", "deno", "am"] } else { &["git", "deno", "am"] }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// git and curl from the Linux package manager.
    Packages,
    /// MinGit (Windows) or Apple's Command Line Tools.
    Git,
    /// aio's installer: deno and am.
    Aio,
}

/// The steps, in order, that install what `gone` names.
pub fn plan_setup(os: &str, gone: &[String]) -> Vec<Step> {
    let any = |names: &[&str]| gone.iter().any(|g| names.contains(&g.as_str()));
    let base = any(&["git", "curl"]).then_some(if os == "linux" { Step::Packages } else { Step::Git });
    base.into_iter().chain(any(&["deno", "am"]).then_some(Step::Aio)).collect()
}

pub fn step_label(os: &str, step: Step) -> &'static str {
    match step {
        Step::Packages => "Installing git and curl: enter your password…",
        Step::Aio => "Installing aio, deno and am…",
        Step::Git if os == "darwin" => "Installing git: finish Apple's installer window…",
        Step::Git => "Downloading git…",
    }
}

/// Package names per Linux package manager.
pub type Packages = [(&'static str, &'static str); 4];
/// unzip: deno ships as a .zip.
pub const BASE_PACKAGES: Packages = [
    ("apt-get", "git curl unzip"),
    ("dnf", "git curl unzip"),
    ("pacman", "git curl unzip"),
    ("zypper", "git curl unzip"),
];
pub const RUST_PACKAGES: Packages =
    [("apt-get", "build-essential"), ("dnf", "gcc gcc-c++"), ("pacman", "base-devel"), ("zypper", "gcc gcc-c++")];
pub const MTR_PACKAGES: Packages = [("apt-get", "mtr-tiny"), ("dnf", "mtr"), ("pacman", "mtr"), ("zypper", "mtr")];

/// The root commands that install `packages` with manager `pm`.
pub fn install_cmds(pm: &str, packages: &Packages) -> Vec<String> {
    let Some((_, names)) = packages.iter().find(|(m, _)| *m == pm) else { return vec![] };
    match pm {
        "apt-get" => vec!["apt-get update".into(), format!("apt-get install -y {names}")],
        "dnf" => vec![format!("dnf install -y {names}")],
        // The list is fetched only when there is none: `-Sy` on a used system risks a partial upgrade.
        "pacman" => vec![
            "sh -c 'ls /var/lib/pacman/sync/*.db >/dev/null 2>&1 || pacman -Sy'".into(),
            format!("pacman -S --needed --noconfirm {names}"),
        ],
        _ => vec![format!("zypper --non-interactive install {names}")],
    }
}

/// The same commands for a person to paste into a terminal.
pub fn sudo_line(cmds: &[String]) -> String {
    cmds.iter().map(|c| format!("sudo {c}")).collect::<Vec<_>>().join(" && ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(xs: &[&str]) -> Vec<String> {
        xs.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn needs_follow_the_system() {
        assert_eq!(needs_on(&s(&["mtr", "rust"]), "linux"), ["mtr", "rust"]);
        assert_eq!(needs_on(&s(&["mtr", "rust"]), "darwin"), ["rust"]);
        assert!(NEEDS.iter().all(|n| *n == "rust" || !programs(n).is_empty()));
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert_eq!(version_in("aio-rs 0.8.4"), Some([0, 8, 4]));
        assert_eq!(version_in("v0.10.0\n"), Some([0, 10, 0]));
        assert!(version_in("0.10.0") > version_in("0.9.9"));
        assert_eq!(version_in("main"), None);
    }

    #[test]
    fn a_checksum_is_found_by_its_exact_name() {
        let sums = "aa  yt-dlp\nbb *yt-dlp_linux\n";
        assert_eq!(sum_of(sums, "yt-dlp_linux"), Some("bb"));
        assert_eq!(sum_of(sums, "yt-dlp_mac"), None);
    }

    #[test]
    fn every_pinned_download_has_a_whole_sha256() {
        let ok = |h: &str| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit());
        for (os, arch) in [
            ("linux", "x86_64"),
            ("linux", "aarch64"),
            ("darwin", "x86_64"),
            ("darwin", "aarch64"),
            ("windows", "x86_64"),
        ] {
            let [_, a, b] = ffmpeg_files(os, arch).unwrap();
            assert!(ok(a) && ok(b) && ytdlp_file(os, arch).is_some(), "{os} {arch}");
        }
        assert!(ok(W64DEVKIT.1) && ok(mingit("x86_64").unwrap().1) && ok(mingit("aarch64").unwrap().1));
    }

    #[test]
    fn setup_installs_git_before_aio() {
        assert_eq!(plan_setup("linux", &s(&["curl", "am"])), [Step::Packages, Step::Aio]);
        assert_eq!(plan_setup("windows", &s(&["git"])), [Step::Git]);
        assert!(plan_setup("linux", &[]).is_empty());
        assert_eq!(
            sudo_line(&install_cmds("apt-get", &MTR_PACKAGES)),
            "sudo apt-get update && sudo apt-get install -y mtr-tiny"
        );
        assert_eq!(
            sudo_line(&install_cmds("pacman", &MTR_PACKAGES)),
            "sudo sh -c 'ls /var/lib/pacman/sync/*.db >/dev/null 2>&1 || pacman -Sy' && sudo pacman -S --needed --noconfirm mtr"
        );
    }
}
