#!/usr/bin/env node
// Starts `gallonbook serve` on a throwaway book for the Playwright tests and
// the README screenshots.
//
//   node scripts/e2e-server.mjs <port> [--demo]
//
// GALLONBOOK_BIN overrides the CLI binary (default: target/debug/gallonbook).

import { spawn, spawnSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const port = process.argv[2] ?? "7979";
const demo = process.argv.includes("--demo");
const root = resolve(import.meta.dirname, "..");
const bin = process.env.GALLONBOOK_BIN ?? join(root, "target", "debug", process.platform === "win32" ? "gallonbook.exe" : "gallonbook");
const dir = mkdtempSync(join(tmpdir(), "gallonbook-e2e-"));
const book = join(dir, "book.gallonbook");

if (demo) {
  const r = spawnSync(bin, ["--book", book, "demo"], { stdio: "inherit" });
  if (r.status !== 0) process.exit(r.status ?? 1);
}

const server = spawn(bin, ["--book", book, "serve", "--listen", `127.0.0.1:${port}`, "--ui", join(root, "dist")], {
  stdio: "inherit",
});

const stop = () => {
  server.kill();
  rmSync(dir, { recursive: true, force: true });
};
process.on("SIGINT", stop);
process.on("SIGTERM", stop);
server.on("exit", (code) => {
  rmSync(dir, { recursive: true, force: true });
  process.exit(code ?? 0);
});
