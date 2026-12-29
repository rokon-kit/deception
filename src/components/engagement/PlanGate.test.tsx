import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it } from "vitest";
import type { Plan } from "@/bindings/Plan";
import { EngagementView } from "@/components/engagement/EngagementView";
import { PlanGate } from "@/components/engagement/PlanGate";
import { PlanView } from "@/components/engagement/PlanView";
import { engagement, planContent } from "@/mock/data";
import { renderWithBackend } from "@/test/render";

const target = "billing.staging.example.com";
const subject = engagement({ id: "e1", status: "plan_ready" });
const plan: Plan = { id: "p1", revision: 1, digest: "a".repeat(64), content: planContent(target, 1), created_at: "2026-12-01T10:00:00Z" };

const approveButton = () => screen.getByRole("button", { name: "Approve and start testing" });
const checkbox = () => screen.getByRole("checkbox", { name: /I read this plan/ });

it("starts nothing until the plan is confirmed", async () => {
  const calls = renderWithBackend(<PlanGate engagement={subject} plan={plan} />, { approve_and_execute: subject });
  expect(screen.getByTestId("gate-target")).toHaveTextContent(target);
  expect(approveButton()).toBeDisabled();
  await userEvent.click(approveButton());
  expect(calls).not.toHaveBeenCalled();

  await userEvent.click(checkbox());
  await userEvent.click(approveButton());
  expect(calls).toHaveBeenCalledWith("approve_and_execute", { id: "e1", planDigest: plan.digest, acknowledged: true });
});

it("withdrawing the confirmation disables the button again", async () => {
  renderWithBackend(<PlanGate engagement={subject} plan={plan} />, {});
  await userEvent.click(checkbox());
  expect(approveButton()).toBeEnabled();
  await userEvent.click(checkbox());
  expect(approveButton()).toBeDisabled();
});

it("shows why the backend refused", async () => {
  const refuse = () => {
    throw Object.assign(new Error("The plan files changed on disk."), { kind: "blocked" });
  };
  renderWithBackend(<PlanGate engagement={subject} plan={plan} />, { approve_and_execute: refuse });
  await userEvent.click(checkbox());
  await userEvent.click(approveButton());
  expect(await screen.findByRole("alert")).toHaveTextContent("Blocked by a safety checkThe plan files changed on disk.");
});

it("a new revision clears the confirmation", async () => {
  let current = plan;
  renderWithBackend(<EngagementView id="e1" />, {
    get_engagement: () => ({ engagement: subject, plan: current, approval: null }),
    request_plan_changes: () => {
      current = { ...plan, id: "p2", revision: 2, digest: "b".repeat(64) };
      return null;
    },
  });
  await userEvent.click(await screen.findByRole("checkbox", { name: /I read this plan/ }));
  await userEvent.type(screen.getByLabelText("Want something changed?"), "Slower please");
  await userEvent.click(screen.getByRole("button", { name: "Request changes" }));
  await screen.findByText(/Revision 2/);
  expect(checkbox()).not.toBeChecked();
  expect(approveButton()).toBeDisabled();
});

it("warns about production systems", () => {
  renderWithBackend(<PlanGate engagement={{ ...subject, environment: "production" }} plan={plan} />, {});
  expect(screen.getByText(/This is a production system/)).toBeInTheDocument();
});

it("shows the summary, the enforced scope and unvalidated documents", async () => {
  const content = { ...plan.content, published: false, documents: [...plan.content.documents, { name: "extra.json", content: { a: [{ b: null }] }, from_this_run: true }] };
  render(<PlanView plan={{ ...plan, content }} />);
  expect(screen.getByText(/the way an outsider without an account would/)).toBeInTheDocument();
  expect(screen.getByText("status.example.com", { selector: "li" })).toBeInTheDocument();
  expect(screen.getByText(/has not validated this set/)).toBeInTheDocument();
  expect(screen.getByText("Written before this engagement")).toBeInTheDocument();
  await waitFor(() => expect(screen.getByText("extra.json")).toBeInTheDocument());
});

it("says when Decepticon cut the summary short", () => {
  const { rerender } = render(<PlanView plan={plan} />);
  expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  rerender(<PlanView plan={{ ...plan, content: { ...plan.content, narrative: "We will test… (+1250 chars)" } }} />);
  expect(screen.getByRole("alert")).toHaveTextContent("left out its last 1,250 characters");
});
