import { assertEquals } from "@std/assert";
import {
  PACKAGE_MANAGERS,
  planSetup,
  sudoLine,
  toolsFor,
} from "../src/setup.ts";

Deno.test("setup plans only what is missing, git before aio", () => {
  assertEquals(planSetup("linux", []), []);
  assertEquals(planSetup("linux", ["curl"]), ["packages"]);
  assertEquals(planSetup("linux", ["git", "am"]), ["packages", "aio"]);
  assertEquals(planSetup("darwin", ["git", "am"]), ["git", "aio"]);
  assertEquals(planSetup("windows", ["git"]), ["git"]);
  assertEquals(planSetup("windows", ["deno"]), ["aio"]);
  assertEquals(toolsFor("linux").includes("curl"), true);
  assertEquals(toolsFor("windows").includes("curl"), false); // Windows ships curl.exe
});

Deno.test("the by-hand Linux line is the setup commands under sudo", () => {
  assertEquals(
    sudoLine(PACKAGE_MANAGERS["apt-get"]!),
    "sudo apt-get update && sudo apt-get install -y git curl unzip",
  );
});
