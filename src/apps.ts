// Pure app-list logic — shared by the cell, the server module, and the UI.

import { type Need, NEEDS } from "./needs.ts";

/** Where an app can run: the desktops by Deno.build.os name, then the phones (shown, not launched from here). */
export const OSES = ["linux", "darwin", "windows", "android", "ios"] as const;
export type Os = typeof OSES[number];
export const DESKTOPS: readonly Os[] = ["linux", "darwin", "windows"];
export const OS_LABEL: Record<Os, string> = {
  linux: "Linux",
  darwin: "macOS",
  windows: "Windows",
  android: "Android",
  ios: "iOS",
};

/** One entry of the app list. `dir` = the app's folder inside the repo ("" = root).
 *  `extras` = repos cloned beside it (build-time data); `prebuild` = a deno task run before the build;
 *  `os` = where it runs ([] = every desktop); `needs` = what it needs beside git, deno and am. */
export type AppDef = {
  id: string;
  name: string;
  repo: string;
  dir: string;
  about: string;
  extras: string[];
  prebuild: string;
  os: Os[];
  needs: Need[];
};

/** What the launcher knows about one app on this machine. */
export type Run = {
  commit: string; // checked-out HEAD ("" = not installed)
  remote: string; // remote HEAD from the last check ("" = unknown)
  artifact: string; // built binary path ("" = not built)
  lacks: string[]; // needs this machine misses (installed apps only)
  busy: boolean;
  step: string;
  error: string;
  info: Info; // from the installed copy
  latest: Info; // from the remote HEAD (last check)
};

/** The framework an app is built on: aio (deno.json) or aio-rs (aio.toml). */
export type Kind = "aio" | "aio-rs";

/** What an app says about itself: deno.json / aio.toml + README + icon file. "" = unknown. */
export type Info = {
  rev: string; // commit it was read at ("" = never read)
  kind: Kind;
  version: string;
  aio: string; // aio / aio-rs version the app is built on
  icon: string; // file path inside the app folder
  shot: string; // screenshot path inside the app folder
  date: string; // commit date, ISO
};

export type Media = "icon" | "shot";

export type Action = "install" | "update" | "open" | "busy";

/** Places the "..." menu opens. */
export const PLACES = ["readme", "repo", "appDir", "profileDir"] as const;
export type Place = typeof PLACES[number];

