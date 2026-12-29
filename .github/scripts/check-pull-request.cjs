// PR builds run the frontend build once, in Tauri's platform-specific hook.
const assert = require("node:assert/strict");
const { execSync } = require("node:child_process");
const { readFileSync } = require("node:fs");
const read = (file) => JSON.parse(readFileSync(file, "utf8"));

assert.equal(process.env.GITHUB_EVENT_NAME, "pull_request");
assert.ok(["darwin", "win32"].includes(process.platform));
const { scripts } = read("package.json");
const checks = [
  "npm run version:verify",
  "cargo fmt --manifest-path src-tauri/Cargo.toml -- --check",
  "cargo clippy --manifest-path src-tauri/Cargo.toml --locked -- -D warnings",
  "cargo test --manifest-path src-tauri/Cargo.toml --locked",
  "npm run test:path-privacy",
  "npm run test:updater",
  "npm run test:resources",
].join(" && ");

// Fail closed if a future change moves checks or changes the bundler hook.
assert.equal(scripts.check, checks + " && npm run build");
assert.ok(!scripts.precheck && !scripts.postcheck);
assert.equal(scripts.build, "node scripts/build-frontend.mjs");
const buildScript = readFileSync("scripts/build-frontend.mjs", "utf8");
assert.ok(buildScript.includes("scripts/verify-app-branding.mjs"));
assert.ok(buildScript.includes("node_modules/typescript/bin/tsc"));
assert.ok(buildScript.includes("node_modules/vite/bin/vite.js"));
const windows = process.platform === "win32";
const base = read("src-tauri/tauri.conf.json");
const platform = read(windows ? "src-tauri/tauri.windows.conf.json" : "src-tauri/tauri.macos.conf.json");
assert.ok(!("build" in platform) || platform.build != null);
const build = { ...base.build, ...platform.build };
assert.equal(build.beforeBuildCommand, windows
  ? "node src-tauri/installer-theme/build.mjs && npm run build"
  : "npm run build");
execSync(checks, { stdio: "inherit" });
