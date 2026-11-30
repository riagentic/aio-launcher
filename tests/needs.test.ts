import { assertEquals } from "@std/assert";
import { DEFAULT_APPS, withNewDefaults } from "../src/apps.ts";
import {
  axVersion,
  ffmpegFiles,
  needsOn,
  newestTag,
  older,
  sumOf,
  ytdlpFile,
} from "../src/needs.ts";
import { RUST_PACKAGES, sudoLine } from "../src/setup.ts";

Deno.test("every desktop has its yt-dlp and ffmpeg download", () => {
  for (const os of ["linux", "darwin", "windows"]) {
    for (const arch of ["x86_64", "aarch64"]) {
      assertEquals(typeof ytdlpFile(os, arch), "string");
      assertEquals(
        ffmpegFiles(os, arch).map((f) => [f.name, f.sha256.length]),
        [["ffmpeg", 64], ["ffprobe", 64]],
      );
    }
  }
  assertEquals(ytdlpFile("freebsd", "x86_64"), undefined);
});

Deno.test("needsOn: mtr is Linux's alone", () => {
  assertEquals(needsOn(["mtr", "ffmpeg"], "linux"), ["mtr", "ffmpeg"]);
  assertEquals(needsOn(["mtr", "ffmpeg"], "windows"), ["ffmpeg"]);
});

Deno.test("sumOf reads the exact file's line", () => {
  const sums = "aa  yt-dlp\nbb *yt-dlp.exe\r\ncc  yt-dlp_linux\n";
  assertEquals(sumOf(sums, "yt-dlp"), "aa");
  assertEquals(sumOf(sums, "yt-dlp.exe"), "bb");
  assertEquals(sumOf(sums, "yt-dlp_macos"), "");
});

Deno.test("ax versions: numbers, not text; the newest tag wins", () => {
  assertEquals(older("0.4.2", "0.10.0"), true);
  assertEquals(older("0.5.0", "0.5.0"), false);
  assertEquals(older("1.0.0", "0.9.9"), false);
  assertEquals(axVersion("aio-rs 0.5.0\n"), "0.5.0");
  assertEquals(axVersion("no"), "");
  assertEquals(
    newestTag(
      "a\trefs/tags/v0.9.0\nb\trefs/tags/v0.10.1\nc\trefs/tags/v0.10.1^{}\nd\trefs/tags/x",
    ),
    "0.10.1",
  );
});

Deno.test("Rust's Linux packages bring what ax build --appimage calls", () => {
  for (const cmds of Object.values(RUST_PACKAGES)) {
    assertEquals(/squashfs/.test(sudoLine(cmds)), true);
  }
});

Deno.test("a stored catalog app follows the catalog; a look-alike from another repo does not", () => {
  const ids = DEFAULT_APPS.map((d) => d.id);
  const now = DEFAULT_APPS.find((d) => d.id === "protector")!;
  const old = { ...now, os: [], needs: [], prebuild: "" };
  const fork = { ...old, repo: "https://github.com/a/protector" };
  assertEquals(withNewDefaults([old], ids).registry, [now]);
  assertEquals(withNewDefaults([fork], ids).registry, [fork]);
});