export const DEFAULT_APPS: AppDef[] = [
  {
    id: "amui",
    name: "amui",
    repo: "https://github.com/riagentic/aio",
    dir: "amui",
    about: "aio app manager",
    extras: [],
    prebuild: "",
    os: [],
    needs: [],
  },
  {
    id: "mdview",
    name: "mdview",
    repo: "https://github.com/riagentic/mdview",
    dir: "",
    about: "Markdown viewer",
    extras: [],
    prebuild: "",
    os: ["linux", "darwin", "windows", "android"],
    needs: [],
  },
  {
    id: "bsv",
    name: "bsv",
    repo: "https://github.com/riagentic/bsv",
    dir: "",
    about: "Bible Source Version reader",
    extras: ["https://github.com/riagentic/word"], // bible/word -> ../../word
    prebuild: "text",
    os: ["linux", "darwin", "windows", "android"],
    needs: [],
  },
  {
    id: "fixable",
    name: "fixable",
    repo: "https://github.com/riagentic/fixable",
    dir: "",
    about: "Linux desktop health checks",
    extras: [],
    prebuild: "",
    os: ["linux"],
    needs: [],
  },
  {
    id: "mushradar",
    name: "mushradar",
    repo: "https://github.com/riagentic/mushradar",
    dir: "",
    about: "Mushroom forecast map of Czechia",
    extras: [],
    prebuild: "",
    os: [],
    needs: [],
  },
  {
    id: "cc",
    name: "cc",
    repo: "https://github.com/riagentic/cc",
    dir: "",
    about: "Claude Control: Claude Code across projects",
    extras: [],
    prebuild: "",
    os: ["linux"],
    needs: ["claude"],
  },
  {
    id: "spacy",
    name: "spacy",
    repo: "https://github.com/riagentic/spacy",
    dir: "",
    about: "Where your disk space went",
    extras: [],
    prebuild: "",
    os: [],
    needs: [],
  },
  {
    id: "netmap",
    name: "netmap",
    repo: "https://github.com/riagentic/netmap",
    dir: "",
    about: "Local network and internet path map",
    extras: [],
    prebuild: "",
    os: [],
    needs: ["mtr"],
  },
  {
    id: "machine",
    name: "machine",
    repo: "https://github.com/riagentic/machine",
    dir: "",
    about: "Live hardware monitor for your PC",
    extras: [],
    prebuild: "wasm", // rebuilds src/syscalls.wasm with Rust; keeps the committed one without
    os: [],
    needs: [],
  },
  {
    id: "llama-master",
    name: "llama.master",
    repo: "https://github.com/riagentic/llama-master",
    dir: "",
    about: "Get, fit, run and chat with llama.cpp models",
    extras: [],
    prebuild: "",
    os: [],
    needs: [],
  },
  {
    id: "protector",
    name: "protector",
    repo: "https://github.com/riagentic/protector",
    dir: "",
    about: "Keeps your workstation from freezing",
    extras: [],
    prebuild: "service",
    os: ["linux"],
    needs: ["rust"], // protectord, its daemon
  },
  {
    id: "writy",
    name: "writy",
    repo: "https://github.com/riagentic/writy",
    dir: "",
    about: "Documents, sheets and slides in one .html file",
    extras: [],
    prebuild: "",
    os: [],
    needs: [],
  },
  {
    id: "fjssm",
    name: "fjssm",
    repo: "https://github.com/riagentic/fjssm",
    dir: "",
    about: "Fuzzy job shop scheduling (FJSS Maker)",
    extras: [],
    prebuild: "",
    os: [],
    needs: [],
  },
  {
    id: "ayd",
    name: "ayd",
    repo: "https://github.com/riagentic/ayd",
    dir: "",
    about: "YouTube video downloader (yt-dlp)",
    extras: [],
    prebuild: "",
    os: [],
    needs: ["yt-dlp", "ffmpeg"],
  },
  {
    id: "calcaio",
    name: "calcaio",
    repo: "https://github.com/riagentic/calcaio",
    dir: "",
    about: "Scientific calculator",
    extras: [],
    prebuild: "",
    os: [],
    needs: [],
  },
  {
    id: "space-invaders",
    name: "Space Invaders",
    repo: "https://github.com/riagentic/space-invaders",
    dir: "",
    about: "Neon arcade game",
    extras: [],
    prebuild: "",
    os: [],
    needs: [],
  },
  {
    id: "gt",
    name: "Globe Today",
    repo: "https://github.com/riagentic/gt",
    dir: "",
    about: "World news on a 3D globe",
    extras: [],
    prebuild: "",
    os: [],
    needs: [],
  },
  {
    id: "nvpulse",
    name: "nvpulse",
    repo: "https://github.com/riagentic/nvpulse",
    dir: "",
    about: "NVIDIA GPU monitor and tuner",
    extras: [],
    prebuild: "",
    os: ["linux"], // NVML + pkexec + systemd
    needs: [],
  },
  {
    id: "vju",
    name: "vju",
    repo: "https://github.com/riagentic/vju",
    dir: "",
    about: "Opens any file",
    extras: [],
    prebuild: "",
    os: [],
    needs: [],
  },
  {
    id: "javis",
    name: "javis",
    repo: "https://github.com/riagentic/javis",
    dir: "",
    about: "Visual map of Java and Spring projects",
    extras: [],
    prebuild: "",
    os: [],
    needs: [],
  },
  {
    id: "rtide",
    name: "rtide",
    repo: "https://github.com/riagentic/rtide",
    dir: "",
    about: "IDE for the Rattle language",
    extras: [],
    prebuild: "",
    os: ["linux"],
    needs: [],
  },
  {
    id: "mcx",
    name: "mcx",
    repo: "https://github.com/riagentic/mcx",
    dir: "",
    about: "Two-panel file manager",
    extras: [],
    prebuild: "",
    os: ["linux", "darwin"],
    needs: [],
  },
  {
    id: "qwen-fitq",
    name: "Qwen FITQ",
    repo: "https://github.com/riagentic/qwen-fitq",
    dir: "",
    about: "Local Qwen chat on an NVIDIA card",
    extras: [],
    prebuild: "",
    os: ["linux"],
    needs: [],
  },
];

