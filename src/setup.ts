// First-run setup, the pure half: which steps get the missing tools onto this machine.

/** packages: git + curl from the Linux package manager · git: MinGit (Windows) or Apple's Command Line Tools · aio: aio's installer (deno + am). */
export type Step = "packages" | "git" | "aio";

/** The tools an install needs on `os`: aio's installer itself needs git (+ curl outside Windows/macOS). */
export const toolsFor = (os: string): string[] =>
  os === "linux" ? ["git", "curl", "deno", "am"] : ["git", "deno", "am"];

/** The steps, in order, that install what `gone` names. */
export const planSetup = (os: string, gone: string[]): Step[] => [
  ...(gone.includes("git") || gone.includes("curl")
    ? [os === "linux" ? "packages" as const : "git" as const]
    : []),
  ...(gone.includes("deno") || gone.includes("am") ? ["aio" as const] : []),
];

export const stepLabel = (os: string, step: Step): string =>
  step === "packages"
    ? "Installing git and curl — enter your password…"
    : step === "aio"
    ? "Installing aio, deno and am…"
    : os === "darwin"
    ? "Installing git — finish Apple's installer window…"
    : "Downloading git…";

const PKG = "git curl unzip"; // unzip: deno ships as a .zip
/** Linux package managers, by the program that proves one, and the commands that install PKG. */
export const PACKAGE_MANAGERS: Record<string, string[]> = {
  "apt-get": ["apt-get update", `apt-get install -y ${PKG}`],
  dnf: [`dnf install -y ${PKG}`],
  pacman: [`pacman -S --needed --noconfirm ${PKG}`],
  zypper: [`zypper --non-interactive install ${PKG}`],
};

/** The same commands for a person to paste into a terminal. */
export const sudoLine = (cmds: string[]): string =>
  cmds.map((c) => `sudo ${c}`).join(" && ");
