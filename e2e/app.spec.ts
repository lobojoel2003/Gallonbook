import { expect, test, type Page } from "@playwright/test";

const DEMO = "http://127.0.0.1:7979";
const EMPTY = "http://127.0.0.1:7980";

// The demo winery is generated relative to today (see demo_year in
// crates/gallonbook-core/src/demo.rs): its current harvest is this year once
// December 5 has passed, otherwise last year.
const now = new Date();
const YEAR = now.getMonth() === 11 && now.getDate() >= 5 ? now.getFullYear() : now.getFullYear() - 1;
const PREV = String((YEAR - 1) % 100).padStart(2, "0");
const CAB = `${PREV}CAB-B`;

function trackErrors(page: Page): string[] {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(String(e)));
  page.on("console", (m) => {
    if (m.type() === "error") errors.push(m.text());
  });
  return errors;
}

test.describe.configure({ mode: "serial" });

test("cellar shows inventory, vessels and the next report", async ({ page }) => {
  const errors = trackErrors(page);
  await page.goto(`${DEMO}/#/`);
  await expect(page.getByRole("heading", { name: "Juniper Ridge Cellars (demo)" })).toBeVisible();
  await expect(page.getByText("Wine on hand")).toBeVisible();
  await expect(page.locator('[data-vessel="T2"]')).toContainText("26CS");
  await expect(page.getByText("Next report")).toBeVisible();
  expect(errors).toEqual([]);
});

test("logging a gauge posts the loss the same day and can be voided", async ({ page }) => {
  await page.goto(`${DEMO}/#/`);
  await page.getByTestId("log-entry").click();
  await page.locator('[data-kind="gauge"]').click();
  await page.locator('.picker [data-code="T3"]').click();
  await page.getByLabel("Measured volume").fill("197");
  await expect(page.locator(".preview")).toContainText("A29");
  await page.getByRole("button", { name: "Save entry" }).click();
  const toast = page.locator(".toast").first();
  await expect(toast).toContainText("Gauge / dip saved");
  await expect(toast).toContainText("loss 3.0 gal");

  await toast.getByRole("link", { name: "View entry" }).click();
  const drawer = page.getByRole("dialog");
  await expect(drawer).toContainText("Ledger postings");
  await expect(drawer).toContainText("Losses (other than inventory)");
  await drawer.getByText("Void this entry").click();
  await drawer.getByLabel("Reason").fill("e2e test");
  await drawer.getByRole("button", { name: "Void entry" }).click();
  await expect(page.locator(".toast", { hasText: "Entry voided" })).toBeVisible();
});

test("racking with lees shows the loss before saving", async ({ page }) => {
  await page.goto(`${DEMO}/#/`);
  await page.getByTestId("log-entry").click();
  await page.locator('[data-kind="rack"]').click();
  await page.locator('.picker [data-code="T4"]').click();
  const dest = page.locator('label:has-text("Destination") select');
  const t1 = await dest.locator("option", { hasText: /^T1 ·/ }).getAttribute("value");
  await dest.selectOption(t1!);
  await page.getByLabel("Arrived").fill("450");
  await expect(page.locator(".preview")).toContainText("Loss (line A29)");
  await expect(page.locator(".preview")).toContainText("12.0 gal");
  await page.getByRole("button", { name: "Cancel" }).click();
});

test("every report number opens the entries behind it", async ({ page }) => {
  await page.goto(`${DEMO}/#/report/${YEAR}`);
  await expect(page.getByText("Balanced: line 12 equals line 32")).toBeVisible();
  await expect(page.locator('[data-cell="A12-a"]')).toHaveText("11,300");
  await page.locator('[data-cell="A14-a"]').click();
  const drawer = page.getByRole("dialog");
  await expect(drawer).toContainText("Line A14 · Removed taxpaid");
  await expect(drawer).toContainText("50 gal from T3");
  await expect(drawer.locator(".src")).toHaveCount(1);
  await drawer.getByRole("button", { name: "Close" }).click();
  await page.locator('[data-cell="A4-b"]').click();
  await expect(page.getByRole("dialog")).toContainText("Addition of wine spirits");
});

test("the PDF worksheet downloads", async ({ page }) => {
  await page.goto(`${DEMO}/#/report/${YEAR}`);
  const download = page.waitForEvent("download");
  await page.getByRole("button", { name: "PDF worksheet" }).click();
  const d = await download;
  expect(d.suggestedFilename()).toBe(`5120-17-juniper-ridge-cellars-demo-${YEAR}.pdf`);
});

test("lot history traces a bottling to vineyard blocks and checks the label", async ({ page }) => {
  await page.goto(`${DEMO}/#/lots`);
  await page.locator(`[data-lot="${CAB}"]`).click();
  await expect(page.getByRole("heading", { name: `Lot ${CAB}` })).toBeVisible();
  await expect(page.getByText("HR-3 · Merlot").first()).toBeVisible();
  await expect(page.locator(".rule.pass")).toHaveCount(3);
  await expect(page.locator(".rule.pass").first()).toContainText("Cabernet Sauvignon");
});

test("vineyard block trace lists every lot containing the block", async ({ page }) => {
  await page.goto(`${DEMO}/#/setup/blocks`);
  await page.getByRole("row", { name: /HR-3/ }).getByRole("button", { name: "Trace" }).click();
  const drawer = page.getByRole("dialog");
  await expect(drawer).toContainText(CAB);
  await expect(drawer).toContainText(`${PREV}ME`);
});

test("a new winery starts from the welcome screen", async ({ page }) => {
  const errors = trackErrors(page);
  await page.goto(`${EMPTY}/#/`);
  await expect(page.getByRole("heading", { name: "Gallonbook" })).toBeVisible();
  await page.getByLabel("Bonded winery name").fill("Test Ridge Winery");
  await page.getByLabel("TTB registry number").fill("BW-OR-12345");
  await page.getByRole("button", { name: "Create book" }).click();
  await expect(page.getByRole("link", { name: "Vessels" })).toBeVisible();
  await page.getByRole("button", { name: "Add vessel" }).click();
  await page.getByLabel("Code").fill("T1");
  await page.getByLabel("Capacity").fill("1500");
  await page.getByRole("button", { name: "Save vessel" }).click();
  await expect(page.getByRole("cell", { name: "T1", exact: true })).toBeVisible();
  expect(errors).toEqual([]);
});
