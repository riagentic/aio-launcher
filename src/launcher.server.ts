// Server-only I/O: git, am, deno, and launching built apps.
import {
  basename,
  dirname,
  extname,
  fromFileUrl,
  join,
  SEPARATOR as SEP,
} from "@std/path";
import { parse as parseToml } from "@std/toml";
import {
  type AppDef,
  blankInfo,
  ICONS,
  type Info,
  type Kind,
  type Media,
  pickArtifact,
  type Place,
  profileIdOf,
  rawOf,
  readmeOf,
  rsVersionsOf,
  type Run,
  shotOf,
  sourcesOf,
  versionsOf,
  webOf,
} from "./apps.ts";
import {
  PACKAGE_MANAGERS,
  planSetup,
  type Step,
  stepLabel,
  sudoLine,
  toolsFor,
} from "./setup.ts";

export const HOME = Deno.env.get("HOME") ?? Deno.env.get("USERPROFILE") ?? ".";
const dec = (b: Uint8Array) => new TextDecoder().decode(b);
// deno-lint-ignore no-control-regex
const plain = (s: string) => s.replace(/\x1b\[[0-9;?]*[A-Za-z]/g, "");
/** The last `n` lines as a terminal shows them: a progress bar's `\r` redraws keep only the final one. */
export const tail = (s: string, n = 6) =>
  plain(s).trim().split("\n").map((l) =>
    l.replace(/\r$/, "").split("\r").at(-1)
  )
    .slice(-n).join("\n");

export const OS = Deno.build.os;
/** What the launcher downloads: MinGit on Windows, the programs apps need (bin), its log. */
export const TOOLS_DIR = join(HOME, ".aio-launcher", "tools");
export const TOOLS_BIN = join(TOOLS_DIR, "bin");
/** Where rustup puts cargo, and aio-rs's installer ax. */
export const CARGO_BIN = join(
  Deno.env.get("CARGO_HOME") ?? join(HOME, ".cargo"),
  "bin",
);
/** Where the tools live when a desktop start (Finder, a menu) gave no shell PATH. */
const TOOL_DIRS = [
  join(HOME, ".deno", "bin"),
  CARGO_BIN,
  join(HOME, ".local", "bin"),
  TOOLS_BIN, // last: a program the person installed wins
  ...(OS === "darwin" ? ["/opt/homebrew/bin", "/usr/local/bin"] : []),
  ...(OS === "windows" ? [join(TOOLS_DIR, "git", "cmd")] : []),
];

/** Extra environment of one command: `first` = folders put before the PATH. */
export type Extra = { first?: string[]; vars?: Record<string, string> };

/** Our own AIO_* / ELECTRON_* settings must not leak into the apps we build or run. */
const env = (first: string[] = []): Record<string, string> => {
  const e = Object.fromEntries(
    Object.entries(Deno.env.toObject()).filter(([k]) =>
      !/^(AIO_|ELECTRON_)/.test(k)
    ),
  );
  const key = Object.keys(e).find((k) => k.toUpperCase() === "PATH") ?? "PATH";
  const sep = OS === "windows" ? ";" : ":";
  const have = (e[key] ?? "").split(sep).filter((d) => d && !first.includes(d));
  const last = TOOL_DIRS.filter((d) => !have.includes(d) && !first.includes(d));
  e[key] = [...first, ...have, ...last].join(sep);
  return e;
};

const DEFAULT_ROOT = join(HOME, ".aio-launcher", "apps");
export const rootOf = (appsDir: string): string =>
  appsDir ? appsDir.replace(/^~(?=[\\/]|$)/, HOME) : DEFAULT_ROOT;
export const workOf = (root: string, d: AppDef) => join(root, d.id, d.dir);

const AIO_INSTALL = OS === "windows"
  ? "irm https://raw.githubusercontent.com/riagentic/aio/main/install.ps1 | iex"
  : "curl -fsSL https://raw.githubusercontent.com/riagentic/aio/main/install.sh | sh";

/** `cmd` as found on the PATH the launcher gives its children, or "". */
export async function which(
  cmd: string,
  first: string[] = [],
): Promise<string> {
  const e = env(first),
    key = Object.keys(e).find((k) => k.toUpperCase() === "PATH");
  const exts = OS === "windows" ? [".exe", ".cmd", ".bat"] : [""];
  for (const dir of (key ? e[key]! : "").split(OS === "windows" ? ";" : ":")) {
    for (const x of exts) {
      const p = join(dir, cmd + x);
      if (dir && await Deno.stat(p).then((s) => s.isFile, () => false)) {
        return p;
      }
    }
  }
  return "";
}

/** macOS ships /usr/bin/git as a stub: it works only once the Command Line Tools are in. */
export const appleTools = () =>
  run("xcode-select", ["-p"], HOME).then((r) => r.ok, () => false);

async function present(tool: string): Promise<boolean> {
  const p = await which(tool);
  return OS === "darwin" && p === "/usr/bin/git" ? await appleTools() : !!p;
}

const packageManager = async () => {
  for (const pm of Object.keys(PACKAGE_MANAGERS)) {
    if (await which(pm)) return pm;
  }
  return "";
};

/** How a person gets `tool` by hand — shown when setup cannot do it. */
async function howTo(tool: string): Promise<string> {
  if (tool === "deno" || tool === "am") return AIO_INSTALL;
  if (OS === "windows") return "winget install Git.Git";
  if (OS === "darwin") return "xcode-select --install";
  const pm = await packageManager();
  return pm ? sudoLine(PACKAGE_MANAGERS[pm]!) : "your package manager";
}

/** The tools an install needs that this machine lacks — setup installs them. */
export async function missingTools(): Promise<{ tool: string; how: string }[]> {
  const tools = toolsFor(OS);
  const found = await Promise.all(tools.map(present));
  const gone = tools.filter((_, i) => !found[i]);
  return Promise.all(
    gone.filter((t) => t !== "deno" || !gone.includes("am")) // one installer for both
      .map(async (tool) => ({ tool, how: await howTo(tool) })),
  );
}

export async function run(
  cmd: string,
  args: string[],
  cwd: string,
  extra: Extra = {},
) {
  // Windows runs am through its .cmd shim — cmd.exe only ever sees our fixed words
  const [exe, argv] = OS === "windows" && cmd === "am"
    ? ["cmd", ["/d", "/c", "am", ...args]]
    : [cmd, args];
  let out: Deno.CommandOutput;
  try {
    out = await new Deno.Command(exe, {
      args: argv,
      cwd,
      stdin: "null",
      clearEnv: true,
      // no prompt may wait on a person: a git login window would hang the update check
      env: {
        ...env(extra.first),
        GIT_TERMINAL_PROMPT: "0",
        GCM_INTERACTIVE: "never",
        NO_COLOR: "1",
        // a stalled HTTP clone/fetch/ls-remote gives up instead of holding a check forever
        GIT_HTTP_LOW_SPEED_LIMIT: "1000",
        GIT_HTTP_LOW_SPEED_TIME: "30",
        ...extra.vars,
      },
    }).output(); // a missing program throws here, synchronously
  } catch (e) {
    if (e instanceof Deno.errors.NotFound && !(await exists(cwd))) {
      throw new Error(`folder not found: ${cwd}`);
    }
    if (e instanceof Deno.errors.NotFound && toolsFor(OS).includes(cmd)) {
      throw new Error(`${cmd} is not installed — press “Install” at the top`);
    }
    throw e;
  }
  return {
    ok: out.success,
    out: dec(out.stdout).trim(),
    all: dec(out.stdout) + dec(out.stderr),
  };
}

/** run + append to the app's log + throw with the output tail on failure. */
export async function sh(
  cmd: string,
  args: string[],
  cwd: string,
  log: string,
  what = `${cmd} ${args[0]}`,
  extra: Extra = {},
): Promise<string> {
  const r = await run(cmd, args, cwd, extra);
  await Deno.writeTextFile(log, `$ ${cmd} ${args.join(" ")}\n${r.all}\n`, {
    append: true,
  });
  if (!r.ok) {
    throw new Error(
      cmd === "git" && NO_ACCESS.test(r.all)
        ? NO_ACCESS_MSG
        : `${what} failed:\n${tail(r.all)}`,
      { cause: r.all },
    );
  }
  return r.out;
}

/** What git says when a repo needs a login (private) or does not exist. */
const NO_ACCESS =
  /could not read Username|Authentication failed|Repository not found|terminal prompts disabled/;
const NO_ACCESS_MSG =
  "no access — the repo is private (needs a git login) or gone";

export const exists = (p: string) => Deno.stat(p).then(() => true, () => false);
const logOf = async (root: string, d: AppDef) => {
  await Deno.mkdir(root, { recursive: true });
  return join(root, `${d.id}.log`);
};

const MARK = ".aio-launcher";

/** Clones are reset and deleted only inside a folder the launcher owns: marked, or new/empty when first used. */
async function own(root: string): Promise<void> {
  if (await exists(join(root, MARK))) return;
  const empty = await Array.fromAsync(Deno.readDir(root)).then(
    (es) => es.length === 0,
    () => true, // missing
  );
  if (!empty && root !== DEFAULT_ROOT) {
    throw new Error(
      `${root} is not empty and not an aio-launcher folder — choose an empty one`,
    );
  }
  await Deno.mkdir(root, { recursive: true });
  await Deno.writeTextFile(
    join(root, MARK),
    "Managed by AIO APPS LAUNCHER: app clones here are reset and deleted.\n",
  );
}

/** Version fingerprint = the HEADs of every repo the app needs, space-joined. */
export async function remoteHead(d: AppDef): Promise<string> {
  const one = async (repo: string) => {
    const r = await run("git", ["ls-remote", "--", repo, "HEAD"], HOME);
    const head = r.out.split(/\s/)[0];
    if (!r.ok || !head) {
      throw new Error(
        NO_ACCESS.test(r.all)
          ? NO_ACCESS_MSG
          : tail(r.all, 2) || `${repo} has no HEAD`,
      );
    }
    return head;
  };
  return (await Promise.all(sourcesOf(d).map((x) => one(x.repo)))).join(" ");
}

/** Clone each repo, or move an existing clone to its remote HEAD. Returns the new fingerprint. */
export async function fetchRepo(appsDir: string, d: AppDef): Promise<string> {
  const root = rootOf(appsDir);
  await own(root);
  const log = await logOf(root, d);
  const heads: string[] = [];
  for (const src of sourcesOf(d)) {
    const dir = join(root, src.dir);
    if (await exists(join(dir, ".git"))) {
      // the URL, not `origin`: a leftover clone of a removed app may point elsewhere
      await sh("git", ["fetch", "--depth=1", "--", src.repo, "HEAD"], dir, log);
      await sh("git", ["reset", "--hard", "FETCH_HEAD"], dir, log); // launcher-owned clone
    } else {
      await sh("git", ["clone", "--depth=1", "--", src.repo, dir], root, log);
    }
    heads.push(await sh("git", ["rev-parse", "HEAD"], dir, log));
  }
  return heads.join(" ");
}

export const kindOf = async (work: string): Promise<Kind> =>
  await exists(join(work, "aio.toml")) ? "aio-rs" : "aio";

export const toml = (t: string | null) => {
  try {
    return t ? parseToml(t) : null;
  } catch {
    return null;
  }
};

/** aio: am fix links dep/aio (+ installs Electron for an offline app), then builds the electron target.
 *  aio-rs: ax builds the desktop app. `tools` = the environment its compilers need. Returns the binary. */
export async function build(
  appsDir: string,
  d: AppDef,
  tools: Extra = {},
): Promise<string> {
  const root = rootOf(appsDir),
    work = workOf(root, d),
    log = await logOf(root, d);
  if (await kindOf(work) === "aio-rs") {
    if (d.prebuild) {
      throw new Error("a build step is a deno task: aio-rs apps have none");
    }
    // named: a repo may hold several programs (vju: 25), and ax then asks which
    const app = toml(await Deno.readTextFile(join(work, "aio.toml")))?.app as
      | { id?: string }
      | undefined;
    // a launcher-owned build folder: ax's shared one refuses a second checkout of the same app
    await sh(
      "ax",
      [
        "build",
        ...(app?.id ? [app.id] : []),
        ...(OS === "linux" ? ["--appimage"] : []),
      ],
      work,
      log,
      "ax build",
      {
        ...tools,
        vars: {
          ...tools.vars,
          AIORT_TARGET_DIR: join(root, ".target"),
          AIORT_OUTPUT: "text",
        },
      },
    );
    return await artifactOf(work) ??
      fail("build finished but its manifest names no desktop artifact");
  }
  // an online app starts from the shared Electron store: the build needs no Electron of its own
  const cfg = await Deno.readTextFile(join(work, "deno.json")).then(
    JSON.parse,
    () => null,
  );
  const online = cfg?.build?.electronRuntime === "online";
  await sh("am", online ? ["fix", "--no-download"] : ["fix"], work, log);
  // launcher ≤ 0.1.3 unpacked macOS apps into dist/*.open — the build refuses foreign files there
  const dist = join(work, "dist");
  for (const e of await Array.fromAsync(Deno.readDir(dist)).catch(() => [])) {
    if (e.name.endsWith(".open")) {
      await Deno.remove(join(dist, e.name), { recursive: true });
    }
  }
  if (d.prebuild) {
    const what = `deno task ${d.prebuild}`;
    await sh("deno", ["task", d.prebuild], work, log, what, tools);
  }
  // not `compile`: its default target is per-app (mushradar: browser)
  const make = () =>
    sh("deno", ["task", "build", "--targets=electron"], work, log);
  // Apple's disk-image tool fails now and then ("No space left" with plenty): once more settles it
  await make().catch((e) =>
    OS === "darwin" && /hdiutil: /.test(String(e.cause)) ? make() : fail(msg(e))
  );
  return await artifactOf(work) ??
    fail("build finished but dist/manifest.json names no electron artifact");
}

const msg = (e: unknown) => (e instanceof Error ? e.message : String(e));
const fail = (why: string): never => {
  throw new Error(why);
};

/** Set the working build aside while a new one is made: `undo` puts it and its source
 *  back (an update that does not build must not cost the app that works), `drop` deletes it. */
export async function keepBuild(appsDir: string, d: AppDef, commit: string) {
  const root = rootOf(appsDir),
    dist = join(workOf(root, d), "dist"),
    kept = join(root, ".prev", d.id);
  const drop = () => Deno.remove(kept, { recursive: true }).catch(() => {});
  await drop();
  await Deno.mkdir(dirname(kept), { recursive: true });
  // Windows refuses to move a folder something runs from: then there is nothing to put back
  const ok = await Deno.rename(dist, kept).then(() => true, () => false);
  const undo = async (): Promise<boolean> => {
    if (!ok) return false;
    const heads = commit.split(" ");
    for (const [i, src] of sourcesOf(d).entries()) {
      const r = await run(
        "git",
        ["reset", "--hard", heads[i] ?? ""],
        join(root, src.dir),
      ).catch(() => ({ ok: false }));
      if (!r.ok) return false;
    }
    await Deno.remove(dist, { recursive: true }).catch(() => {});
    return Deno.rename(kept, dist).then(() => true, () => false);
  };
  return { undo, drop };
}

type Manifest = {
  targets?: { target: string; ok: boolean; artifacts?: { file: string }[] }[];
};

/** The built app from dist/'s manifest: aio's manifest.json (electron targets) or ax's <id>.manifest.json. */
async function artifactOf(work: string): Promise<string | undefined> {
  const names = await Array.fromAsync(Deno.readDir(join(work, "dist"))).then(
    (es) => es.map((e) => e.name),
    (): string[] => [],
  );
  const name = names.includes("manifest.json")
    ? "manifest.json"
    : names.find((n) => n.endsWith(".manifest.json"));
  const m: Manifest = name
    ? await Deno.readTextFile(join(work, "dist", name)).then(
      JSON.parse,
      () => ({}),
    )
    : {};
  const file = pickArtifact(
    (m.targets ?? []).filter((t) =>
      t.ok && /^(electron|desktop|appimage)/.test(t.target)
    ).flatMap((t) => t.artifacts ?? []).map((a) => a.file),
    OS,
  );
  return file && await exists(join(work, "dist", file))
    ? join(work, "dist", file)
    : undefined;
}

/** What is already on disk: HEAD + built binary per app. */
export async function scan(
  appsDir: string,
  defs: AppDef[],
): Promise<
  Record<string, { commit: string; artifact: string; info: Info }>
> {
  const root = rootOf(appsDir);
  const one = async (d: AppDef) => {
    const heads = await Promise.all(
      sourcesOf(d).map(async (src) => {
        const r = await run("git", ["rev-parse", "HEAD"], join(root, src.dir))
          .catch(() => ({ ok: false, out: "" })); // no such folder
        return r.ok ? r.out : "";
      }),
    );
    const commit = heads.every(Boolean) ? heads.join(" ") : ""; // any repo missing = not installed
    return [d.id, {
      commit,
      artifact: await artifactOf(workOf(root, d)) ?? "",
      info: commit ? await localInfo(appsDir, d) : blankInfo(),
    }] as const;
  };
  return Object.fromEntries(await Promise.all(defs.map(one)));
}

/** An AppImage mounts itself with FUSE; where FUSE is missing it can unpack and run instead. */
const noFuse = async () =>
  OS === "linux" &&
  !(await exists("/dev/fuse") &&
    !!(await which("fusermount3") || await which("fusermount")));

/** aio runs the new AppImage to verify it, then restarts into it: without FUSE it must unpack. */
export async function beforeRelaunch(): Promise<void> {
  if (!await noFuse()) return;
  Deno.env.set("APPIMAGE_EXTRACT_AND_RUN", "1");
  Deno.env.delete("AIO_PARENT_PID"); // the old runtime's: the new launcher would end with it
}

/** A per-app 0700 temp dir: an AppImage unpacks into $TMPDIR before the app starts,
 *  and the shared /tmp is world-writable (aio warns about exactly this). */
async function privateTmp(root: string, id: string): Promise<string> {
  const dir = join(root, ".tmp", id);
  await Deno.mkdir(dir, { recursive: true, mode: 0o700 });
  await Deno.chmod(dir, 0o700).catch(() => {}); // umask may have widened it
  return dir;
}

/** Start a built app detached — it outlives the launcher. Throws when it quits failing right away. */
export async function open(
  appsDir: string,
  d: AppDef,
  artifact: string,
): Promise<void> {
  if (!await exists(artifact)) {
    throw new Error(
      `${basename(artifact)} is missing — press Install to build it again`,
    );
  }
  const root = rootOf(appsDir);
  // macOS: the program inside the .app, run directly — `open` would drop our environment
  const exe = OS === "darwin"
    ? await macExe(join(root, ".open", d.id), artifact)
    : artifact;
  const child = new Deno.Command(exe, {
    // its own folder: aio looks for <cwd>/dist/app.js BEFORE the app's own copy — run
    // from the launcher's folder, an app showed whatever page was built there
    cwd: workOf(root, d),
    stdin: "null",
    stdout: "null",
    stderr: "null",
    clearEnv: true,
    env: {
      ...env(),
      AIO_MOVE_TO_APPLICATIONS: "never", // the launcher owns where the app lives
      AIORT_MOVE_TO_APPLICATIONS: "never", // aio-rs's name for it
      ...(OS === "linux" ? { TMPDIR: await privateTmp(root, d.id) } : {}),
      ...(await noFuse() ? { APPIMAGE_EXTRACT_AND_RUN: "1" } : {}),
    },
  }).spawn();
  child.unref();
  const quit = await Promise.race([
    child.status,
    new Promise<null>((r) => setTimeout(r, 5_000, null)),
  ]);
  if (quit && !quit.success) {
    throw new Error(
      `${
        basename(artifact)
      } quit at start (exit code ${quit.code}) — its log is in ⋯ → Profile Directory`,
    );
  }
}

/** macOS ships a .app inside an archive: unpack it into `dir` (again when the archive
 *  changed — never into dist/, which the next build refuses to empty), return its program. */
async function macExe(dir: string, archive: string): Promise<string> {
  const stamp = join(dir, ".from"),
    want = `${archive} ${(await Deno.stat(archive)).mtime?.getTime()}`;
  if (await Deno.readTextFile(stamp).catch(() => "") !== want) {
    await Deno.remove(dir, { recursive: true }).catch(() => {});
    await Deno.mkdir(dir, { recursive: true });
    const x = async (cmd: string, args: string[]) => {
      const r = await run(cmd, args, dir);
      if (!r.ok) throw new Error(`${cmd} failed:\n${tail(r.all)}`);
    };
    if (archive.endsWith(".dmg")) {
      const mnt = `${dir}.mnt`;
      await x("hdiutil", [
        "attach",
        "-nobrowse",
        "-readonly",
        "-mountpoint",
        mnt,
        archive,
      ]);
      try {
        await x("sh", ["-c", 'cp -R "$1"/*.app "$2"/', "sh", mnt, dir]);
      } finally {
        await run("hdiutil", ["detach", mnt], dir);
      }
    } else if (archive.endsWith(".zip")) {
      await x("ditto", ["-x", "-k", archive, dir]);
    } else await x("tar", ["-xzf", archive, "-C", dir]);
    await Deno.writeTextFile(stamp, want);
  }
  const app = (await Array.fromAsync(Deno.readDir(dir)))
    .find((e) => e.name.endsWith(".app"))?.name;
  if (!app) throw new Error(`no .app inside ${basename(archive)}`);
  const bin = join(dir, app, "Contents", "MacOS");
  const exe = (await Array.fromAsync(Deno.readDir(bin))).find((e) => e.isFile);
  if (!exe) throw new Error(`no program inside ${app}`);
  return join(bin, exe.name);
}

/** Hand a URL or folder to the desktop (browser / file manager). */
function launch(target: string): void {
  const [cmd, ...args] = OS === "darwin"
    ? ["open"]
    : OS === "windows"
    ? ["explorer"]
    : ["xdg-open"];
  new Deno.Command(cmd!, {
    args: [...args, target],
    stdin: "null",
    stdout: "null",
    stderr: "null",
    clearEnv: true,
    env: env(),
  }).spawn().unref();
}

/** Open one of an app's places. Throws when it does not exist (yet). */
export async function reveal(
  appsDir: string,
  d: AppDef,
  artifact: string,
  what: Place,
): Promise<void> {
  const work = workOf(rootOf(appsDir), d);
  const need = async (p: string, why: string) => {
    if (!p || !await exists(p)) throw new Error(why);
    return p;
  };
  const url = (u: string) => {
    if (!u) throw new Error(`${d.repo} has no web page`);
    return u;
  };
  const appDir = artifact && await exists(artifact) ? dirname(artifact) : work;
  launch(
    what === "readme"
      ? url(readmeOf(d))
      : what === "repo"
      ? url(webOf(d.repo))
      : what === "appDir"
      ? await need(appDir, `${d.name} is not installed`)
      : await need(
        await profileOf(work),
        `${d.name} has no profile yet — open it once`,
      ),
  );
}

async function profileOf(work: string): Promise<string> {
  const rs = toml(
    await Deno.readTextFile(join(work, "aio.toml")).catch(() => null),
  );
  if (rs) {
    const id = (rs.app as { id?: unknown } | undefined)?.id;
    return typeof id === "string" && /^[\w.-]+$/.test(id)
      ? join(rsHome(), "aio-rt", "apps", id)
      : "";
  }
  const cfg = await Deno.readTextFile(join(work, "deno.json")).then(
    JSON.parse,
    () => null,
  );
  return cfg ? join(HOME, `.${profileIdOf(cfg, basename(work))}`) : "";
}

/** The data home aio-rs apps live under, per OS (aio-rs docs/persistence/files.md). */
const rsHome = () =>
  OS === "windows"
    ? Deno.env.get("LOCALAPPDATA") ?? join(HOME, "AppData", "Local")
    : OS === "darwin"
    ? join(HOME, "Library", "Application Support")
    : Deno.env.get("XDG_DATA_HOME") || join(HOME, ".local", "share");

/** Delete an app's clone, log and unpacked macOS copy, and its extra repos that no other app in `all` uses. Profile stays. */
export async function remove(
  appsDir: string,
  d: AppDef,
  all: AppDef[],
): Promise<void> {
  const root = rootOf(appsDir);
  await own(root);
  const shared = new Set(
    all.filter((x) => x.id !== d.id).flatMap(sourcesOf).map((x) => x.dir),
  );
  const dirs = sourcesOf(d).map((x) => x.dir).filter((x) => !shared.has(x));
  for (
    const p of [
      ...dirs,
      `${d.id}.log`,
      join(".open", d.id),
      join(".tmp", d.id),
      join(".media", d.id),
      join(".prev", d.id),
    ]
  ) {
    await Deno.remove(join(root, p), { recursive: true }).catch((e) => {
      if (e instanceof Deno.errors.NotFound) return;
      // Windows: a running app keeps its folder
      throw /os error (5|32)\b/.test(String(e))
        ? new Error(`${d.name} is running — close it, then try again`)
        : e;
    });
  }
}

// ── app info: icon, screenshot, versions ─────────────────────────────────────

const json = (t: string | null) => {
  try {
    return t ? JSON.parse(t) : null;
  } catch {
    return null;
  }
};
const firstOf = async <T>(xs: T[], ok: (x: T) => Promise<boolean>) => {
  for (const x of xs) if (await ok(x)) return x;
  return undefined;
};

/** Info from the installed copy. */
export async function localInfo(appsDir: string, d: AppDef): Promise<Info> {
  const root = rootOf(appsDir), repo = join(root, d.id), work = workOf(root, d);
  const text = (p: string) =>
    Deno.readTextFile(join(work, p)).catch(() => null);
  const has = (p: string) => exists(join(work, p));
  const git = (args: string[]) =>
    run("git", args, repo).then((r) => (r.ok ? r.out : ""), () => "");
  const built = join(work, ".aio", "build", "AppDir"); // aio's generated icon
  const gen = await Array.fromAsync(Deno.readDir(built)).then(
    (es) => es.find((e) => e.name.endsWith(".png"))?.name,
    () => undefined,
  );
  const shot = shotOf(await text("README.md") ?? "");
  const kind = await kindOf(work);
  return {
    rev: await git(["rev-parse", "HEAD"]),
    kind,
    date: await git(["log", "-1", "--format=%cI"]),
    ...(kind === "aio-rs"
      ? rsVersionsOf(
        toml(await text("aio.toml")),
        toml(await text("Cargo.toml")),
      )
      : versionsOf(
        json(await text("deno.json")),
        d.dir
          ? json(
            await Deno.readTextFile(join(repo, "deno.json")).catch(() => null),
          )
          : null,
      )),
    icon: await firstOf(ICONS, has) ??
      (gen ? `.aio/build/AppDir/${gen}` : ""),
    shot: await firstOf([shot, "docs/screenshot.png"].filter(Boolean), has) ??
      "",
  };
}

const MAX = 8 << 20; // a README image bigger than this is not a thumbnail
/** GET a file, or null: failed, or over MAX (stopped at MAX, never buffered whole). */
const get = async (url: string): Promise<Uint8Array | null> => {
  const r = await fetch(url, { signal: AbortSignal.timeout(15_000) }).catch(
    () => null,
  );
  if (!r?.ok || !r.body || Number(r.headers.get("content-length")) > MAX) {
    await r?.body?.cancel();
    return null;
  }
  const parts: Uint8Array[] = [];
  let size = 0;
  try {
    for await (const p of r.body) {
      size += p.length;
      if (size > MAX) {
        await r.body.cancel().catch(() => {});
        return null;
      }
      parts.push(p);
    }
  } catch {
    return null;
  }
  const b = new Uint8Array(size);
  parts.reduce((at, p) => (b.set(p, at), at + p.length), 0);
  return b;
};
const cacheOf = (root: string, id: string, path: string) =>
  join(root, ".media", id, path.replaceAll("/", "_"));

/** Info from the remote at `rev` (GitHub only); its icon + screenshot land in the media cache. */
export async function remoteInfo(
  appsDir: string,
  d: AppDef,
  rev: string,
): Promise<Info> {
  const base = rawOf(d, rev), root = rootOf(appsDir);
  if (!base) throw new Error(`${d.repo} is not on GitHub`);
  const text = async (url: string) => {
    const b = await get(url);
    return b && new TextDecoder().decode(b);
  };
  const cfg = await text(`${base}deno.json`);
  const rs = cfg === null ? await text(`${base}aio.toml`) : null;
  if (cfg === null && rs === null) {
    throw new Error(`no deno.json or aio.toml in ${d.repo}`);
  }
  await Deno.mkdir(join(root, ".media", d.id), { recursive: true });
  const keep = async (path: string) => {
    const b = await get(base + path);
    if (b) await Deno.writeFile(cacheOf(root, d.id, path), b);
    return !!b;
  };
  const shot = shotOf(await text(`${base}README.md`) ?? "");
  return {
    rev,
    kind: rs === null ? "aio" : "aio-rs",
    date: "",
    ...(rs === null
      ? versionsOf(
        json(cfg),
        d.dir
          ? json(await text(`${rawOf({ ...d, dir: "" }, rev)}deno.json`))
          : null,
      )
      : rsVersionsOf(toml(rs), toml(await text(`${base}Cargo.toml`)))),
    icon: await firstOf(ICONS, keep) ?? "",
    shot: await firstOf([shot, "docs/screenshot.png"].filter(Boolean), keep) ??
      "",
  };
}

const TYPES: Record<string, string> = {
  ".png": "image/png",
  ".svg": "image/svg+xml",
  ".jpg": "image/jpeg",
  ".jpeg": "image/jpeg",
  ".webp": "image/webp",
  ".gif": "image/gif",
};

/** dir/rel with symlinks resolved — throws when it leaves dir (a repo can ship a symlink). */
async function inside(dir: string, rel: string): Promise<string> {
  const [base, p] = await Promise.all([
    Deno.realPath(dir),
    Deno.realPath(join(dir, rel)),
  ]);
  if (!p.startsWith(base + SEP)) throw new Error("outside the app folder");
  return p;
}

/** The /media route: an app's icon or screenshot, from its install or the cache. */
export async function media(
  appsDir: string,
  d: AppDef,
  r: Run | undefined,
  kind: Media,
): Promise<Response> {
  const root = rootOf(appsDir), local = !!(r?.commit && r.info.rev);
  const path = (local ? r!.info : r?.latest)?.[kind] ?? "";
  const type = TYPES[extname(path).toLowerCase()];
  const body = path && type
    ? await inside(
      local ? workOf(root, d) : join(root, ".media", d.id),
      local ? path : basename(cacheOf(root, d.id, path)),
    ).then((p) => Deno.readFile(p)).catch(() => null)
    : null;
  return body
    ? new Response(body, {
      headers: {
        "content-type": type!,
        "cache-control": "max-age=31536000, immutable", // the URL carries the rev
        "content-security-policy":
          "default-src 'none'; style-src 'unsafe-inline'", // an SVG from a repo runs nothing
        "x-content-type-options": "nosniff",
      },
    })
    : new Response("not found", { status: 404 });
}

// ── the launcher's own updates ───────────────────────────────────────────────

/** The newest GitHub release, mirrored in the layout aio's updater reads (`<dir>/prod/<os>-<arch>.json`). */
export const RELEASE_DIR = join(HOME, ".aio-launcher", "release");
const LATEST = Deno.env.get("AIO_LAUNCHER_RELEASES") ?? // a test release host
  "https://github.com/riagentic/aio-launcher/releases/latest/download/";
/** Run from source (deno is the process): nothing to swap — that is `git pull`. */
export const FROM_SOURCE = /^deno(\.exe)?$/i.test(basename(Deno.execPath()));
/** The checkout a source run runs from. */
export const PROJECT = FROM_SOURCE
  ? fromFileUrl(new URL("..", import.meta.url))
  : "";

/** Commits the checkout is behind its upstream, when a fast-forward can take them (else 0). */
export async function sourceBehind(dir: string): Promise<number> {
  const git = (...args: string[]) => run("git", args, dir);
  if (!(await git("rev-parse", "--verify", "-q", "@{u}")).ok) return 0; // no repo, no upstream
  const f = await git("fetch", "-q");
  if (!f.ok) throw new Error(`launcher update check: ${tail(f.all, 2)}`);
  const r = await git("rev-list", "--left-right", "--count", "HEAD...@{u}");
  const [ahead, behind] = r.out.split(/\s+/).map(Number);
  return r.ok && !ahead ? behind ?? 0 : 0;
}

/** Fast-forward the checkout. A changed setup (deno.json) is tried in a throwaway checkout
 *  first: the running one only moves to a commit that sets up — and at once, since a dev
 *  run restarts the moment its files change. */
export async function sourcePull(dir: string): Promise<void> {
  await Deno.mkdir(TOOLS_DIR, { recursive: true });
  const log = join(TOOLS_DIR, "setup.log");
  const git = (...args: string[]) => sh("git", args, dir, log);
  // am fix may re-resolve the lock: that edit is not the person's
  await git("checkout", "-q", "--", "deno.lock").catch(() => {});
  if (await git("status", "--porcelain", "--untracked-files=no")) {
    throw new Error(
      `${dir} has changes of its own — commit or stash them, then update`,
    );
  }
  if (!await sourceBehind(dir)) return;
  const setup = await git(
    "diff",
    "--name-only",
    "HEAD",
    "@{u}",
    "--",
    "deno.json",
  );
  if (setup) {
    const tmp = await Deno.makeTempDir({ prefix: "aio-launcher-" });
    const trial = join(tmp, "src");
    try {
      await git("worktree", "add", "-q", "--detach", trial, "@{u}");
      await sh("am", ["fix"], trial, log);
    } finally {
      await git("worktree", "remove", "--force", trial).catch(() => {});
      await Deno.remove(tmp, { recursive: true }).catch(() => {});
    }
  }
  await git("merge", "-q", "--ff-only", "@{u}");
  if (setup) await sh("am", ["fix"], dir, log); // everything is cached by now
}

let soon: ReturnType<typeof setTimeout> | undefined;
/** Restart in a moment, unless the dev watcher does it first: its stop cancels this (app.ts). */
export const restartSoon = (go: () => void): void => {
  clearTimeout(soon);
  soon = setTimeout(go, 6_000);
};
export const cancelRestart = (): void => clearTimeout(soon);

/** Copy the newest release's manifests for this machine; `withBuild` also the file they name. */
export async function mirrorRelease(withBuild: boolean): Promise<void> {
  const dir = join(RELEASE_DIR, "prod"), plat = `${OS}-${Deno.build.arch}`;
  await Deno.mkdir(dir, { recursive: true });
  const keep = new Set<string>();
  // a zip install reads the kind-specific manifest first, then the platform's
  for (const name of [`${plat}.json`, `${plat}.electron-zip.json`]) {
    const r = await fetch(LATEST + name, {
      signal: AbortSignal.timeout(15_000),
    });
    if (r.status === 404) {
      await r.body?.cancel();
      continue; // this release has no such manifest
    }
    if (!r.ok) {
      await r.body?.cancel();
      throw new Error(`launcher release: HTTP ${r.status} for ${name}`);
    }
    const text = await r.text();
    await Deno.writeTextFile(join(dir, name), text);
    keep.add(name);
    const file = basename(String(JSON.parse(text).url ?? ""));
    if (!withBuild || !file) continue;
    keep.add(file);
    if (await exists(join(dir, file))) continue;
    const b = await fetch(LATEST + file, {
      signal: AbortSignal.timeout(30 * 60_000),
    });
    if (!b.ok || !b.body) {
      await b.body?.cancel();
      throw new Error(`launcher release: HTTP ${b.status} for ${file}`);
    }
    await Deno.writeFile(join(dir, `${file}.part`), b.body); // aio checks its sha256
    await Deno.rename(join(dir, `${file}.part`), join(dir, file));
  }
  // what the newest release does not name is an older one: gone, or it piles up
  for await (const e of Deno.readDir(dir)) {
    if (!keep.has(e.name) && (withBuild || e.name.endsWith(".json"))) {
      await Deno.remove(join(dir, e.name), { recursive: true });
    }
  }
}

// ── First-run setup: git, then aio's own installer (deno + am) ──────────────

/** Git for Windows' portable build, pinned: SHA-256 as GitHub lists it for the release asset. */
const MINGIT_TAG = "v2.56.0.windows.4";
const MINGIT: Record<string, [file: string, sha256: string]> = {
  x86_64: [
    "MinGit-2.56.0.4-64-bit.zip",
    "e3bf78351fe777fba47ddee5950082f8a98bb0f02604fdc7ba3ee2cb68ffa877",
  ],
  aarch64: [
    "MinGit-2.56.0.4-arm64.zip",
    "70f7649f78088c1db1d2f3571ca46a04d5bef06e4e9d56d8ed7f9829e8c6c4db",
  ],
};

export const download = async (
  url: string,
): Promise<Uint8Array<ArrayBuffer>> => {
  const res = await fetch(url, { signal: AbortSignal.timeout(10 * 60_000) });
  if (!res.ok) throw new Error(`download failed (${res.status}): ${url}`);
  return new Uint8Array(await res.arrayBuffer());
};

export const sha256 = async (b: Uint8Array<ArrayBuffer>) =>
  Array.from(
    new Uint8Array(await crypto.subtle.digest("SHA-256", b)),
    (x) => x.toString(16).padStart(2, "0"),
  ).join("");

/** MinGit into TOOLS_DIR/git (on TOOL_DIRS): checksum first, unpacked by Windows' own tar. */
async function minGit(log: string): Promise<void> {
  const [file, want] = MINGIT[Deno.build.arch] ?? [];
  if (!file) throw new Error(`no git download for ${Deno.build.arch}`);
  const zip = await download(
    `https://github.com/git-for-windows/git/releases/download/${MINGIT_TAG}/${file}`,
  );
  if (await sha256(zip) !== want) {
    throw new Error(`${file} does not match its checksum — not installed`);
  }
  const dir = join(TOOLS_DIR, "git"),
    part = `${dir}.part`,
    at = join(TOOLS_DIR, file);
  await Deno.remove(part, { recursive: true }).catch(() => {});
  await Deno.mkdir(part, { recursive: true });
  await Deno.writeFile(at, zip);
  try {
    const tar = join(
      Deno.env.get("SystemRoot") ?? "C:\\Windows",
      "System32",
      "tar.exe",
    );
    await sh(tar, ["-xf", at, "-C", part], HOME, log, "unpacking git");
  } finally {
    await Deno.remove(at).catch(() => {});
  }
  await Deno.remove(dir, { recursive: true }).catch(() => {});
  await Deno.rename(part, dir);
}

/** Apple's installer window brings git; wait for it (up to 30 min) instead of guessing. */
export async function appleGit(): Promise<void> {
  const r = await run("xcode-select", ["--install"], HOME); // opens the window, returns at once
  if (!r.ok) {
    throw new Error(`Apple's installer did not open:\n${tail(r.all, 3)}`);
  }
  for (const end = Date.now() + 30 * 60_000; Date.now() < end;) {
    await new Promise((r) => setTimeout(r, 5_000));
    if (await appleTools()) return;
  }
  throw new Error(
    "Apple's Command Line Tools did not finish installing — press “Install” to try again",
  );
}

/** `what` (a table of setup.ts) as root, via the desktop's own password window. */
export async function linuxPackages(
  log: string,
  table = PACKAGE_MANAGERS,
  what = "git and curl",
  next = "“Check for updates”",
): Promise<void> {
  const pm = await packageManager();
  if (!pm) {
    throw new Error(
      `install ${what} with your package manager, then press ${next}`,
    );
  }
  const cmds = table[pm]!;
  const byHand = `Or run this in a terminal, then press ${next}:\n${
    sudoLine(cmds)
  }`;
  if (!(await which("pkexec"))) throw new Error(byHand);
  const r = await run("pkexec", ["/bin/sh", "-c", cmds.join(" && ")], HOME);
  await Deno.writeTextFile(log, `$ pkexec ${cmds.join(" && ")}\n${r.all}\n`, {
    append: true,
  });
  if (!r.ok) {
    throw new Error(
      `installing ${what} failed:\n${tail(r.all, 3)}\n${byHand}`,
    );
  }
}

/** aio's own installer, as its README runs it: clones aio, installs deno (checksummed) and am. */
async function aioInstaller(log: string): Promise<void> {
  const name = OS === "windows" ? "install.ps1" : "install.sh";
  const script = await download(
    `https://raw.githubusercontent.com/riagentic/aio/main/${name}`,
  );
  const at = join(TOOLS_DIR, name);
  await Deno.writeFile(at, script);
  try {
    if (OS === "windows") {
      const ps = join(
        Deno.env.get("SystemRoot") ?? "C:\\Windows",
        "System32",
        "WindowsPowerShell",
        "v1.0",
        "powershell.exe",
      );
      await sh(
        ps,
        [
          "-NoProfile",
          "-NonInteractive",
          "-ExecutionPolicy",
          "Bypass",
          "-File",
          at,
        ],
        HOME,
        log,
        "aio installer",
      );
    } else {
      await sh("/bin/sh", [at], HOME, log, "aio installer");
    }
  } finally {
    await Deno.remove(at).catch(() => {});
  }
}

/** Install every missing tool, one step at a time; `say` shows the step. Throws what is still missing. */
export async function setupTools(say: (step: string) => void): Promise<void> {
  await Deno.mkdir(TOOLS_DIR, { recursive: true });
  const log = join(TOOLS_DIR, "setup.log");
  const steps: Record<Step, () => Promise<void>> = {
    packages: () => linuxPackages(log),
    git: () => (OS === "windows" ? minGit(log) : appleGit()),
    aio: () => aioInstaller(log),
  };
  for (const step of planSetup(OS, (await missingTools()).map((m) => m.tool))) {
    say(stepLabel(OS, step));
    await steps[step]();
  }
  const left = await missingTools();
  if (left.length) {
    throw new Error(
      `still missing: ${left.map((m) => m.tool).join(", ")} — see ${log}`,
    );
  }
}
