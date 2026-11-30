// Server-only: find and install what apps need beside git, deno and am.
import { join } from "@std/path";
import { type AppDef, rsVersionsOf } from "./apps.ts";
import {
  appleGit,
  appleTools,
  CARGO_BIN,
  download,
  type Extra,
  HOME,
  kindOf,
  linuxPackages,
  OS,
  rootOf,
  run,
  sh,
  sha256,
  toml,
  TOOLS_BIN,
  TOOLS_DIR,
  which,
  workOf,
} from "./launcher.server.ts";
import {
  axVersion,
  FFMPEG,
  ffmpegFiles,
  type Need,
  needsOn,
  newestTag,
  older,
  PROGRAMS,
  sumOf,
  W64DEVKIT,
  YTDLP,
  ytdlpFile,
} from "./needs.ts";
import { MTR_PACKAGES, RUST_PACKAGES } from "./setup.ts";

type Say = (step: string) => void;
const ARCH = Deno.build.arch;
const EXE = OS === "windows" ? ".exe" : "";
const LOG = join(TOOLS_DIR, "setup.log");
const AIO_RS = "https://github.com/riagentic/aio-rs";

// ── Rust ─────────────────────────────────────────────────────────────────────

/** Windows: a Rust of the launcher's own (gnu host + portable gcc, no admin, no Visual Studio),
 *  so the person's, if any, is never touched. Elsewhere: the usual ~/.cargo. */
const WIN = join(TOOLS_DIR, "rust");
const RUST: Extra = OS === "windows"
  ? {
    first: [join(WIN, "cargo", "bin"), join(TOOLS_DIR, "w64devkit", "bin")],
    vars: {
      CARGO_HOME: join(WIN, "cargo"),
      RUSTUP_HOME: join(WIN, "rustup"),
    },
  }
  : { first: [CARGO_BIN] }; // rustup's cargo before a distro's: apps pin their toolchain
const has = async (cmd: string) => !!await which(cmd, RUST.first);

const compiler = () =>
  OS === "darwin" ? appleTools() : OS === "windows" ? has("gcc") : has("cc");

const rustReady = async () =>
  await compiler() && await has("rustup") && await has("cargo");

/** An official installer script: fetched whole, run, deleted. */
async function script(url: string, name: string, args: string[]) {
  const at = join(TOOLS_DIR, name);
  await Deno.writeFile(at, await download(url));
  try {
    await (name.endsWith(".ps1")
      ? sh(
        "powershell",
        [
          "-NoProfile",
          "-NonInteractive",
          "-ExecutionPolicy",
          "Bypass",
          "-File",
          at,
          ...args,
        ],
        HOME,
        LOG,
        name,
        RUST,
      )
      : name.endsWith(".exe")
      ? sh(at, args, HOME, LOG, name, RUST)
      : sh(
        name.endsWith(".bash") ? "bash" : "/bin/sh",
        [at, ...args],
        HOME,
        LOG,
        name,
        RUST,
      ));
  } finally {
    await Deno.remove(at).catch(() => {});
  }
}

async function fetchChecked(url: string, want: string) {
  const b = await download(url);
  if (!want || await sha256(b) !== want) {
    throw new Error(`${url} does not match its checksum — not installed`);
  }
  return b;
}

async function installRust(say: Say): Promise<void> {
  if (!await compiler() || (OS === "linux" && !await has("mksquashfs"))) {
    if (OS === "windows") {
      say("Downloading a C compiler…");
      const at = join(TOOLS_DIR, "w64devkit.7z.exe");
      await Deno.writeFile(
        at,
        await fetchChecked(W64DEVKIT.url, W64DEVKIT.sha256),
      );
      try {
        await sh(
          at,
          ["-y", `-o${TOOLS_DIR}`],
          HOME,
          LOG,
          "unpacking w64devkit",
        );
      } finally {
        await Deno.remove(at).catch(() => {});
      }
      // Rust links -lgcc_eh; this static gcc has it inside libgcc, so an empty archive satisfies it
      await Deno.writeTextFile(
        join(TOOLS_DIR, "w64devkit", "lib", "libgcc_eh.a"),
        "!<arch>\n",
      );
    } else if (OS === "darwin") {
      say("Installing a C compiler — finish Apple's installer window…");
      await appleGit();
    } else {
      say("Installing a C compiler — enter your password…");
      await linuxPackages(
        LOG,
        RUST_PACKAGES,
        "a C compiler",
        "the button again",
      );
    }
  }
  if (!await has("rustup") || !await has("cargo")) {
    say("Installing Rust…");
    const args = ["-y", "--profile", "minimal"];
    const skip = {
      ...RUST,
      vars: { ...RUST.vars, RUSTUP_INIT_SKIP_PATH_CHECK: "yes" },
    };
    if (OS === "windows") {
      const at = join(TOOLS_DIR, "rustup-init.exe");
      const base =
        "https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-gnu/rustup-init.exe";
      const sum = new TextDecoder().decode(await download(`${base}.sha256`))
        .trim().split(/\s/)[0]!;
      await Deno.writeFile(at, await fetchChecked(base, sum));
      try {
        await sh(
          at,
          [
            ...args,
            "--no-modify-path",
            "--default-host",
            "x86_64-pc-windows-gnu",
          ],
          HOME,
          LOG,
          "Rust installer",
          skip,
        );
      } finally {
        await Deno.remove(at).catch(() => {});
      }
    } else {
      const at = join(TOOLS_DIR, "rustup-init.sh");
      await Deno.writeFile(at, await download("https://sh.rustup.rs"));
      try {
        await sh("/bin/sh", [at, ...args], HOME, LOG, "Rust installer", skip);
      } finally {
        await Deno.remove(at).catch(() => {});
      }
    }
  }
}