/** Entries of the catalog are refreshed from it. Defaults not offered yet join the list; one the user removed stays removed. */
export const withNewDefaults = (
  registry: AppDef[],
  offered: string[],
): { registry: AppDef[]; offered: string[] } => ({
  registry: [
    // a catalog app follows the catalog (its systems, needs, build step), not its stored copy
    ...registry.map((d) =>
      DEFAULT_APPS.find((x) => x.id === d.id && x.repo === d.repo) ?? d
    ),
    ...DEFAULT_APPS.filter((d) =>
      !offered.includes(d.id) && !registry.some((x) => x.id === d.id)
    ),
  ],
  offered: [...new Set([...offered, ...DEFAULT_APPS.map((d) => d.id)])],
});

export const LABEL: Record<Action, string> = {
  install: "Install",
  update: "Update",
  open: "Open",
  busy: "Working…",
};

export const blankRun = (): Run => ({
  commit: "",
  remote: "",
  artifact: "",
  lacks: [],
  busy: false,
  step: "",
  error: "",
  info: blankInfo(),
  latest: blankInfo(),
});

export const blankInfo = (): Info => ({
  rev: "",
  kind: "aio",
  version: "",
  aio: "",
  icon: "",
  shot: "",
  date: "",
});

/** Whether `d` runs on `host` ("" = not known yet: no reason to refuse). */
export const runsOn = (d: AppDef, host: string): boolean =>
  !host || !d.os.length || d.os.includes(host as Os);

/** The OS tags a card shows, in OSES order. */
export const osTags = (d: AppDef): Os[] =>
  OSES.filter((o) => (d.os.length ? d.os : DESKTOPS).includes(o));

/** The disabled button's text on an OS the app does not run on: "Linux only". */
export const onlyLabel = (d: AppDef): string =>
  `${osTags(d).map((o) => OS_LABEL[o]).join(" · ")} only`;

/** The one button: what clicking it does now. */
export const actionOf = (r?: Run): Action =>
  !r
    ? "install"
    : r.busy
    ? "busy"
    : !r.commit
    ? "install"
    : r.remote && r.remote !== r.commit
    ? "update"
    : r.artifact
    ? "open"
    : "install";

export const idOf = (name: string): string =>
  name.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "");

/** Folder an extra repo is cloned into, beside the apps: ".../word.git" → "word". */
export const repoName = (url: string): string =>
  url.replace(/\/+$/, "").split(/[/:]/).pop()!.replace(/\.git$/, "");

/** Every repo an app needs, with the folder (under the apps dir) it lives in. */
export const sourcesOf = (d: AppDef): { repo: string; dir: string }[] => [
  { repo: d.repo, dir: d.id },
  ...d.extras.map((repo) => ({ repo, dir: repoName(repo) })),
];

const REPO = /^(https:\/\/|ssh:\/\/|git@|file:\/\/|\/)[^\s]+$/;
const DIR = /^([\w.-]+\/)*[\w.-]+$/;

/** true, or why the entry is refused (bad repo/dir would reach git and the filesystem).
 *  The wire can carry any JSON: shape-check it before a field reaches `.trim()` or a command. */
