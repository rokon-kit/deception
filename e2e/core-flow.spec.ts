import { type Page, expect, test } from "@playwright/test";

async function choose(page: Page, label: string, option: string) {
  await page.getByRole("combobox", { name: label }).click();
  await page.getByRole("option", { name: option }).click();
}

async function createPlan(page: Page) {
  await page.goto("/#/new");
  await choose(page, "Approved scope", "Billing staging");
  await page.getByLabel("Goal").fill("Check who can read invoices.");
  await page.getByRole("button", { name: "Create plan" }).click();
  await expect(page.getByRole("heading", { name: "Nothing has run yet" })).toBeVisible();
}

test("scope, plan review, execution, findings and report", async ({ page }) => {
  await createPlan(page);

  const gate = page.getByRole("region", { name: "Authorize this test" });
  await expect(gate).toContainText("billing.staging.example.com");
  const approve = gate.getByRole("button", { name: "Approve and start testing" });
  await expect(approve).toBeDisabled();
  await gate.getByRole("checkbox").click();
  await approve.click();

  await expect(page.getByRole("log")).toContainText("Starting with recon");
  await expect(page.getByText("Working", { exact: false }).first()).toBeVisible();
  await expect(page.locator("[data-status=completed]")).toBeVisible({ timeout: 20_000 });

  await page.getByRole("link", { name: /See all 2/ }).click();
  await expect(page.getByRole("list", { name: "Findings" }).getByRole("button")).toHaveCount(2);
  await page.getByRole("link", { name: "Reports" }).click();
  await expect(page.getByRole("article", { name: "Report preview" })).toContainText("2 findings were recorded.");

  await page.getByRole("link", { name: "Settings" }).click();
  await page.getByRole("tab", { name: "Audit log" }).click();
  for (const event of ["Created an engagement", "Approved plan revision 1", "Started execution", "Completed the engagement"]) {
    await expect(page.getByText(event)).toBeVisible();
  }
});

test("a new plan revision has to be confirmed again", async ({ page }) => {
  await createPlan(page);
  await page.getByRole("checkbox", { name: /I read this plan/ }).click();
  await page.getByLabel("Want something changed?").fill("Leave out password guessing");
  await page.getByRole("button", { name: "Request changes" }).click();
  await expect(page.getByText("Revision 2")).toBeVisible();
  await expect(page.getByRole("checkbox", { name: /I read this plan/ })).not.toBeChecked();
  await expect(page.getByRole("button", { name: "Approve and start testing" })).toBeDisabled();
});

test("a rejected plan runs nothing", async ({ page }) => {
  await createPlan(page);
  await page.getByRole("button", { name: "Reject plan" }).click();
  await page.getByRole("alertdialog").getByRole("button", { name: "Reject plan" }).click();
  await expect(page.locator("[data-status=rejected]")).toBeVisible();
  await expect(page.getByRole("button", { name: "Resume" })).toHaveCount(0);
});

test("targets can only be entered in Settings", async ({ page }) => {
  await page.goto("/?empty#/new");
  await expect(page.getByText("No active approved scopes")).toBeVisible();
  await page.getByRole("link", { name: "Open Settings" }).click();

  await page.getByRole("button", { name: "Add scope" }).click();
  await page.getByLabel("Name").fill("Test bench");
  await page.getByLabel("Target").fill("10.1.2.3");
  await choose(page, "Environment", "Lab");
  await page.getByRole("textbox", { name: "Authorization" }).fill("Ticket SEC-7, approved by the owner");
  await page.getByRole("dialog").getByRole("button", { name: "Add scope" }).click();
  await expect(page.getByRole("cell", { name: "10.1.2.3" })).toBeVisible();

  await page.getByRole("link", { name: "New Engagement" }).click();
  // The goal is the only text box on the page.
  await expect(page.getByRole("textbox")).toHaveCount(1);
  await choose(page, "Approved scope", "Test bench");
  await page.getByLabel("Goal").fill("Also scan 10.9.9.9");
  await page.getByRole("button", { name: "Create plan" }).click();
  await expect(page.getByRole("alert")).toContainText("10.9.9.9");
});

test("a stack that does not match the scope blocks planning", async ({ page }) => {
  await page.goto("/#/new");
  await choose(page, "Approved scope", "Customer portal");
  await page.getByLabel("Goal").fill("Check the sign-in page.");
  await expect(page.getByText("rules of engagement allow 10.20.0.0/24")).toBeVisible();
  await expect(page.getByRole("button", { name: "Create plan" })).toBeDisabled();
});
