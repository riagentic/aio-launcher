// Launcher cell — the app list (settings, persisted) + per-app status (rebuilt from disk at boot).
import { aio, cell } from "aio";
import { updates } from "aio/updates";
import {
  actionOf,
  type AppDef,
  blankInfo,
  blankRun,
  checkDef,
  DEFAULT_APPS,
  type Place,
  PLACES,
  type Run,
  runsOn,
  withNewDefaults,
} from "./apps.ts";

export type State = {
  registry: AppDef[];
  offered: string[]; // default app ids already added once — a removed one is not re-added
  appsDir: string;
  runs: Record<string, Run>;
  checking: boolean;
  checkedAt: number; // last finished update check (ms, 0 = never)
  missing: { tool: string; how: string }[]; // not on PATH — installs cannot run
  setup: { step: string; error: string }; // first-run setup of the missing tools
  behind: number; // commits a source run can fast-forward to (a release build: `updates`)
  host: string; // the server's OS (Deno.build.os); "" until the first scan
};

/** v1 entries had no extras/prebuild, v4 ones no os: a known app takes the defaults' values. */
type V1 =
  & Omit<AppDef, "extras" | "prebuild" | "os" | "needs">
  & Partial<AppDef>;
const upgrade = (d: V1): AppDef => {
  const base: Pick<AppDef, "extras" | "prebuild" | "os" | "needs"> =
    DEFAULT_APPS.find((x) => x.id === d.id) ??
      { extras: [], prebuild: "", os: [], needs: [] };
  return { ...base, ...d };
};

const io = () => import("./launcher.server.ts");
const needs = () => import("./needs.server.ts");
const msg = (e: unknown) => (e instanceof Error ? e.message : String(e));

/** Fold what is on disk into the runs; an app mid-install keeps its own view. */
async function rescan(s: State): Promise<void> {
  Object.assign(s, withNewDefaults(s.registry, s.offered));
  const x = await io(), { lacking } = await needs();
  s.host = x.OS;
  const found = await x.scan(
    s.appsDir,
    s.registry.map((d) => ({ ...d })),
  );
  for (const [id, f] of Object.entries(found)) {
    const r = (s.runs[id] ??= blankRun());
    if (!r.busy) Object.assign(r, f);
    const d = f.commit && s.registry.find((x) => x.id === id);
    const lacks = d ? await lacking({ ...d }) : [];
    if (s.runs[id]) s.runs[id]!.lacks = lacks;
  }
}

/** Installing or opening an app on a system it does not run on is refused. */
const mustRun = (s: State, id: string): void => {
  const d = s.registry.find((x) => x.id === id);
  if (d && !runsOn(d, s.host)) {
    throw new Error(`${d.name} does not run on this system`);
  }
};

type Io = Awaited<ReturnType<typeof io>> & { dir: string; all: AppDef[] };

/** One long job on one app: busy + step while it runs, a throw lands in `error`. */
async function job(
  s: State,
  id: string,
  step: string,
  work: (d: AppDef, r: () => Run, x: Io) => Promise<void>,
): Promise<void> {
  const found = s.registry.find((d) => d.id === id);
  if (!found) throw new Error(`no app ${id}`);
  const d = { ...found },
    dir = s.appsDir,
    all = s.registry.map((x) => ({ ...x }));
  const r = () => (s.runs[id] ??= blankRun());
  if (r().busy) return;
  Object.assign(r(), { busy: true, error: "", step });
  try {
    await work(d, r, { ...(await io()), dir, all });
  } catch (e) {
    r().error = msg(e);
  } finally {
    Object.assign(r(), { busy: false, step: "" });
  }
}

let line: Promise<unknown> = Promise.resolve();
/** One install at a time: parallel `am fix` runs race on aio's shared install, parallel builds swamp the machine. */
const inTurn = <T>(f: () => Promise<T>): Promise<T> => {
  const p = line.then(f);
  line = p.catch(() => {});
  return p;
};

let releaseLine: Promise<unknown> = Promise.resolve();
/** The launcher's own release mirror is one set of files: checks and updates must not race it. */
const inRelease = <T>(f: () => Promise<T>): Promise<T> => {
  const p = releaseLine.then(f);
  releaseLine = p.catch(() => {});
  return p;
};

/** Clone/fetch → build; the fingerprint and binary land in the run. */
const setup = (d: AppDef, r: () => Run, x: Io): Promise<void> => {
  r().step = "Waiting for other installs…";
  return inTurn(() => build(d, r, x));
};