export const checkDef = (d: AppDef, list: AppDef[]): true | string => {
  if (!d || typeof d !== "object") return "app entry must be an object";
  if (typeof d.id !== "string" || !/^[a-z0-9][a-z0-9-]*$/.test(d.id)) {
    return "name needs a letter or digit";
  }
  if (typeof d.name !== "string" || !d.name.trim()) {
    return "app needs a title";
  }
  if (typeof d.about !== "string") return "description must be text";
  if (typeof d.repo !== "string") {
    return "repository must be an https://, ssh://, git@ or local path";
  }
  if (list.some((x) => x.id === d.id)) {
    return `"${d.id}" is already in the list`;
  }
  if (!REPO.test(d.repo)) {
    return "repository must be an https://, ssh://, git@ or local path";
  }
  if (
    typeof d.dir !== "string" ||
    (d.dir !== "" && (!DIR.test(d.dir) || d.dir.split("/").includes("..")))
  ) return "subfolder must be a plain relative path";
  if (
    !Array.isArray(d.extras) ||
    !d.extras.every((e) =>
      typeof e === "string" && REPO.test(e) &&
      /^[\w-][\w.-]*$/.test(repoName(e)) &&
      repoName(e) !== d.id
    )
  ) {
    return "extra repos must be https://, ssh://, git@ or local paths, not named like the app";
  }
  if (
    typeof d.prebuild !== "string" ||
    (d.prebuild !== "" && !/^\w[\w:.-]*$/.test(d.prebuild))
  ) return "build step must be a deno task name";
  if (
    !Array.isArray(d.os) || new Set(d.os).size !== d.os.length ||
    !d.os.every((o) => OSES.includes(o))
  ) return `systems must be some of ${OSES.join(", ")}`;
  if (
    !Array.isArray(d.needs) || new Set(d.needs).size !== d.needs.length ||
    !d.needs.every((n) => NEEDS.includes(n))
  ) return `needs must be some of ${NEEDS.join(", ")}`;
  if (
    sourcesOf(d).some((src) =>
      list.some((x) =>
        sourcesOf(x).some((o) => o.dir === src.dir && o.repo !== src.repo)
      )
    )
  ) return "a folder it needs is already used by another app";
  return true;
};

