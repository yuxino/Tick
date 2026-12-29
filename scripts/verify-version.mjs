import { lstat, readdir, readFile } from "node:fs/promises";

const [packageJson, rootFiles, tauriConfig, cargoToml, cargoLock] = await Promise.all([
  readJson("package.json"),
  readdir(new URL("../", import.meta.url)),
  readJson("src-tauri/tauri.conf.json"),
  readText("src-tauri/Cargo.toml"),
  readText("src-tauri/Cargo.lock"),
]);

// pnpm locks dependencies, not the application's own release version.
const locks = rootFiles.filter((name) =>
  ["pnpm-lock.yaml", "package-lock.json", "npm-shrinkwrap.json", "yarn.lock"].includes(name),
);
if (locks.length !== 1 || locks[0] !== "pnpm-lock.yaml") {
  throw new Error("Tick requires pnpm-lock.yaml as its only root lockfile.");
}
const lock = await lstat(new URL("../pnpm-lock.yaml", import.meta.url));
if (!lock.isFile() || lock.size === 0) {
  throw new Error("Tick requires a non-empty pnpm-lock.yaml file.");
}
if (!/^pnpm@\d+\.\d+\.\d+\+sha512\.[0-9a-f]{128}$/.test(packageJson.packageManager)) {
  throw new Error("Pin pnpm with its exact version and SHA-512 in package.json.");
}

const cargoPackageVersion = cargoToml.match(
  /^\[package\][\s\S]*?^version\s*=\s*"([^"]+)"/m,
)?.[1];
const cargoLockVersion = cargoLock.match(
  /^\[\[package\]\]\s*\nname\s*=\s*"tick"\s*\nversion\s*=\s*"([^"]+)"/m,
)?.[1];
const expected = packageJson.version;
const versions = new Map([
  ["package.json", expected],
  ["src-tauri/tauri.conf.json", tauriConfig.version],
  ["src-tauri/Cargo.toml", cargoPackageVersion],
  ["src-tauri/Cargo.lock", cargoLockVersion],
]);

const mismatches = [...versions].filter(([, version]) => version !== expected);
if (!expected || mismatches.length > 0) {
  const details = mismatches
    .map(([source, version]) => `${source}: ${version ?? "missing"}`)
    .join("\n");
  throw new Error(`Tick version sources must all match package.json (${expected ?? "missing"}).\n${details}`);
}

const refName = process.env.GITHUB_REF_NAME;
const isTag =
  process.env.GITHUB_REF_TYPE === "tag" || process.env.GITHUB_REF?.startsWith("refs/tags/");
if (isTag && refName !== `v${expected}`) {
  throw new Error(`Release tag ${refName ?? "missing"} does not match Tick v${expected}.`);
}

console.log(`Tick version verified: ${expected}${isTag ? ` (${refName})` : ""}`);

async function readJson(path) {
  return JSON.parse(await readText(path));
}

async function readText(path) {
  return readFile(new URL(`../${path}`, import.meta.url), "utf8");
}
