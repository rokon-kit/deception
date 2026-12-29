import { defineConfig, devices } from "@playwright/test";

const url = "http://127.0.0.1:1421";

export default defineConfig({
  testDir: "e2e",
  fullyParallel: true,
  timeout: 20_000,
  forbidOnly: Boolean(process.env.CI),
  reporter: process.env.CI ? [["github"], ["html", { open: "never" }]] : "list",
  use: { baseURL: url, trace: "retain-on-failure", ...devices["Desktop Chrome"], viewport: { width: 1360, height: 860 } },
  projects: [
    { name: "smoke", testMatch: "*.spec.ts" },
    { name: "screenshots", testMatch: "screenshots.ts" },
  ],
  // A prebuilt demo: the dev server bundles on demand, which stalls parallel tests.
  webServer: { command: "npm run preview:mock", url, reuseExistingServer: !process.env.CI },
});
