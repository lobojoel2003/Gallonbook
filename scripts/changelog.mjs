#!/usr/bin/env node
// Prints the CHANGELOG.md section for a version, for the GitHub release body.
//
//   node scripts/changelog.mjs 0.1.0 > notes.md

import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";

const version = (process.argv[2] ?? "").replace(/^v/, "");
if (!version) {
  console.error("usage: node scripts/changelog.mjs X.Y.Z");
  process.exit(2);
}
const text = readFileSync(join(resolve(import.meta.dirname, ".."), "CHANGELOG.md"), "utf8");
const lines = text.split("\n");
const start = lines.findIndex((l) => l.startsWith(`## [${version}]`));
if (start < 0) {
  console.error(`CHANGELOG.md has no "## [${version}]" section`);
  process.exit(1);
}
let end = lines.findIndex((l, i) => i > start && l.startsWith("## ["));
if (end < 0) end = lines.length;
const body = lines
  .slice(start + 1, end)
  .filter((l) => !/^\[[^\]]+\]:\s/.test(l))
  .join("\n")
  .trim();
console.log(body);
