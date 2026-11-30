import { testUI } from "aio/testing";
import App from "../src/App.tsx";
import { blankRun } from "../src/apps.ts";
import { launcher, type State } from "../src/cell.ts";

testUI(
  App,
  "cards show Install; settings adds and removes an app",
  async (ui) => {
    await ui.waitFor(() =>
      ui["go-amui"].text === "Install" && ui["go-mdview"].text === "Install"
    );
    ui.SettingsLink.click();
    ui.NameInput.type("Demo App");
    ui.RepositoryInput.type("https://github.com/a/demo");
    ui.AddButton.click();
    await ui.expectCell(
      launcher,
      (s: State) => s.registry.some((d) => d.id === "demo-app"),
    );
    ui.RemoveDemoAppButton.click();
    await ui.expectCell(
      launcher,
      (s: State) => !s.registry.some((d) => d.id === "demo-app"),
    );
    ui.BackToAppsLink.click();
    await ui.waitFor(() => ui.present("go-amui"));
  },
);

testUI(
  App,
  "an app for another system shows its tags and a disabled button",
  async (ui) => {
    ui.seed({ launcher: { host: "windows" } });
    await ui.waitFor(() => ui["go-nvpulse"].text === "Linux only");
    if (!ui["go-nvpulse"].disabled) throw new Error("should be disabled");
    if (ui["go-mdview"].disabled) throw new Error("mdview runs everywhere");
    const tags = (id: string) =>
      ui.document.querySelector(`[aria-label="Runs on ${id}"]`)?.textContent;
    if (tags("Linux") !== "Linux") throw new Error(`tags: ${tags("Linux")}`);
  },
);

testUI(App, "an installed app that misses a tool offers Fix", async (ui) => {
  ui.seed({
    launcher: {
      host: "linux",
      runs: {
        ayd: { ...blankRun(), commit: "a", artifact: "/x", lacks: ["yt-dlp"] },
      },
    },
  });
  await ui.waitFor(() => ui["fix-ayd"].text === "Fix");
  if (ui["go-ayd"].disabled) throw new Error("Open stays available");
});

testUI(
  App,
  '"..." menu: not-installed app offers only web items',
  async (ui) => {
    ui.MoreActionsForAmuiButton.click();
    await ui.waitFor(() => ui.present("ReadmeMenuitem"));
    for (const off of ["Open", "AppDirectory", "Reinstall", "Uninstall"]) {
      if (!ui[`${off}Menuitem`].disabled) {
        throw new Error(
          `${off} should be disabled`,
        );
      }
    }
    if (ui.ReadmeMenuitem.disabled || ui.RepositoryMenuitem.disabled) {
      throw new Error("web items should be enabled");
    }
  },
);

testUI(
  App,
  "a waiting launcher release shows its update button",
  async (ui) => {
    const nav = () => ui.document.querySelector("nav")?.textContent ?? "";
    if (nav().includes("Update launcher")) throw new Error("shown early");
    ui.seed({
      updates: {
        status: "available",
        available: {
          version: "0.3.1",
          reason: "newer version",
          notes: null,
          size: null,
          releasedAt: null,
          migrates: false,
          signed: true,
          keyFingerprint: null,
        },
      },
    });
    await ui.waitFor(() => nav().includes("Update launcher to v0.3.1"));
    ui.seed({ updates: { status: "downloading", progress: 0.5 } });
    await ui.waitFor(() => nav().includes("Updating launcher… 50%"));
  },
);

testUI(
  App,
  "missing tools show one Install button, then the step it is on",
  async (ui) => {
    const box = () => ui.document.querySelector(".missing")?.textContent ?? "";
    ui.seed({
      launcher: {
        missing: [
          { tool: "git", how: "xcode-select --install" },
          { tool: "am", how: "curl … | sh" },
        ],
      },
    });
    await ui.waitFor(() => box().includes("needs git and am."));
    if (!box().includes("xcode-select --install")) {
      throw new Error("the by-hand command is not listed");
    }
    ui.seed({ launcher: { setup: { step: "Downloading git…", error: "" } } });
    await ui.waitFor(() => box() === "Downloading git…");
    ui.seed({ launcher: { missing: [], setup: { step: "", error: "" } } });
    await ui.waitFor(() => !ui.document.querySelector(".missing"));
  },
);

testUI(
  App,
  "a setup failure stays visible with no tools left to install",
  async (ui) => {
    const box = () => ui.document.querySelector(".missing")?.textContent ?? "";
    ui.seed({
      launcher: {
        missing: [],
        setup: { step: "", error: "pkexec: not authorized" },
      },
    });
    await ui.waitFor(() => box().includes("pkexec: not authorized"));
    await ui.waitFor(() => ui.absent("InstallButton")); // nothing left to install
    ui.DismissButton.click();
    await ui.waitFor(() => !ui.document.querySelector(".missing"));
  },
);

testUI(
  App,
  "uninstall asks first; cancel keeps the app",
  async (ui) => {
    ui.seed({
      launcher: {
        runs: { amui: { ...blankRun(), commit: "a", remote: "a" } },
      },
    });
    ui.MoreActionsForAmuiButton.click();
    await ui.waitFor(() => ui.present("UninstallMenuitem"));
    if (ui.UninstallMenuitem.disabled) {
      throw new Error("uninstall should be enabled for an installed app");
    }
    ui.UninstallMenuitem.click();
    await ui.waitFor(() => ui.present("CancelButton"));
    ui.CancelButton.click();
    await ui.waitFor(() => ui.absent("CancelButton"));
    await ui.expectCell(
      launcher,
      (s: State) => s.registry.some((d) => d.id === "amui"),
    );
  },
);
