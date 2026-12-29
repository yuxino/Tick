import { spawn } from "node:child_process";
import { rmSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

function runProcess(command, args, cwd) {
  return new Promise((resolveExit, reject) => {
    const child = spawn(command, args, { cwd, stdio: "inherit" });
    child.once("error", reject);
    child.once("exit", (code, signal) => {
      resolveExit(code ?? (signal ? 1 : 0));
    });
  });
}

function resolveOutDir(cwd, extraViteArgs) {
  for (let i = 0; i < extraViteArgs.length; i += 1) {
    const arg = extraViteArgs[i];
    if (arg === "--outDir" && extraViteArgs[i + 1]) {
      return resolve(cwd, extraViteArgs[i + 1]);
    }
    if (arg.startsWith("--outDir=")) {
      const value = arg.slice("--outDir=".length);
      if (value) return resolve(cwd, value);
    }
  }
  return resolve(cwd, "dist");
}

export async function runFrontendBuild({
  cwd = process.cwd(),
  execPath = process.execPath,
  extraViteArgs = [],
  brandingArgs = [resolve(cwd, "scripts/verify-app-branding.mjs"), "Tick"],
  tscArgs = [resolve(cwd, "node_modules/typescript/bin/tsc")],
  viteArgs = [resolve(cwd, "node_modules/vite/bin/vite.js"), "build", ...extraViteArgs],
  distDir = resolveOutDir(cwd, extraViteArgs),
  runner = runProcess,
} = {}) {
  const brandingCode = await runner(execPath, brandingArgs, cwd);
  if (brandingCode !== 0) {
    rmSync(distDir, { recursive: true, force: true });
    return brandingCode;
  }

  const [tscCode, viteCode] = await Promise.all([
    runner(execPath, tscArgs, cwd),
    runner(execPath, viteArgs, cwd),
  ]);

  if (tscCode !== 0 || viteCode !== 0) {
    rmSync(distDir, { recursive: true, force: true });
    return tscCode !== 0 ? tscCode : viteCode;
  }

  return 0;
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  const code = await runFrontendBuild({ extraViteArgs: process.argv.slice(2) });
  process.exit(code);
}
