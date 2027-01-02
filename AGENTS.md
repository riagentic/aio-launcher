# AIO Launcher

An aio-rs app. Before editing, run `ax agent`: how aio-rs works, the verbs, and the rules that protect the person.

- `src/apps.rs`, `src/needs.rs`: pure rules (catalog, what a card says, which tools). Tests beside them.
- `src/launcher.rs`: the one cell: saved list, what is known of each app, the jobs.
- `src/io/`: everything outside: git, builds, downloads, opening. Only the cell's effects call it.
- `src/ui/`: the window.
- `tests/flows.rs`: whole jobs on real git repos with stand-in build tools. `tests/real.rs`: real apps, off by default.
- `scripts/from-aio`: the last aio launcher updates itself into this one, on any system.

Rules:

- One build at a time (`TURN`): parallel `am fix` runs race on aio's shared install.
- A clone is reset and deleted only inside a folder the launcher owns (`repo::own`).
- A working build is set aside (`.prev/<id>`) before an update and comes back on failure, cancel or crash.
- New app: one line in `apps::catalog` and one in the README's table. Never public: an app whose repo is private.
- New host to download from: `[capabilities] network` in `aio.toml`; pin a SHA-256 where the publisher gives a fixed file.
- A ready-made build (`io/release.rs`) is whole and checked in `.new/<id>` before it takes the app's folder; no checksum, no install.
- Releases: a `v0.4.N` tag, N = `git rev-list --count HEAD` (ax numbers builds so), and its CHANGELOG section. Try it first, unpublished: `gh workflow run release.yml --ref <branch>`.
- The GitHub release's `<os>-<arch>.json` are for the aio launcher (0.3 and older); this one reads Pages. Both on channel `prod`: keep both, or old launchers stop updating.
- Only one build per system may make the aio `<os>-<arch>.json` (`aio: true` in the workflow): on Linux the AppImage, which is what old launchers are. Another one of that name and they refuse the update, silently.
