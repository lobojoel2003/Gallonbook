#!/usr/bin/env node
// One version for everything. The workspace Cargo.toml is the source of
// truth; package.json and package-lock.json follow it, and tauri.conf.json
// inherits it from the desktop crate.
//
//   node scripts/version.mjs check [vX.Y.Z]   fail if versions disagree (or differ from the tag)
//   node scripts/version.mjs set X.Y.Z        bump every manifest and the lockfiles
//   node scripts/version.mjs get              print the version

import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

const root = resolve(import.meta.dirname, "..");
const read = (f) => readFileSync(join(root, f), "utf8");
const write = (f, s) => writeFileSync(join(root, f), s);
const SEMVER = /^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/;

function cargoVersion() {
  const toml = read("Cargo.toml");
  const section = toml.split("[workspace.package]")[1] ?? "";
  const m = section.match(/^version\s*=\s*"([^"]+)"/m);
  if (!m) throw new Error("no version in [workspace.package]");
  return m[1];
}

function versions() {
  const toml = read("Cargo.toml");
  const out = { "Cargo.toml [workspace.package]": cargoVersion() };
  for (const m of toml.matchAll(/^(gallonbook-[a-z-]+)\s*=\s*\{[^}]*version\s*=\s*"([^"]+)"/gm)) {
    out[`Cargo.toml [workspace.dependencies] ${m[1]}`] = m[2];
  }
  const pkg = JSON.parse(read("package.json"));
  out["package.json"] = pkg.version;
  const lock = JSON.parse(read("package-lock.json"));
  out["package-lock.json"] = lock.version;
  out['package-lock.json packages[""]'] = lock.packages?.[""]?.version;
  const tauri = JSON.parse(read("src-tauri/tauri.conf.json"));
  if (tauri.version) out["src-tauri/tauri.conf.json"] = tauri.version;
  for (const m of read("Cargo.lock").matchAll(/name = "(gallonbook-[a-z-]+)"\nversion = "([^"]+)"/g)) {
    out[`Cargo.lock ${m[1]}`] = m[2];
  }
  return out;
}

const [cmd, arg] = process.argv.slice(2);

if (cmd === "get") {
  console.log(cargoVersion());
} else if (cmd === "check") {
  const v = versions();
  const want = arg ? arg.replace(/^v/, "") : v["Cargo.toml [workspace.package]"];
  let ok = SEMVER.test(want);
  if (!ok) console.error(`"${want}" is not a semantic version`);
  for (const [where, got] of Object.entries(v)) {
    const good = got === want;
    ok &&= good;
    console.log(`${good ? "ok  " : "FAIL"} ${where}: ${got}`);
  }
  if (!ok) {
    console.error(`\nVersions must all be ${want}. Run: node scripts/version.mjs set ${want}`);
    process.exit(1);
  }
  console.log(`\nAll manifests are at ${want}.`);
} else if (cmd === "set") {
  if (!arg || !SEMVER.test(arg)) {
    console.error("usage: node scripts/version.mjs set X.Y.Z");
    process.exit(2);
  }
  let toml = read("Cargo.toml");
  toml = toml.replace(/(\[workspace\.package\][\s\S]*?^version\s*=\s*")[^"]+(")/m, `$1${arg}$2`);
  toml = toml.replace(/^(gallonbook-[a-z-]+\s*=\s*\{[^}]*version\s*=\s*")[^"]+(")/gm, `$1${arg}$2`);
  write("Cargo.toml", toml);
  const pkg = JSON.parse(read("package.json"));
  pkg.version = arg;
  write("package.json", `${JSON.stringify(pkg, null, 2)}\n`);
  const lock = JSON.parse(read("package-lock.json"));
  lock.version = arg;
  if (lock.packages?.[""]) lock.packages[""].version = arg;
  write("package-lock.json", `${JSON.stringify(lock, null, 2)}\n`);
  try {
    execFileSync("cargo", ["update", "--workspace", "--offline"], { cwd: root, stdio: "inherit" });
  } catch {
    execFileSync("cargo", ["update", "--workspace"], { cwd: root, stdio: "inherit" });
  }
  console.log(`Set version ${arg}. Add a "## [${arg}]" section to CHANGELOG.md, commit, then tag v${arg}.`);
} else {
  console.error("usage: node scripts/version.mjs check [vX.Y.Z] | set X.Y.Z | get");
  process.exit(2);
}
