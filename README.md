# AIO Launcher

Install, update and open every [aio](https://github.com/riagentic/aio) and [aio-rs](https://github.com/riagentic/aio-rs) app from one window. 28 apps out of the box, or add any git repo. An app with a ready-made build installs in seconds; any other is built from its source on your computer, tools included.

![AIO Launcher: app cards with icons, screenshots and versions](docs/screenshot.png)

## Install

Download it from the [latest release](https://github.com/riagentic/aio-launcher/releases/latest):

- **Linux**: the AppImage runs as it is; or unpack the `.tar.gz` and run its `install.sh`.
- **Windows**, **macOS**: unpack the `.zip`.

The download is a few MB. Its first start fetches the window engine (Electron, about 120 MB), which aio-rs apps share.

**You have version 0.3 or older?** Press its “Update launcher” button: it becomes this one, and your list, settings and installed apps come along. (On some Linux desktops it closes and does not come back by itself: open it again.) Run from source (`deno task`)? Close it and install this one once: it is made with aio-rs now, not aio. The old code stays at the tag [`v0.3.12`](https://github.com/riagentic/aio-launcher/tree/v0.3.12).

## What it does

- **One button per app**: Install, then Open, or Update when there is something newer. It looks every hour.
- **Ready-made or from source**: an app whose newest GitHub release has a build for your system is downloaded, checked by SHA-256 and opened as it is: no Deno, no Rust. Its … menu builds it from source instead, and back; Settings has the switch for all.
- **Nothing to prepare**: the tools builds need (git, Deno, aio, Rust, `ax`) install with one click, and so does what an app calls (yt-dlp, ffmpeg, mtr, Claude Code, uv). Downloads the launcher pins are checked by SHA-256.
- **Updates are safe**: one that does not download or build, or that you cancel, keeps the version you had; so does a power cut.
- **You see what happens**: each build shows its step, its time and its newest line of output, and can be cancelled.
- **Terminal apps too**: they open in your terminal.
- **Find apps**: search (`/`), filters (installed, updates), sorting, three layouts.
- **Your own apps**: Settings adds any git repo: a subfolder, extra repos, a build step, the systems it runs on.
- **Updates itself**: a release installs signed updates; a run from source takes new commits (fast-forward only, never over your edits).
- Tray icon: closing the window keeps it running.

Keys: `/` or Ctrl+F search, Ctrl+R check for updates, Ctrl+, settings, Esc clears the search.

## Apps

| App | What it is | Made with |
| --- | --- | --- |
| [amui](https://github.com/riagentic/aio) | aio app manager | aio |
| [aipro](https://github.com/riagentic/aipro) | Local AI models for your apps, shared on your GPUs | aio-rs |
| [ayd](https://github.com/riagentic/ayd) | YouTube video downloader (yt-dlp) | aio |
| [bsv](https://github.com/riagentic/bsv) | Bible Source Version reader | aio |
| [calcaio](https://github.com/riagentic/calcaio) | Scientific calculator | aio |
| [Capture](https://github.com/riagentic/capture) | Screen recorder and screenshots | aio |
| [cc](https://github.com/riagentic/cc) | Claude Control: Claude Code across projects | aio |
| [fixable](https://github.com/riagentic/fixable) | Linux desktop health checks | aio |
| [fjssm](https://github.com/riagentic/fjssm) | Fuzzy job shop scheduling (FJSS Maker) | aio |
| [Globe Today](https://github.com/riagentic/gt) | World news on a 3D globe | aio |
| [guard](https://github.com/riagentic/guard) | Safety box for AI agents: files, secrets, network, undo | aio-rs, terminal |
| [javis](https://github.com/riagentic/javis) | Visual map of Java and Spring projects | aio-rs |
| [llama.master](https://github.com/riagentic/llama-master) | Get, fit, run and chat with llama.cpp models | aio |
| [machine](https://github.com/riagentic/machine) | Live hardware monitor for your PC | aio |
| [mcx](https://github.com/riagentic/mcx) | Two-panel file manager | aio |
| [mdview](https://github.com/riagentic/mdview) | Markdown viewer | aio |
| [mushradar](https://github.com/riagentic/mushradar) | Mushroom forecast map of Czechia | aio |
| [netmap](https://github.com/riagentic/netmap) | Local network and internet path map | aio |
| [nvpulse](https://github.com/riagentic/nvpulse) | NVIDIA GPU monitor and tuner | aio-rs |
| [protector](https://github.com/riagentic/protector) | Keeps your workstation from freezing | aio |
| [Qwen FITQ](https://github.com/riagentic/qwen-fitq) | Local Qwen chat on an NVIDIA card | aio-rs |
| [ricon](https://github.com/riagentic/ricon) | Terminal with vertical tabs for AI agent sessions | aio-rs, terminal |
| [rtide](https://github.com/riagentic/rtide) | IDE for the Rattle language | aio-rs |
| [Skyhawk](https://github.com/riagentic/skyhawk) | Small web browser other apps can drive | aio-rs |
| [Space Invaders](https://github.com/riagentic/space-invaders) | Neon arcade game | aio |
| [spacy](https://github.com/riagentic/spacy) | Where your disk space went | aio |
| [vju](https://github.com/riagentic/vju) | Opens any file | aio-rs |
| [writy](https://github.com/riagentic/writy) | Documents, sheets and slides in one .html file | aio |

An app that does not run on your system keeps its card, its button is off.

## Where things are

| What | Where |
| --- | --- |
| Apps: code, builds, logs | `~/.aio-launcher/apps` (Settings changes it) |
| Rust build cache | `.target` in that folder (Settings shows its size and cleans it) |
| Tools the launcher installed | `~/.aio-launcher/tools` |

Uninstalling an app keeps your data in it. Apps run and build with your rights: add only repos you trust.

## Develop

```sh
cargo install aio-rs-cli   # ax, the aio-rs command
ax dev aio-launcher        # run it; edits show at once
cargo test                 # tests/real.rs: real apps, by hand
ax build aio-launcher      # what people install
```

MIT