/** The aio-rs release an app is built on; one that names none (a branch, a path) gets the newest. */
async function axWanted(work: string): Promise<string> {
  const pin = rsVersionsOf(
    null,
    toml(await Deno.readTextFile(join(work, "Cargo.toml")).catch(() => null)),
  ).aio;
  if (/^\d+\.\d+\.\d+$/.test(pin)) return pin;
  return newestTag(
    (await run("git", ["ls-remote", "--tags", AIO_RS], HOME)).out,
  );
}

const axNow = async () =>
  await has("ax")
    ? axVersion(
      (await run(await which("ax", RUST.first), ["--version"], HOME, RUST)).all,
    )
    : "";

/** ax, at least as new as the app's aio-rs: the release's installer, else from source. */
async function installAx(work: string, say: Say): Promise<void> {
  const want = await axWanted(work), now = await axNow();
  if (now && (!want || !older(now, want))) return;
  if (!want) throw new Error("no aio-rs release found to install ax from");
  say(`Installing aio-rs ${want}…`);
  const ok = async () => {
    const v = await axNow();
    return !!v && !older(v, want);
  };
  const ext = OS === "windows" ? "ps1" : "sh";
  // it ends with `ax setup`, which fails on optional pieces: what counts is ax itself
  await script(
    `${AIO_RS}/releases/download/v${want}/install.${ext}`,
    `aio-rs-install.${ext}`,
    [],
  )
    .catch(() => {});
  if (await ok()) return;
  say(`Building aio-rs ${want}… (minutes, once)`); // no prebuilt for this machine or release
  await sh(
    "cargo",
    [
      "install",
      "--locked",
      "--force",
      "--git",
      AIO_RS,
      "--tag",
      `v${want}`,
      "aio-rs-cli",
    ],
    HOME,
    LOG,
    "building ax",
    RUST,
  );
}

// ── programs apps call ───────────────────────────────────────────────────────

async function putBin(name: string, b: Uint8Array): Promise<void> {
  await Deno.mkdir(TOOLS_BIN, { recursive: true });
  const at = join(TOOLS_BIN, name + EXE);
  await Deno.writeFile(`${at}.part`, b);
  if (OS !== "windows") await Deno.chmod(`${at}.part`, 0o755);
  await Deno.rename(`${at}.part`, at);
}

const INSTALL: Record<Exclude<Need, "rust">, (say: Say) => Promise<void>> = {
  "yt-dlp": async (say) => {
    const file = ytdlpFile(OS, ARCH);
    if (!file) throw new Error(`no yt-dlp download for ${OS} ${ARCH}`);
    say("Downloading yt-dlp…");
    const sums = new TextDecoder().decode(
      await download(`${YTDLP}SHA2-256SUMS`),
    );
    await putBin("yt-dlp", await fetchChecked(YTDLP + file, sumOf(sums, file)));
  },
  ffmpeg: async (say) => {
    const files = ffmpegFiles(OS, ARCH);
    if (!files.length) throw new Error(`no ffmpeg download for ${OS} ${ARCH}`);
    say("Downloading ffmpeg…");
    for (const f of files) {
      await putBin(f.name, await fetchChecked(FFMPEG + f.file, f.sha256));
    }
  },
  mtr: async (say) => {
    say("Installing mtr — enter your password…");
    await linuxPackages(LOG, MTR_PACKAGES, "mtr", "the button again");
  },
  claude: async (say) => {
    say("Installing Claude Code…");
    await script("https://claude.ai/install.sh", "claude-install.bash", []);
  },
};

const present = async (n: Need): Promise<boolean> => {
  if (n === "rust") return rustReady();
  for (const group of PROGRAMS[n]) {
    if ((await Promise.all(group.map((p) => which(p)))).every(Boolean)) {
      return true;
    }
  }
  return false;
};

/** The app's needs this machine misses. */
export async function lacking(d: AppDef): Promise<Need[]> {
  const needs = needsOn(d.needs, OS);
  const ok = await Promise.all(needs.map(present));
  return needs.filter((_, i) => !ok[i]);
}

/** What the build itself needs (Rust, ax), installed when missing. Returns the build's environment. */
export async function forBuild(
  appsDir: string,
  d: AppDef,
  say: Say,
): Promise<Extra> {
  const work = workOf(rootOf(appsDir), d);
  const rs = await kindOf(work) === "aio-rs";
  if (!rs && !d.needs.includes("rust")) return {};
  await Deno.mkdir(TOOLS_DIR, { recursive: true });
  await installRust(say);
  if (rs) await installAx(work, say);
  return RUST;
}

/** Install every need that is missing; each is tried, the failures are thrown together. */
export async function provide(d: AppDef, say: Say): Promise<void> {
  await Deno.mkdir(TOOLS_DIR, { recursive: true });
  const failed: string[] = [];
  for (const n of await lacking(d)) {
    await (n === "rust" ? installRust(say) : INSTALL[n](say))
      .catch((e) => failed.push(e instanceof Error ? e.message : String(e)));
  }
  if (failed.length) throw new Error(failed.join("\n"));
}
