import assert from "node:assert/strict";
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { runFrontendBuild } from "./build-frontend.mjs";

async function withTempDist(fn) {
  const dir = mkdtempSync(join(tmpdir(), "tick-build-frontend-"));
  const distDir = join(dir, "dist");
  try {
    return await fn(dir, distDir);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

test("runs branding verification first, then tsc and vite in parallel", async () => {
  await withTempDist(async (cwd, distDir) => {
    const events = [];
    const code = await runFrontendBuild({
      cwd,
      distDir,
      runner: async (_cmd, args) => {
        const label = args[0].includes("branding") ? "branding" : args[0].includes("tsc") ? "tsc" : "vite";
        events.push(`start:${label}`);
        if (label === "vite") {
          mkdirSync(distDir, { recursive: true });
          writeFileSync(join(distDir, "index.html"), "<html></html>");
        }
        await new Promise((resolve) => setTimeout(resolve, 10));
        events.push(`end:${label}`);
        return 0;
      },
    });
    assert.equal(code, 0);
    assert.equal(events[0], "start:branding");
    assert.equal(events[1], "end:branding");
    assert.deepEqual(new Set(events.slice(2, 4)), new Set(["start:tsc", "start:vite"]));
    assert.equal(existsSync(join(distDir, "index.html")), true);
  });
});

test("cleans dist and fails non-zero when tsc fails even if vite produced dist", async () => {
  await withTempDist(async (cwd, distDir) => {
    const code = await runFrontendBuild({
      cwd,
      distDir,
      runner: async (_cmd, args) => {
        if (args[0].includes("vite")) {
          mkdirSync(distDir, { recursive: true });
          writeFileSync(join(distDir, "index.html"), "<html></html>");
          return 0;
        }
        if (args[0].includes("tsc")) return 2;
        return 0;
      },
    });
    assert.equal(code, 2);
    assert.equal(existsSync(distDir), false);
  });
});

test("stops immediately when branding verification fails without spawning tsc or vite", async () => {
  await withTempDist(async (cwd, distDir) => {
    const calls = [];
    const code = await runFrontendBuild({
      cwd,
      distDir,
      runner: async (_cmd, args) => {
        calls.push(args[0]);
        return 1;
      },
    });
    assert.equal(code, 1);
    assert.equal(calls.length, 1);
  });
});

test("forwards extra CLI args to vite and cleans custom --outDir on failure", async () => {
  await withTempDist(async (cwd) => {
    const customDist = join(cwd, "custom-out");
    let seenViteArgs = null;
    const code = await runFrontendBuild({
      cwd,
      extraViteArgs: ["--mode", "staging", "--outDir", "custom-out"],
      runner: async (_cmd, args) => {
        if (args[0].includes("vite")) {
          seenViteArgs = args.slice(1);
          mkdirSync(customDist, { recursive: true });
          writeFileSync(join(customDist, "index.html"), "<html></html>");
          return 0;
        }
        if (args[0].includes("tsc")) return 2;
        return 0;
      },
    });
    assert.equal(code, 2);
    assert.deepEqual(seenViteArgs, ["build", "--mode", "staging", "--outDir", "custom-out"]);
    assert.equal(existsSync(customDist), false);
  });
});
