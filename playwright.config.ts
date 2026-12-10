import { defineConfig, devices } from "@playwright/test";

// End-to-end tests drive the real UI against a real `gallonbook serve` (the
// same JSON API the desktop app uses over IPC). Build first:
//   cargo build -p gallonbook-cli && npm run build
export default defineConfig({
  testDir: "e2e",
  timeout: 30_000,
  fullyParallel: false,
  workers: 1,
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 1 : 0,
  reporter: process.env.CI ? [["github"], ["list"]] : "list",
  use: {
    trace: "off",
    screenshot: "only-on-failure",
  },
  projects: [
    { name: "tablet", use: { ...devices["Desktop Chrome"], viewport: { width: 1366, height: 1024 } } },
  ],
  webServer: [
    {
      command: "node scripts/e2e-server.mjs 7979 --demo",
      url: "http://127.0.0.1:7979/api/health",
      reuseExistingServer: false,
      timeout: 60_000,
    },
    {
      command: "node scripts/e2e-server.mjs 7980",
      url: "http://127.0.0.1:7980/api/health",
      reuseExistingServer: false,
      timeout: 60_000,
    },
  ],
});
