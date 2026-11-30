// What apps need beside git, deno and am — the pure half: names, pinned downloads, version rules.

/** rust: rustup + a C compiler (+ ax for an aio-rs app) · the rest: programs an app calls. */
export const NEEDS = ["rust", "yt-dlp", "ffmpeg", "mtr", "claude"] as const;
export type Need = typeof NEEDS[number];

/** The programs that satisfy a need: any one group, whole. */
export const PROGRAMS: Record<Exclude<Need, "rust">, string[][]> = {
  "yt-dlp": [["yt-dlp"]],
  ffmpeg: [["ffmpeg", "ffprobe"]],
  mtr: [["mtr"], ["traceroute"]],
  claude: [["claude"]],
};

/** What `needs` means on `os`: macOS and Windows ship a traceroute of their own. */
export const needsOn = (needs: Need[], os: string): Need[] =>
  needs.filter((n) => n !== "mtr" || os === "linux");

type Arch = "x86_64" | "aarch64";
/** "<os>-<arch>" → x64 also runs on an ARM Windows (emulated). */
const pick = <T>(table: Record<string, T>, os: string, arch: string) =>
  table[`${os}-${arch as Arch}`] ??
    (os === "windows" ? table["windows-x86_64"] : undefined);

export const YTDLP =
  "https://github.com/yt-dlp/yt-dlp/releases/latest/download/";
/** yt-dlp's self-contained build (no Python needed). */
export const ytdlpFile = (os: string, arch: string): string | undefined =>
  pick(
    {
      "linux-x86_64": "yt-dlp_linux",
      "linux-aarch64": "yt-dlp_linux_aarch64",
      "darwin-x86_64": "yt-dlp_macos",
      "darwin-aarch64": "yt-dlp_macos",
      "windows-x86_64": "yt-dlp.exe",
      "windows-aarch64": "yt-dlp_arm64.exe",
    },
    os,
    arch,
  );

/** The SHA-256 a `SHA2-256SUMS` file lists for `file` ("" = none). */
export const sumOf = (sums: string, file: string): string =>
  sums.split("\n").map((l) => l.trim().split(/\s+\*?/))
    .find(([, name]) => name === file)?.[0] ?? "";

export const FFMPEG =
  "https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1/";
/** Static ffmpeg + ffprobe, pinned: SHA-256 as GitHub lists them for the release assets. */
export const ffmpegFiles = (
  os: string,
  arch: string,
): { name: string; file: string; sha256: string }[] => {
  const p = pick<[string, string, string]>(
    {
      "linux-x86_64": [
        "linux-x64",
        "e7e7fb30477f717e6f55f9180a70386c62677ef8a4d4d1a5d948f4098aa3eb99",
        "4f231a1960d83e403d08f7971e271707bec278a9ae18e21b8b5b03186668450d",
      ],
      "linux-aarch64": [
        "linux-arm64",
        "6bb182d0d75d23028db82e9e4f723ca69b853d055698486e6984ddb2c06fb8ce",
        "d17ae9b4c297d48e2521ba14e417bb0537c6ff77c584cdbcd6bb0d8d0307a2e8",
      ],
      "darwin-x86_64": [
        "darwin-x64",
        "ebdddc936f61e14049a2d4b549a412b8a40deeff6540e58a9f2a2da9e6b18894",
        "fa3add0ce901f7241abe0dfc0155d958fc834aca3f8ce61f87cc712ae669c1e0",
      ],
      "darwin-aarch64": [
        "darwin-arm64",
        "a90e3db6a3fd35f6074b013f948b1aa45b31c6375489d39e572bea3f18336584",
        "bb2db6f5d8cef919da12fbf592119a987202a8c060a886f3cab091f9cab90b64",
      ],
      "windows-x86_64": [
        "win32-x64",
        "04e1307997530f9cf2fe35cba2ca7e8875ca91da02f89d6c7243df819c94ad00",
        "3a7e2dc003dc2cd1472827e4c7c4f056ae1ae0ae7c5bbc580c99b49827351ba4",
      ],
    },
    os,
    arch,
  );
  return p
    ? [
      { name: "ffmpeg", file: `ffmpeg-${p[0]}`, sha256: p[1] },
      { name: "ffprobe", file: `ffprobe-${p[0]}`, sha256: p[2] },
    ]
    : [];
};

/** Windows' C compiler for Rust's gnu toolchain: portable, no admin, pinned as GitHub lists it. */
export const W64DEVKIT = {
  url:
    "https://github.com/skeeto/w64devkit/releases/download/v2.11.0/w64devkit-x64-2.11.0.7z.exe",
  sha256: "54c2bb9962e8a30c8270e34c5efc3d5fee579f53087fa7d435b95fbba2af7b2b",
};

const nums = (v: string) => v.split(/[.+-]/).slice(0, 3).map(Number);
/** a < b, as major.minor.patch. */
export const older = (a: string, b: string): boolean => {
  const [x, y] = [nums(a), nums(b)];
  const i = [0, 1, 2].find((n) => (x[n] || 0) !== (y[n] || 0));
  return i !== undefined && (x[i] || 0) < (y[i] || 0);
};

/** "aio-rs 0.5.0" → "0.5.0" ("" = not a version line). */
export const axVersion = (out: string): string =>
  out.match(/\b(\d+\.\d+\.\d+)\b/)?.[1] ?? "";

/** The newest "vX.Y.Z" in `git ls-remote --tags` output, without the v ("" = none). */
export const newestTag = (out: string): string =>
  [...out.matchAll(/refs\/tags\/v(\d+\.\d+\.\d+)$/gm)].map((m) => m[1]!)
    .reduce((best, v) => (!best || older(best, v) ? v : best), "");
