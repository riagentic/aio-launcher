# AIO APPS LAUNCHER

Install, update and open [aio](https://github.com/riagentic/aio) and
[aio-rs](https://github.com/riagentic/aio-rs) desktop apps from one window. Each
app is cloned from git and built on your machine — 23 apps out of the box, or
add any git repo.

**Download:**
[latest release](https://github.com/riagentic/aio-launcher/releases/latest) —
Linux AppImage, Windows exe/zip, macOS dmg (arm64, x64).

![AIO APPS LAUNCHER: app cards with icons, screenshots and versions](docs/screenshot.png)

## Features

- 🧩 One card per app: icon, screenshot, version, aio / aio-rs version, last
  update
- 🖥️ OS tags: where each app runs; on any other system its card stays, its
  button disabled
- ▶️ One button: **Install** → **Update to vX** → **Open**
- ⋯ Menu: Readme · Open · App / Profile directory · Reinstall · Uninstall ·
  Repository
- 🔄 Hourly update check (`git ls-remote`), **Update all**
- 🔎 Search, sort, grid / compact / list views
- ⚙️ Settings: install folder, add / remove apps (any git repo, subfolder, extra
  repos, pre-build task)
- 🛎️ Tray icon — closing the window keeps it running
- 🔧 **Fix**: an app that misses a tool it calls (yt-dlp, ffmpeg, mtr, Claude
  Code) gets it with one click; a fresh install gets it by itself
- 🛟 An update that does not build keeps the version you had
- ⬆️ Updates and restarts itself: a release build shows **Update launcher to
  vX** when a newer GitHub release is out, a source checkout **Update launcher
  (n)** when its upstream has new commits (fast-forward only, never over your
  edits)

## Apps

| App                                                           | What it is                                     |
| ------------------------------------------------------------- | ---------------------------------------------- |
| [amui](https://github.com/riagentic/aio)                      | aio app manager                                |
| [ayd](https://github.com/riagentic/ayd)                       | YouTube video downloader (yt-dlp)              |
| [bsv](https://github.com/riagentic/bsv)                       | Bible Source Version reader                    |
| [calcaio](https://github.com/riagentic/calcaio)               | Scientific calculator                          |
| [cc](https://github.com/riagentic/cc)                         | Claude Control: Claude Code across projects    |
| [fixable](https://github.com/riagentic/fixable)               | Linux desktop health checks                    |
| [fjssm](https://github.com/riagentic/fjssm)                   | Fuzzy job shop scheduling (FJSS Maker)         |
| [Globe Today](https://github.com/riagentic/gt)                | World news on a 3D globe                       |
| [javis](https://github.com/riagentic/javis)                   | Visual map of Java and Spring projects         |
| [llama.master](https://github.com/riagentic/llama-master)     | Get, fit, run and chat with llama.cpp models   |
| [machine](https://github.com/riagentic/machine)               | Live hardware monitor for your PC              |
| [mcx](https://github.com/riagentic/mcx)                       | Two-panel file manager                         |
| [mdview](https://github.com/riagentic/mdview)                 | Markdown viewer                                |
| [mushradar](https://github.com/riagentic/mushradar)           | Mushroom forecast map of Czechia               |
| [netmap](https://github.com/riagentic/netmap)                 | Local network and internet path map            |
| [nvpulse](https://github.com/riagentic/nvpulse)               | NVIDIA GPU monitor and tuner                   |
| [protector](https://github.com/riagentic/protector)           | Keeps your workstation from freezing           |
| [Qwen FITQ](https://github.com/riagentic/qwen-fitq)           | Local Qwen chat on an NVIDIA card              |
| [rtide](https://github.com/riagentic/rtide)                   | IDE for the Rattle language                    |
| [Space Invaders](https://github.com/riagentic/space-invaders) | Neon arcade game                               |
| [spacy](https://github.com/riagentic/spacy)                   | Where your disk space went                     |
| [vju](https://github.com/riagentic/vju)                       | Opens any file                                 |
| [writy](https://github.com/riagentic/writy)                   | Documents, sheets and slides in one .html file |

Linux only: cc · fixable · nvpulse · protector · Qwen FITQ · rtide\
Linux and macOS only: mcx

## Requirements

Nothing to install by hand. Apps are built with `git`, `deno` and
[`am`](https://github.com/riagentic/aio); when one is missing, the launcher
shows **Install** and gets it:

- 🐧 Linux: git + curl from your package manager (your password, via the
  system's own prompt), then aio's installer (deno + am)
- 🍎 macOS: git from Apple's Command Line Tools (Apple's own window), then aio's
  installer
- 🪟 Windows: portable git (MinGit, checksum-pinned, no admin) into
  `~/.aio-launcher/tools`, then aio's installer

What one app needs on top comes with its install, when missing:

- 🦀 Rust (aio-rs apps, protector): a C compiler from your package manager
  (Linux, with `mksquashfs`; your password) or Apple's Command Line Tools,
  rustup, and for an aio-rs app `ax` from aio-rs's installer, at least the
  version the app pins. Windows: portable gcc (w64devkit, checksum-pinned) and a
  Rust of the launcher's own in `~/.aio-launcher/tools` — no admin, no Visual
  Studio
- 🎬 yt-dlp (its release's checksums) and ffmpeg (checksum-pinned) into
  `~/.aio-launcher/tools/bin`; yours, if on the PATH, wins
- 🧭 mtr from your package manager (Linux, netmap), Claude Code from its
  official installer (cc; signing in is yours)

Downloads come only from GitHub and the official installers; the log is
`~/.aio-launcher/tools/setup.log`. By hand instead:
`curl -fsSL https://raw.githubusercontent.com/riagentic/aio/main/install.sh | sh`
(Windows:
`irm https://raw.githubusercontent.com/riagentic/aio/main/install.ps1 | iex`).

Electron downloads once per machine (~100 MB, the launcher's first start); every
app shares it.

🍎 The macOS build is unsigned: right-click → **Open** the first time. Move it
to Applications: opened from Downloads, macOS runs a read-only copy that cannot
update itself.

> ⚠️ Installing an app runs its repo's own build code. Add only repos you trust.

## Run

```sh
am fix                             # link the framework, install Electron
am start --client=electron         # or: deno task dev
deno task compile                  # AppImage → dist/
```

Apps go to `~/.aio-launcher/apps` (change it in Settings).

## Release

Push a tag `v<major.minor.commit-count>`: `.github/workflows/release.yml` builds
Linux and Windows on Linux and both macOS architectures on a Mac (only a Mac can
make the `.app.tar.gz` a Mac updates from), then attaches the builds and their
`<os>-<arch>.json` manifests to the GitHub release — what a release build's
updater reads.

## How an app is installed

1. `git clone --depth=1` (plus any extra repos beside it)
2. `am fix` (`--no-download` for an online app: it starts from the shared
   Electron)
3. `deno task <pre-build>` if set
4. `deno task build --targets=electron` → the Electron artifact in `dist/`

An aio-rs app: `ax build` (Linux: `--appimage`) in the launcher's own build
folder, `<apps>/.target` (shared by its aio-rs apps; ax's per-machine one
refuses a second checkout of an app).

One install runs at a time; the others wait their turn.

Card info comes from the app's own files: `deno.json` (`version`, `aioVersion`)
or `aio.toml` (`[app] version`) + `Cargo.toml` (aio-rs's pin), its icon
(`src/icon.svg|png`, `assets/icon.*`), and the first image in its `README.md`
(or `docs/screenshot.png`). Apps not yet installed are read from GitHub.

## Develop

```sh
deno task check && deno task lint && deno task test
```

**Tests:** 43 (`deno task test`, needs `am` on `PATH`), run locally. The GitHub
workflow builds and publishes releases; it does not run the tests.

## License

[MIT](LICENSE)
