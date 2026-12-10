#!/usr/bin/env node
// Regenerates the README screenshots in docs/images from the demo winery.
//
//   cargo build -p gallonbook-cli && npm run build && npm run screenshots
//
// Needs Playwright's Chromium (`npx playwright install chromium`). The PDF
// preview also needs `pdftoppm` (poppler-utils); it is skipped without it.

import { chromium } from "@playwright/test";
import { spawn, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const root = resolve(import.meta.dirname, "..");
const out = join(root, "docs", "images");
const port = 7990;
const base = `http://127.0.0.1:${port}`;
const bin = process.env.GALLONBOOK_BIN ?? join(root, "target", "debug", process.platform === "win32" ? "gallonbook.exe" : "gallonbook");
mkdirSync(out, { recursive: true });

const server = spawn(process.execPath, [join(root, "scripts", "e2e-server.mjs"), String(port), "--demo"], { stdio: "inherit" });

async function waitUp() {
  for (let i = 0; i < 100; i++) {
    try {
      const r = await fetch(`${base}/api/health`);
      if (r.ok) return;
    } catch {
      // not up yet
    }
    await new Promise((r) => setTimeout(r, 200));
  }
  throw new Error("server did not start");
}

async function settle(page) {
  await page.waitForLoadState("networkidle");
  await page.waitForTimeout(500);
}

try {
  await waitUp();
  const browser = await chromium.launch();
  const ctx = await browser.newContext({ viewport: { width: 1366, height: 900 }, deviceScaleFactor: 2 });
  const page = await ctx.newPage();

  await page.goto(`${base}/#/`);
  await settle(page);
  await page.screenshot({ path: join(out, "cellar.png") });

  await page.goto(`${base}/#/report/2026`);
  await settle(page);
  await page.screenshot({ path: join(out, "report.png") });

  await page.locator('[data-cell="A29-a"]').click();
  await settle(page);
  await page.screenshot({ path: join(out, "drilldown.png") });

  await page.goto(`${base}/#/`);
  await settle(page);
  await page.getByTestId("log-entry").click();
  await page.waitForTimeout(300);
  await page.screenshot({ path: join(out, "log-menu.png") });
  await page.locator('[data-kind="rack"]').click();
  await settle(page);
  await page.locator('.picker [data-code="T2"]').click();
  await page.getByText("Empty the vessel").click();
  await page.getByLabel("Gallons out").fill("600");
  const dest = page.locator('label:has-text("Destination") select');
  await dest.selectOption((await dest.locator("option", { hasText: /^T1 ·/ }).getAttribute("value")) ?? "");
  await page.getByLabel("Arrived").fill("588");
  await page.getByLabel("By").fill("MR");
  await page.waitForTimeout(300);
  await page.screenshot({ path: join(out, "entry.png") });
  await page.getByRole("button", { name: "Cancel" }).click();

  await page.goto(`${base}/#/lots`);
  await settle(page);
  await page.locator('[data-lot="25CAB-B"]').click();
  await settle(page);
  await page.screenshot({ path: join(out, "lot.png") });

  await page.goto(`${base}/#/ledger`);
  await settle(page);
  await page.screenshot({ path: join(out, "ledger.png") });

  const dark = await browser.newContext({ viewport: { width: 1366, height: 900 }, deviceScaleFactor: 2, colorScheme: "dark" });
  const dp = await dark.newPage();
  await dp.goto(`${base}/#/`);
  await settle(dp);
  await dp.screenshot({ path: join(out, "cellar-dark.png") });

  // A phone-sized view for the "works on the cellar floor" story.
  const phone = await browser.newContext({ viewport: { width: 390, height: 844 }, deviceScaleFactor: 2, isMobile: true, hasTouch: true });
  const pp = await phone.newPage();
  await pp.goto(`${base}/#/`);
  await settle(pp);
  await pp.screenshot({ path: join(out, "phone.png") });

  await browser.close();

  // PDF worksheet preview.
  const tmp = mkdtempSync(join(tmpdir(), "gallonbook-shots-"));
  const pdf = join(tmp, "report.pdf");
  const r = await fetch(`${base}/api/report.pdf?period=2026`);
  const { writeFileSync } = await import("node:fs");
  writeFileSync(pdf, Buffer.from(await r.arrayBuffer()));
  const pp2 = spawnSync("pdftoppm", ["-r", "110", "-png", "-f", "1", "-l", "1", pdf, join(out, "pdf-page")], { stdio: "inherit" });
  if (pp2.status === 0) {
    spawnSync(process.platform === "win32" ? "move" : "mv", [join(out, "pdf-page-1.png"), join(out, "pdf.png")], { shell: true });
  } else {
    console.warn("pdftoppm not found; skipped docs/images/pdf.png");
  }
  rmSync(tmp, { recursive: true, force: true });
  void bin;
  console.log(`Screenshots written to ${out}`);
} finally {
  server.kill();
}
