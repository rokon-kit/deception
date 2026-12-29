/** Writes the README images from demo mode: `npm run screenshots`. */
import { type Page, test } from "@playwright/test";

const shot = (page: Page, name: string) => page.screenshot({ path: `docs/screenshots/${name}.png`, animations: "disabled" });

test("engagement flow", async ({ page }) => {
  await page.goto("/#/new");
  await page.getByRole("combobox", { name: "Approved scope" }).click();
  await page.getByRole("option", { name: "Billing staging" }).click();
  await page.getByLabel("Goal").fill("Find out whether someone without an account can read other customers' invoices.");
  await page.getByText("Model profile is active").waitFor();
  await shot(page, "new-engagement");
  await page.getByRole("button", { name: "Create plan" }).click();
  await page.getByRole("heading", { name: "Nothing has run yet" }).waitFor();
  await page.waitForTimeout(500);
  await shot(page, "plan-review");
  await page.getByRole("checkbox", { name: /I read this plan/ }).click();
  await page.getByRole("button", { name: "Approve and start testing" }).click();
  await page.getByText("Checking password reset").waitFor();
  await page.waitForTimeout(500);
  await shot(page, "live-monitoring");
});

test("overview pages", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("heading", { name: "New findings per day" }).waitFor();
  await page.waitForTimeout(500);
  await shot(page, "dashboard");
  await page.goto("/#/findings");
  await page.getByRole("heading", { name: /Invoices of other customers/ }).waitFor();
  await shot(page, "findings");
  await page.goto("/#/findings?engagement=past-lab");
  await page.getByRole("tab", { name: "Graph" }).click();
  await page.getByText("Select a node").waitFor();
  await page.waitForTimeout(3500);
  await shot(page, "attack-graph");
  await page.goto("/#/reports");
  await page.getByRole("article", { name: "Report preview" }).waitFor();
  await shot(page, "report");
  await page.goto("/#/settings");
  await page.getByRole("cell", { name: "10.20.0.0/24" }).waitFor();
  await shot(page, "approved-scopes");
});

test("first run", async ({ page }) => {
  await page.goto("/?empty#/");
  await page.getByRole("heading", { name: "Approve a target" }).waitFor();
  await page.waitForTimeout(500);
  await shot(page, "first-run");
});

test("dark theme", async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem("theme", "dark"));
  await page.goto("/");
  await page.getByRole("heading", { name: "New findings per day" }).waitFor();
  await page.waitForTimeout(500);
  await shot(page, "dashboard-dark");
});
