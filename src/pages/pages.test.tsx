import { emit } from "@tauri-apps/api/event";
import { act, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import type { DashboardSummary } from "@/bindings/DashboardSummary";
import type { EngagementStatus } from "@/bindings/EngagementStatus";
import type { TranscriptEntry } from "@/bindings/TranscriptEntry";
import { EngagementView } from "@/components/engagement/EngagementView";
import { position } from "@/components/Steps";
import { BACKEND_EVENT } from "@/lib/ipc";
import { useBackendEvents } from "@/lib/useBackendEvents";
import { engagement, findings, scopes } from "@/mock/data";
import { Dashboard } from "@/pages/Dashboard";
import { Findings } from "@/pages/Findings";
import { Settings } from "@/pages/Settings";
import { renderWithBackend } from "@/test/render";

const summary: DashboardSummary = {
  active_engagements: 0,
  awaiting_review: 0,
  approved_scopes: 0,
  findings_by_severity: [],
  findings_over_time: [],
  recent_engagements: [],
};

const connection = { connected: true, message: "", engagement: "lab-one", model_profile: "eco" };

it("starts new users at the approved scopes", async () => {
  renderWithBackend(<Dashboard />, { dashboard: summary, connection_status: connection });
  expect(await screen.findByRole("link", { name: "Add an approved scope" })).toHaveAttribute("href", "/settings");
  expect(await screen.findByRole("heading", { name: "Start Decepticon (done)" })).toBeInTheDocument();
  expect(screen.queryByRole("link", { name: "New engagement" })).not.toBeInTheDocument();
});

it("tells users with a scope how to start Decepticon, and lets them go on", async () => {
  const offline = { connected: false, message: "The stack is not running.", engagement: null, model_profile: null };
  renderWithBackend(<Dashboard />, { dashboard: { ...summary, approved_scopes: 1 }, connection_status: offline });
  expect(await screen.findByText("decepticon start")).toBeInTheDocument();
  expect(screen.getByRole("link", { name: "New engagement" })).toHaveAttribute("href", "/new");
});

it("marks the step an engagement has reached", () => {
  const started = "2026-01-01T00:00:00Z";
  const step = (status: EngagementStatus, execution_started_at: string | null = null) => position({ status, execution_started_at });
  expect(position(null)).toEqual({ step: 0, tone: "active" });
  expect(step("plan_ready")).toEqual({ step: 2, tone: "waiting" });
  expect(step("rejected")).toEqual({ step: 2, tone: "ended" });
  expect(step("failed")).toEqual({ step: 1, tone: "ended" });
  expect(step("failed", started)).toEqual({ step: 3, tone: "ended" });
  expect(step("completed", started)).toEqual({ step: 4, tone: "done" });
});

it("puts a waiting plan at the top of the dashboard", async () => {
  const waiting = engagement({ id: "e1", status: "plan_ready" });
  renderWithBackend(<Dashboard />, { dashboard: { ...summary, approved_scopes: 1, awaiting_review: 1, recent_engagements: [waiting] } });
  expect(await screen.findByRole("link", { name: /A plan is waiting for your review/ })).toHaveAttribute("href", "/engagements/e1");
});

it("adds an approved scope with its authorization", async () => {
  const calls = renderWithBackend(<Settings />, { list_scopes: [], create_scope: scopes[0] });
  await userEvent.click(await screen.findByRole("button", { name: "Add scope" }));
  const dialog = within(screen.getByRole("dialog"));
  await userEvent.type(dialog.getByLabelText("Name"), "Bench");
  await userEvent.type(dialog.getByLabelText("Target"), "10.0.0.5");
  await userEvent.type(dialog.getByRole("textbox", { name: "Authorization" }), "Ticket SEC-7");
  expect(dialog.getByRole("button", { name: "Add scope" })).toBeDisabled();
  await userEvent.click(dialog.getByRole("combobox"));
  await userEvent.click(screen.getByRole("option", { name: "Lab" }));
  await userEvent.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Add scope" }));
  expect(calls).toHaveBeenCalledWith("create_scope", {
    input: { name: "Bench", target: "10.0.0.5", environment: "lab", authorization_ref: "Ticket SEC-7" },
  });
  await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
});

it("reports a damaged audit log", async () => {
  renderWithBackend(<Settings />, {
    list_scopes: [],
    list_audit: [{ seq: 1, at: "2026-12-01T10:00:00Z", actor: "alice", action: "scope_created", engagement_id: null, scope_id: null, summary: "Approved a scope", detail: "{}", prev_hash: "", hash: "ff" }],
    verify_audit: { intact: false, entries: 1, first_bad_seq: 1 },
  });
  await userEvent.click(await screen.findByRole("tab", { name: "Audit log" }));
  await userEvent.click(await screen.findByRole("button", { name: "Verify log" }));
  expect(await screen.findByText(/first damaged entry is 1/)).toBeInTheDocument();
});

it("filters findings and shows the selected one", async () => {
  const calls = renderWithBackend(<Findings />, { list_engagements: [], search_findings: findings }, "/?severity=critical");
  await userEvent.click(await screen.findByRole("button", { name: /Password reset links/ }));
  expect(screen.getByRole("heading", { name: "Password reset links stay valid after use" })).toBeInTheDocument();
  await userEvent.type(screen.getByRole("searchbox"), "reset");
  await waitFor(() =>
    expect(calls).toHaveBeenCalledWith("search_findings", { filter: { query: "reset", severities: ["critical"], engagement_id: null } }),
  );
});

function LiveView() {
  useBackendEvents();
  return <EngagementView id="e1" />;
}

const entry = (idx: number, text: string): TranscriptEntry => ({ phase: "execution", idx, role: "assistant", text, tool_calls: [], name: null, seen_at: "2026-12-01T10:00:00Z" });

it("streams log lines into a running engagement and can pause it", async () => {
  const running = engagement({ id: "e1", status: "executing", execution_thread_id: "t", execution_started_at: "2026-12-01T10:00:00Z" });
  const calls = renderWithBackend(<LiveView />, {
    get_engagement: { engagement: running, plan: null, approval: null },
    get_transcript: [entry(0, "first line")],
    get_activity: {
      objectives: [{ id: "1", title: "Map services", phase: "recon", status: "in-progress", owner: "recon" }],
      agents: [{ name: "recon", dispatches: 2, active: true }],
      current_phase: "recon",
    },
    search_findings: [],
    pause_engagement: null,
  });
  const log = await screen.findByRole("log");
  await within(log).findByText("first line");
  expect(await screen.findByText("Working, called 2 times")).toBeInTheDocument();
  expect(screen.getByText("Map services")).toBeInTheDocument();

  await act(() => emit(BACKEND_EVENT, { type: "transcript_appended", id: "e1", entries: [entry(1, "second line")] }));
  expect(await within(log).findByText("second line")).toBeInTheDocument();

  await userEvent.click(screen.getByRole("button", { name: "Pause" }));
  expect(calls).toHaveBeenCalledWith("pause_engagement", { id: "e1" });
});

it("asks before stopping", async () => {
  vi.spyOn(console, "error").mockImplementation(() => undefined);
  const paused = engagement({ id: "e1", status: "paused", execution_thread_id: "t", status_note: "Paused by the operator." });
  const calls = renderWithBackend(<EngagementView id="e1" />, {
    get_engagement: { engagement: paused, plan: null, approval: null },
    get_transcript: [],
    get_activity: { objectives: [], agents: [], current_phase: null },
    search_findings: [],
    stop_engagement: null,
  });
  await userEvent.click(await screen.findByRole("button", { name: "Stop" }));
  expect(calls).not.toHaveBeenCalledWith("stop_engagement", { id: "e1" });
  await userEvent.click(within(screen.getByRole("alertdialog")).getByRole("button", { name: "Stop engagement" }));
  expect(calls).toHaveBeenCalledWith("stop_engagement", { id: "e1" });
});