async function build(d: AppDef, r: () => Run, x: Io): Promise<void> {
  const n = await needs();
  const { commit: had, artifact } = r(), info = { ...r().info }; // a copy: r() is live
  const say = (step: string) => (r().step = step);
  say("Downloading…");
  const kept = artifact && had ? await x.keepBuild(x.dir, d, had) : null;
  let commit = "";
  try {
    commit = await x.fetchRepo(x.dir, d);
    Object.assign(r(), { commit, remote: commit, artifact: "" });
    r().info = await x.localInfo(x.dir, d); // the new source's version, built or not
    const tools = await n.forBuild(x.dir, d, say);
    say("Building…");
    r().artifact = await x.build(x.dir, d, tools);
  } catch (e) {
    if (await kept?.undo()) {
      Object.assign(r(), { commit: had, artifact, info });
      throw new Error(`${msg(e)}\nThe version you had is kept.`);
    }
    throw e;
  } finally {
    await kept?.drop();
  }
  // built: what it calls at run time. A failure leaves the app installed, with a Fix button.
  try {
    await n.provide(d, say);
  } finally {
    r().lacks = await n.lacking(d);
  }
}

/** The defaults v2 shipped, frozen: every later one is new to a v2 store. */
const V2_DEFAULTS = [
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

/** Stored v1–v4 → v5. `s` arrives merged with the defaults, so `offered` is set here, not `??`-ed. */
export const migrate = (s: State, from: number): State => ({
  ...s,
  registry: (s.registry as V1[]).map(upgrade),
  offered: from < 3 ? V2_DEFAULTS : s.offered,
  // v4: first-run setup progress (absent in a v3 store)
  setup: (s as Partial<State>).setup ?? { step: "", error: "" },
});

const wipe = (r: Run) =>
  Object.assign(r, { commit: "", artifact: "", lacks: [], info: blankInfo() });

export const launcher = cell("launcher", {
  version: 5,
  // v2: entries gained extras + prebuild · v3: `offered` (see V2_DEFAULTS) · v4: `setup` · v5: entries gained os + needs
  onMigrate: migrate,
  state: {
    registry: DEFAULT_APPS,
    offered: DEFAULT_APPS.map((d) => d.id),
    appsDir: "",
    runs: {},
    checking: false,
    checkedAt: 0,
    missing: [],
    setup: { step: "", error: "" },
    behind: 0,
    host: "",
  } as State,
  persist: { include: ["registry", "offered", "appsDir"] },
  long: [
    "install",
    "fix",
    "reinstall",
    "updateAll",
    "uninstall",
    "open",
    "check",
    "selfCheck",
    "selfUpdate",
    "installTools",
    "scan",
    "setAppsDir",
  ],
  args: {
    reveal: [null, (v) => PLACES.includes(v as Place) || "unknown place"],
  },
  concurrency: {
    check: "first",
    scan: "newest",
    installTools: "first",
    selfCheck: "first",
    selfUpdate: "first",
  },
  methods: {
    addApp(s, d: AppDef) {
      const why = checkDef(d, s.registry);
      if (why !== true) throw new Error(why);
      s.registry.push({
        id: d.id,
        name: d.name.trim(),
        repo: d.repo.trim(),
        dir: d.dir,
        about: d.about.trim(),
        extras: [...d.extras],
        prebuild: d.prebuild,
        os: [...d.os],
        needs: [...d.needs],
      });
    },
    removeApp(s, id: string) {
      if (s.runs[id]?.busy) throw new Error(`${id} is busy`);
      s.registry = s.registry.filter((d) => d.id !== id);
      delete s.runs[id];
    },
    async setAppsDir(s, dir: string) {
      if (typeof dir !== "string") {
        throw new Error("install folder must be text");
      }
      if (Object.values(s.runs).some((r) => r.busy)) {
        throw new Error("wait for running installs");
      }
      const d = dir.trim();
      if (d && !/^(\/|~([\\/]|$)|[A-Za-z]:[\\/])/.test(d)) {
        throw new Error(
          "install folder must be an absolute path (or start with ~/)",
        );
      }
      s.appsDir = d;
      // the remote HEAD is the same anywhere; info + media cache belong to the old folder
      s.runs = Object.fromEntries(
        Object.entries(s.runs).map((
          [id, r],
        ) => [id, { ...blankRun(), remote: r.remote }]),
      );
      await rescan(s);
    },
    /** Read what is installed + built from disk. */
    scan: rescan,
    /** Ask each remote for its HEAD — a newer one turns Open into Update. */
    // aio-ok: re-reads runs after each await on purpose — an install may have moved them
    async check(s) {
      s.checking = true;
      try {
        const defs = s.registry.map((d) => ({ ...d })), dir = s.appsDir;
        const { remoteHead, remoteInfo, missingTools } = await io();
        const { lacking } = await needs();
        const before = s.missing.map((m) => m.tool).join();
        s.missing = await missingTools();
        if (s.missing.map((m) => m.tool).join() !== before) s.setup.error = ""; // that failure is past
        await Promise.all(defs.map(async (d) => {
          const head = await remoteHead(d).then(
            (h) => ({ h, e: "" }),
            (e) => ({ h: "", e: `update check: ${msg(e)}` }),
          );
          const rev = head.h.split(" ")[0] ?? "";
          const latest = rev && rev !== s.runs[d.id]?.latest.rev
            ? await remoteInfo(dir, d, rev).catch(() => null) // no info ≠ no update
            : null;
          const lacks = s.runs[d.id]?.commit ? await lacking(d) : [];
          if (s.appsDir !== dir) return; // folder changed meanwhile: its media is elsewhere
          if (!s.registry.some((x) => x.id === d.id)) return; // removed meanwhile
          const r = (s.runs[d.id] ??= blankRun());
          if (latest) r.latest = latest;
          if (r.busy) return;
          r.lacks = lacks;
          if (head.h) r.remote = head.h;
          const e = s.missing.some((m) => m.tool === "git") ? "" : head.e; // the banner says it once
          if (!r.error || r.error.startsWith("update check:")) r.error = e; // keep install errors
        }));
        s.checkedAt = Date.now();
      } finally {
        s.checking = false;
      }
    },
    /** Install or update: clone/fetch → am fix → deno task build --targets=electron. */
    async install(s, id: string) {
      mustRun(s, id);
      s.missing = await (await io()).missingTools();
      // aio-ok: just refreshed above — this is the new value, not a stale read
      if (!s.missing.length) s.setup.error = ""; // installed by hand since the last check
      await job(s, id, "Downloading…", setup);
    },
    /** Install what an installed app still misses (its card's Fix button). */
    async fix(s, id: string) {
      mustRun(s, id);
      await job(s, id, "Fixing…", (d, r) =>
        inTurn(async () => {
          const n = await needs();
          try {
            await n.provide(d, (step) => (r().step = step));
          } finally {
            r().lacks = await n.lacking(d);
          }
        }));
    },
    /** Install the tools `missing` names: git (+ curl on Linux), then aio's installer (deno + am). */
    async installTools(s) {
      s.setup = { step: "Starting…", error: "" };
      try {
        const x = await io();
        await x.setupTools((step) => (s.setup.step = step));
      } catch (e) {
        s.setup.error = msg(e);
      } finally {
        s.setup.step = "";
        const left = await io().then((x) => x.missingTools()).catch(() => null);
        if (left) s.missing = left; // a failed re-read keeps the last list
      }
    },
    /** Dismiss a setup error nothing is left to install for. */
    dismissSetup(s) {
      s.setup = { step: "", error: "" };
    },
    /** Update every app that has one: all queue at once, `inTurn` builds one at a time. */
    async updateAll(s) {
      const ids = s.registry.filter((d) =>
        runsOn(d, s.host) && actionOf(s.runs[d.id]) === "update"
      ).map((d) => d.id);
      await Promise.all(ids.map((id) => job(s, id, "Downloading…", setup)));
    },
    /** Is there a newer launcher? A release build mirrors the newest GitHub release and lets
     *  aio's updater judge it; a source run counts the commits its upstream is ahead. */
    async selfCheck(s) {
      await inRelease(async () => {
        const x = await io();
        if (x.FROM_SOURCE) {
          s.behind = await x.sourceBehind(x.PROJECT);
          return;
        }
        await x.mirrorRelease(false);
        await updates.check();
      });
    },
    /** Take it and restart: aio's updater verifies and swaps the build; a source run fast-forwards. */
    async selfUpdate(s) {
      const busy = () => {
        if (Object.values(s.runs).some((r) => r.busy)) {
          throw new Error(
            "wait for running installs, then update the launcher",
          );
        }
      };
      busy();
      await inRelease(async () => {
        const x = await io();
        if (x.FROM_SOURCE) {
          await x.sourcePull(x.PROJECT);
          s.behind = 0;
          x.restartSoon(() => aio.restart().catch(() => {}));
          return;
        }
        await x.mirrorRelease(true);
        busy(); // the download took a while
        await updates.check();
        await x.beforeRelaunch();
        await updates.apply();
      });
    },
    /** Delete the app's files, then install it fresh. */
    async reinstall(s, id: string) {
      mustRun(s, id);
      await job(s, id, "Removing…", async (d, r, x) => {
        await x.remove(x.dir, d, x.all);
        wipe(r());
        await setup(d, r, x);
      });
    },
    /** Delete the app's files (and extra repos no other app uses); its profile stays. */
    async uninstall(s, id: string) {
      await job(s, id, "Removing…", async (d, r, x) => {
        await x.remove(x.dir, d, x.all);
        wipe(r());
      });
    },
    /** Open the app's README, repo page, app folder or profile folder. */
    async reveal(s, id: string, what: Place) {
      const d = s.registry.find((x) => x.id === id);
      if (!d) throw new Error(`no app ${id}`);
      const dir = s.appsDir, artifact = s.runs[id]?.artifact ?? ""; // read before the await
      await (await io()).reveal(dir, { ...d }, artifact, what);
    },
    async open(s, id: string) {
      const path = s.runs[id]?.artifact,
        dir = s.appsDir,
        d = s.registry.find((x) => x.id === id);
      if (!path || !d) throw new Error(`${id} is not built`);
      mustRun(s, id);
      await (await io()).open(dir, { ...d }, path);
    },
  },
});
