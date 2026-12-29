import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it } from "vitest";
import type { Preflight } from "@/bindings/Preflight";
import { engagement, scopes } from "@/mock/data";
import { NewEngagement } from "@/pages/NewEngagement";
import { renderWithBackend } from "@/test/render";

const preflight = (passed: boolean): Preflight => ({
  ready: passed,
  checks: [{ label: "Enforced scope matches the approved scope", passed, detail: "The stack allows 10.0.0.9." }],
  decepticon_engagement: "demo",
  active_profile: "eco",
});
const backend = {
  list_scopes: scopes,
  get_settings: { default_model_profile: "eco", default_scan_mode: "quick" },
  preflight: preflight(true),
  create_engagement: engagement({ id: "new", status: "planning" }),
};

async function chooseScope(name: string) {
  await userEvent.click(await screen.findByRole("combobox", { name: "Approved scope" }));
  await userEvent.click(screen.getByRole("option", { name }));
}

it("offers only active approved scopes and no way to type a target", async () => {
  renderWithBackend(<NewEngagement />, backend);
  await userEvent.click(await screen.findByRole("combobox", { name: "Approved scope" }));
  const names = within(screen.getByRole("listbox")).getAllByRole("option").map((option) => option.textContent);
  expect(names).toHaveLength(3);
  expect(names.join()).not.toContain("Old intranet");
  await userEvent.keyboard("{Escape}");
  expect(screen.getAllByRole("textbox")).toEqual([screen.getByLabelText("Goal")]);
});

it("sends the scope id, never a target", async () => {
  const calls = renderWithBackend(<NewEngagement />, backend);
  await chooseScope("Billing staging");
  await userEvent.type(screen.getByLabelText("Goal"), "Check the login");
  await userEvent.click(screen.getByRole("button", { name: "Create plan" }));
  expect(calls).toHaveBeenCalledWith("create_engagement", {
    input: { scope_id: "scope-billing", goal: "Check the login", model_profile: "eco", scan_mode: "quick" },
  });
  expect(await screen.findByText("Another page")).toBeInTheDocument();
});

it("cannot continue while a safety check fails", async () => {
  renderWithBackend(<NewEngagement />, { ...backend, preflight: preflight(false) });
  await chooseScope("Billing staging");
  await userEvent.type(screen.getByLabelText("Goal"), "Check the login");
  expect(await screen.findByText("The stack allows 10.0.0.9.")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Create plan" })).toBeDisabled();
  expect(screen.getByText("Fix the failed safety check to continue.")).toBeInTheDocument();
});

it("points to Settings when nothing is approved", async () => {
  renderWithBackend(<NewEngagement />, { ...backend, list_scopes: scopes.filter((scope) => !scope.active) });
  expect(await screen.findByRole("link", { name: "Open Settings" })).toBeInTheDocument();
  expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
});