/** Browser URL of a repo ("" = not a web host): git@host:a/b.git, ssh://git@host/a/b → https://host/a/b. */
export const webOf = (repo: string): string => {
  const m = repo.match(
    /^(?:https:\/\/|ssh:\/\/git@|git@)([^/:]+)[/:](.+?)(?:\.git)?\/*$/,
  );
  return m ? `https://${m[1]}/${m[2]}` : "";
};

/** The app's README on GitHub, whose `/blob/HEAD/` layout this is ("" = not GitHub). */
export const readmeOf = (d: AppDef): string => {
  const web = webOf(d.repo);
  return web.startsWith("https://github.com/")
    ? `${web}/blob/HEAD/${d.dir ? `${d.dir}/` : ""}README.md`
    : "";
};

type Cfg = { version?: unknown; aioVersion?: unknown; name?: unknown };
const str = (v: unknown) => (typeof v === "string" ? v : "");

/** aio's app id rule (appId → title → package name → folder), slugged: the profile is ~/.<id>. */
export const profileIdOf = (
  cfg: { appId?: unknown; title?: unknown; name?: unknown },
  folder: string,
): string =>
  idOf(
    [str(cfg.appId), str(cfg.title), str(cfg.name).split("/").pop()]
      .find(Boolean) ?? folder,
  );

type Toml = Record<string, unknown>;
const obj = (v: unknown): Toml =>
  v && typeof v === "object" && !Array.isArray(v) ? v as Toml : {};

/** aio-rs app: version from aio.toml's [app]; aio-rs's from Cargo.toml's dependency (tag, else version). */
export const rsVersionsOf = (
  cfg: Toml | null,
  cargo: Toml | null,
): Pick<Info, "version" | "aio"> => {
  const deps = {
    ...obj(obj(cargo?.workspace).dependencies),
    ...obj(cargo?.dependencies),
  };
  const dep = Object.entries(deps).find(([k, v]) =>
    k === "aio-rs" || obj(v).package === "aio-rs"
  )?.[1];
  return {
    version: str(obj(cfg?.app).version).replace(/^v/, ""),
    aio:
      (typeof dep === "string"
        ? dep
        : str(obj(dep).tag) || str(obj(dep).version))
        .replace(/^v/, ""),
  };
};

/** Where aio apps keep their icon, best first (.aio/build is the generated one). */
export const ICONS = [
  "src/icon.svg",
  "src/icon.png",
  "assets/icon.svg",
  "assets/icon.png",
  "icon.svg",
  "icon.png",
];

/** version + aio from deno.json; an app inside the aio repo is on that repo's version. */
export const versionsOf = (
  cfg: Cfg | null,
  root: Cfg | null,
): Pick<Info, "version" | "aio"> => ({
  version: str(cfg?.version).replace(/^v/, ""),
  aio: (str(cfg?.aioVersion) ||
    (str(root?.name) === "@riagentic/aio" ? str(root?.version) : ""))
    .replace(/^v/, ""),
});

/** First local image the README shows — the app's own screenshot. */
export const shotOf = (readme: string): string => {
  for (
    const m of readme.matchAll(
      /!\[[^\]]*\]\(\s*<?([^)\s>]+)|<img\b[^>]*\bsrc=["']([^"']+)/g,
    )
  ) {
    const src = (m[1] ?? m[2] ?? "").replace(/^\.\//, "");
    if (
      /\.(png|jpe?g|webp|gif)$/i.test(src) && !/^[a-z]+:|^\/|\.\./i.test(src)
    ) return src;
  }
  return "";
};

/** raw file URL of a GitHub repo ("" = not GitHub) — where a not-installed app's info comes from. */
export const rawOf = (d: AppDef, rev = "HEAD"): string => {
  const web = webOf(d.repo);
  return web.startsWith("https://github.com/")
    ? `https://raw.githubusercontent.com/${web.slice(19)}/${rev}/${
      d.dir ? `${d.dir}/` : ""
    }`
    : "";
};

/** "0.4", "0.3 → 0.4" — the version strip on a card. */
/** The button text: "Update to v0.4" only when the version moves, else plain "Update". */
export const goLabel = (r?: Run): string => {
  const act = actionOf(r), next = r?.latest.version;
  return act === "update" && next && next !== r?.info.version
    ? `Update to v${next}`
    : LABEL[act];
};

export const versionLabel = (r?: Run): string => {
  const now = r?.info.version, next = r?.latest.version;
  return !r?.commit
    ? next ? `v${next}` : ""
    : now && next && next !== now && actionOf(r) === "update"
    ? `v${now} → v${next}`
    : now
    ? `v${now}`
    : "";
};

/** The info a card shows: the installed copy's, else the remote's. */
export const shownInfo = (r?: Run): Info =>
  r?.commit && r.info.rev ? r.info : r?.latest ?? blankInfo();

/** Image URL for the UI ("" = none); the query busts the cache when the file changes. */
export const mediaUrl = (id: string, r: Run | undefined, kind: Media) => {
  const i = shownInfo(r), path = i[kind];
  return path
    ? `/media/${id}/${kind}?v=${encodeURIComponent(`${i.rev}:${path}`)}`
    : "";
};

export type Sort = "name" | "updated" | "status";

const RANK: Record<Action, number> = {
  update: 0,
  busy: 1,
  open: 2,
  install: 3,
};

/** Filter by text, then sort — pure, for the toolbar. */
export const viewOf = (
  defs: AppDef[],
  runs: Record<string, Run>,
  q: string,
  sort: Sort,
): AppDef[] => {
  const t = q.trim().toLowerCase();
  const date = (d: AppDef) => shownInfo(runs[d.id]).date;
  return defs
    .filter((d) => !t || `${d.name} ${d.about}`.toLowerCase().includes(t))
    .toSorted((a, b) =>
      sort === "updated"
        ? date(b).localeCompare(date(a)) || a.name.localeCompare(b.name)
        : sort === "status"
        ? RANK[actionOf(runs[a.id])] - RANK[actionOf(runs[b.id])] ||
          a.name.localeCompare(b.name)
        : a.name.localeCompare(b.name)
    );
};

/** The built file that opens an app on this OS, best first (Deno.build.os names). */
const OPENS: Record<string, RegExp[]> = {
  linux: [/\.AppImage$/],
  windows: [/\.exe$/], // the one-click SFX
  darwin: [/\.app\.tar\.gz$/, /\.zip$/, /\.dmg$/], // unpacked to a .app once
};

export const pickArtifact = (files: string[], os: string): string => {
  for (const re of OPENS[os] ?? []) {
    const f = files.find((x) => re.test(x));
    if (f) return f;
  }
  return "";
};
