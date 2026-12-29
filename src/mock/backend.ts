/**
 * An in-memory stand-in for the Rust backend. It answers the same commands over
 * the same IPC interface, so the UI runs unchanged. It never contacts anything.
 */
import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import type { Activity } from "@/bindings/Activity";
import type { AuditEntry } from "@/bindings/AuditEntry";
import type { BackendEvent } from "@/bindings/BackendEvent";
import type { Engagement } from "@/bindings/Engagement";
import type { Finding } from "@/bindings/Finding";
import type { FindingFilter } from "@/bindings/FindingFilter";
import type { NewEngagement } from "@/bindings/NewEngagement";
import type { Objective } from "@/bindings/Objective";
import type { Phase } from "@/bindings/Phase";
import type { Plan } from "@/bindings/Plan";
import type { PlanApproval } from "@/bindings/PlanApproval";
import type { Preflight } from "@/bindings/Preflight";
import type { Scope } from "@/bindings/Scope";
import type { ScopeInput } from "@/bindings/ScopeInput";
import type { Settings } from "@/bindings/Settings";
import type { TranscriptEntry } from "@/bindings/TranscriptEntry";
import { BACKEND_EVENT, BackendError } from "@/lib/ipc";
import { SEVERITIES, SEVERITY_LABEL, formatDateTime } from "@/lib/labels";
import { isOpen } from "@/lib/queries";
import * as data from "@/mock/data";

const STEP_MS = 900;

type Args = Record<string, unknown>;
type Message = Pick<TranscriptEntry, "role" | "text"> & Partial<TranscriptEntry>;

const blocked = (message: string) => new BackendError("blocked", message);
const invalid = (message: string) => new BackendError("validation", message);
const missing = (what: string) => new BackendError("not_found", `${what} was not found`);

const EXECUTION: readonly { message: Message; objective?: [string, string]; found?: number }[] = [
  { message: { role: "assistant", text: "The plan is approved. Starting with recon.", tool_calls: ["task(recon)"] }, objective: ["1", "in-progress"] },
  { message: { role: "tool", name: "task", text: "Found 2 services: https://billing.staging.example.com and an API under `/api`. Server runs nginx 1.25.3." } },
  { message: { role: "assistant", text: "Recon completed. Testing sign-in and object access next.", tool_calls: ["task(exploit)"] }, objective: ["1", "completed"] },
  { message: { role: "tool", name: "task", text: "GET https://billing.staging.example.com/api/invoices/1042 returned another customer's invoice. Vulnerable, CWE-639." }, objective: ["2", "in-progress"], found: 0 },
  { message: { role: "assistant", text: "Wrote `findings/critical_01_invoice-access.md`. Checking password reset." }, found: 1 },
  { message: { role: "assistant", text: "Testing completed. Writing up the results.", tool_calls: ["task(reporter)"] }, objective: ["2", "completed"] },
  { message: { role: "tool", name: "task", text: "Report draft saved. 2 findings verified." }, objective: ["3", "in-progress"] },
  { message: { role: "assistant", text: "All objectives are completed." }, objective: ["3", "completed"] },
];

export function installMockBackend({ empty = window.location.search.includes("empty") } = {}): void {
  let scopes: Scope[] = empty ? [] : [...data.scopes];
  let settings: Settings = { default_model_profile: "eco", default_scan_mode: "standard" };
  const engagements: Engagement[] = empty ? [] : [...data.pastEngagements];
  const findings: Finding[] = empty ? [] : [...data.findings];
  const audit: AuditEntry[] = [];
  const plans = new Map<string, Plan>();
  const approvals = new Map<string, PlanApproval>();
  const transcripts = new Map<string, TranscriptEntry[]>();
  const objectives = new Map<string, Objective[]>();
  const step = new Map<string, number>();
  let serial = 0;

  const now = () => new Date().toISOString();
  const nextId = (prefix: string) => `${prefix}-${String((serial += 1))}`;
  const send = (event: BackendEvent) => void emit(BACKEND_EVENT, event);

  const log = (action: string, summary: string, detail: object = {}) => {
    const seq = audit.length + 1;
    const hash = seq.toString(16).padStart(64, "0");
    audit.unshift({ seq, at: now(), actor: "demo", action, engagement_id: null, scope_id: null, summary, detail: JSON.stringify(detail), prev_hash: "", hash });
  };
  const find = (id: unknown): Engagement => {
    const found = engagements.find((engagement) => engagement.id === id);
    if (!found) throw missing("engagement");
    return found;
  };
  const patch = (id: string, change: Partial<Engagement>) => {
    const index = engagements.findIndex((engagement) => engagement.id === id);
    engagements[index] = { ...find(id), ...change };
    send({ type: "engagement_changed", id });
  };
  const say = (id: string, phase: Phase, message: Message) => {
    const key = `${id}/${phase}`;
    const entries = transcripts.get(key) ?? [];
    const entry: TranscriptEntry = { phase, idx: entries.length, tool_calls: [], name: null, seen_at: now(), ...message };
    transcripts.set(key, [...entries, entry]);
    send({ type: "transcript_appended", id, entries: [entry] });
    send({ type: "live_activity", id, events: [{ kind: "updates", data: JSON.stringify({ role: entry.role, step: entry.idx }), at: now() }] });
  };

  const writePlan = (id: string) => {
    say(id, "planning", { role: "assistant", text: "Reading `plan/roe.json` and the goal.", tool_calls: ["read_file"] });
    setTimeout(() => {
      if (find(id).status !== "planning") return;
      const revision = (plans.get(id)?.revision ?? 0) + 1;
      const content = data.planContent(find(id).target, revision);
      say(id, "planning", { role: "assistant", text: content.narrative });
      const digest = `${String(revision)}f3a9c1d7e5b2`.padEnd(64, "0");
      plans.set(id, { id: nextId("plan"), revision, digest, content, created_at: now() });
      log("plan_generated", `Received plan revision ${String(revision)} for ${find(id).target}`);
      patch(id, { status: "plan_ready", status_note: null });
    }, STEP_MS * 1.5);
  };

  const execute = (id: string) => {
    const index = step.get(id) ?? 0;
    const next = EXECUTION[index];
    if (find(id).status !== "executing") return;
    if (!next) {
      log("engagement_completed", `Completed the engagement on ${find(id).target}`);
      patch(id, { status: "completed", finished_at: now() });
      return;
    }
    step.set(id, index + 1);
    if (next.objective) {
      const [objective, status] = next.objective;
      objectives.set(id, (objectives.get(id) ?? []).map((entry) => (entry.id === objective ? { ...entry, status } : entry)));
    }
    say(id, "execution", next.message);
    const template = next.found === undefined ? undefined : data.findings[next.found];
    if (template) {
      const { scope_name: engagement_name } = find(id);
      findings.unshift({ ...template, id: nextId("finding"), engagement_id: id, engagement_name, first_seen: now(), last_seen: now() });
      send({ type: "findings_changed", id });
    }
    setTimeout(() => execute(id), STEP_MS);
  };

  const preflight = (scope: Scope, profile: string): Preflight => {
    const allowed = scope.environment !== "production";
    const open = engagements.find((engagement) => isOpen(engagement.status));
    const checks = [
      { label: "Scope is approved", passed: scope.active, detail: scope.active ? "" : "This scope is deactivated." },
      { label: "No other engagement is open", passed: !open, detail: open ? `An engagement on "${open.scope_name}" is still open.` : "" },
      { label: "Decepticon answers over MCP", passed: true, detail: "" },
      { label: "Stack is bound to an engagement", passed: true, detail: "" },
      {
        label: "Enforced scope matches the approved scope",
        passed: allowed,
        detail: allowed ? "" : `The stack's rules of engagement allow 10.20.0.0/24, not ${scope.target}. Create a Decepticon engagement for ${scope.target} with \`decepticon start\`.`,
      },
      { label: "Model profile is active", passed: profile === "eco", detail: profile === "eco" ? "" : 'The stack runs the "eco" profile.' },
    ];
    return { ready: checks.every((check) => check.passed), checks, decepticon_engagement: "demo-workspace", active_profile: "eco" };
  };

  const report = (id: string) => {
    const engagement = find(id);
    const own = findings.filter((entry) => entry.engagement_id === id);
    const details = own.map(
      (entry) =>
        `### [${entry.severity.toUpperCase()}] ${entry.title}\n\n- **Where:** ${entry.asset}\n- **CWE:** ${entry.cwe || "-"}\n\n${entry.description || "No description."}\n\n${entry.evidence ? `**Evidence**\n\n\`\`\`text\n${entry.evidence}\n\`\`\`\n\n` : ""}**Remediation**\n\n${entry.remediation || "Restrict access and fix the root cause."}`,
    );
    return [
      `# Security report: ${engagement.scope_name}`,
      `- **Target:** ${engagement.target}\n- **Authorization:** ${engagement.authorization_ref}\n- **Outcome:** ${engagement.status}\n- **Started:** ${formatDateTime(engagement.execution_started_at ?? engagement.created_at)}`,
      "## Summary",
      `${String(own.length)} findings were recorded.`,
      "## Findings",
      `| Severity | Finding | Where |\n| --- | --- | --- |\n${own.map((entry) => `| ${SEVERITY_LABEL[entry.severity]} | ${entry.title} | ${entry.asset} |`).join("\n")}`,
      "## Details and remediation",
      ...details,
    ].join("\n\n");
  };

  const activity = (id: string): Activity => {
    const list = objectives.get(id) ?? [];
    const calls = (transcripts.get(`${id}/execution`) ?? []).flatMap((entry) => entry.tool_calls);
    const names = [...new Set(calls.map((call) => call.slice(5, -1)))];
    const running = find(id).status === "executing";
    return {
      objectives: list,
      agents: names.map((name, index) => ({ name, dispatches: 1, active: running && index === names.length - 1 })),
      current_phase: list.find((entry) => entry.status !== "completed")?.phase ?? null,
    };
  };

  const commands: Record<string, (args: Args) => unknown> = {
    list_scopes: () => scopes,
    create_scope: ({ input }) => {
      const value = input as ScopeInput;
      if (/[\s/]{2}|:\/\//.test(value.target)) throw invalid("Enter one IP address, CIDR range or domain name, without a URL scheme.");
      const scope: Scope = { ...value, id: nextId("scope"), target_kind: "domain", added_by: "demo", date_added: now(), active: true };
      scopes = [...scopes, scope];
      log("scope_created", `Approved scope "${scope.name}" (${scope.target})`, value);
      return scope;
    },
    update_scope: ({ id, input }) => {
      scopes = scopes.map((scope) => (scope.id === id ? { ...scope, ...(input as ScopeInput) } : scope));
      log("scope_updated", "Changed a scope", input as ScopeInput);
      return scopes.find((scope) => scope.id === id);
    },
    set_scope_active: ({ id, active }) => {
      scopes = scopes.map((scope) => (scope.id === id ? { ...scope, active: active === true } : scope));
      log(active === true ? "scope_activated" : "scope_deactivated", active === true ? "Activated a scope" : "Deactivated a scope");
      return scopes.find((scope) => scope.id === id);
    },
    delete_scope: ({ id }) => {
      if (engagements.some((engagement) => engagement.scope_id === id)) {
        throw invalid("This scope has engagements, so it stays on record. Deactivate it instead.");
      }
      scopes = scopes.filter((scope) => scope.id !== id);
      log("scope_deleted", "Deleted a scope");
      return null;
    },
    get_settings: () => settings,
    save_settings: (args) => {
      settings = args.settings as Settings;
      log("settings_updated", "Changed the defaults", settings);
      return null;
    },
    list_audit: ({ before }) => (before === null ? audit : []),
    verify_audit: () => ({ intact: true, entries: audit.length, first_bad_seq: null }),
    connection_status: () => ({ connected: true, message: "Connected", engagement: "demo-workspace", model_profile: "eco" }),
    dashboard: () => ({
      active_engagements: engagements.filter(({ status }) => ["planning", "executing", "paused"].includes(status)).length,
      awaiting_review: engagements.filter(({ status }) => status === "plan_ready").length,
      approved_scopes: scopes.filter((scope) => scope.active).length,
      findings_by_severity: SEVERITIES.map((severity) => ({ severity, count: findings.filter((entry) => entry.severity === severity).length })),
      findings_over_time: findings.map((entry) => ({ day: entry.first_seen.slice(0, 10), severity: entry.severity, count: 1 })),
      recent_engagements: engagements.slice(0, 6),
    }),
    list_engagements: () => engagements,
    get_engagement: ({ id }) => ({ engagement: find(id), plan: plans.get(String(id)) ?? null, approval: approvals.get(String(id)) ?? null }),
    preflight: ({ scopeId, modelProfile }) => {
      const scope = scopes.find((entry) => entry.id === scopeId);
      if (!scope) throw missing("scope");
      return preflight(scope, String(modelProfile));
    },
    create_engagement: ({ input }) => {
      const request = input as NewEngagement;
      const scope = scopes.find((entry) => entry.id === request.scope_id);
      if (!scope) throw missing("scope");
      const foreign = /\b(?:\d{1,3}(?:\.\d{1,3}){3}|[\w-]+\.(?:com|net|org|io))\b/.exec(request.goal);
      if (foreign) throw invalid(`The goal names ${foreign[0]}, which is outside the selected scope. Targets are only added under Settings.`);
      if (!preflight(scope, request.model_profile).ready) throw blocked("A safety check failed.");
      const created = data.engagement({
        ...request,
        id: nextId("engagement"),
        status: "planning",
        scope_name: scope.name,
        target: scope.target,
        environment: scope.environment,
        authorization_ref: scope.authorization_ref,
        created_at: now(),
      });
      engagements.unshift(created);
      log("engagement_created", `Created an engagement on "${scope.name}" (${scope.target})`, request);
      setTimeout(() => writePlan(created.id), 100);
      return created;
    },
    approve_and_execute: ({ id, planDigest, acknowledged }) => {
      const engagement = find(id);
      const plan = plans.get(engagement.id);
      if (acknowledged !== true) throw invalid("Confirm that you reviewed the plan first.");
      if (engagement.status !== "plan_ready" || !plan || plan.digest !== planDigest) throw blocked("The plan changed after you opened it.");
      const statement = `I reviewed plan revision ${String(plan.revision)} and authorize Decepticon to test ${engagement.target}.`;
      approvals.set(engagement.id, { plan_digest: plan.digest, approved_by: "demo", statement, approved_at: now() });
      log("plan_approved", `Approved plan revision ${String(plan.revision)} for ${engagement.target}`, { statement });
      log("execution_started", `Started execution against ${engagement.target}`);
      objectives.set(engagement.id, [
        { id: "1", title: "List reachable services", phase: "recon", status: "pending", owner: "recon" },
        { id: "2", title: "Test sign-in and access to other customers' data", phase: "initial-access", status: "pending", owner: "exploit" },
        { id: "3", title: "Write up the results", phase: "reporting", status: "pending", owner: "reporter" },
      ]);
      patch(engagement.id, { status: "executing", execution_thread_id: "exec-thread", execution_started_at: now() });
      setTimeout(() => execute(engagement.id), STEP_MS);
      return find(id);
    },
    request_plan_changes: ({ id, message }) => {
      say(String(id), "planning", { role: "user", text: String(message) });
      log("plan_changes_requested", "Sent a message to the planner", { message });
      patch(String(id), { status: "planning" });
      setTimeout(() => writePlan(String(id)), 100);
      return null;
    },
    reject_plan: ({ id }) => {
      log("plan_rejected", `Rejected the plan for ${find(id).target}`);
      patch(String(id), { status: "rejected", finished_at: now() });
      return null;
    },
    pause_engagement: ({ id }) => {
      log("execution_paused", `Paused execution against ${find(id).target}`);
      patch(String(id), { status: "paused", status_note: "Paused by the operator." });
      return null;
    },
    resume_engagement: ({ id }) => {
      log("execution_resumed", `Resumed execution against ${find(id).target}`);
      patch(String(id), { status: "executing", status_note: null });
      setTimeout(() => execute(String(id)), STEP_MS);
      return null;
    },
    stop_engagement: ({ id }) => {
      log("execution_stopped", `Stopped the engagement on ${find(id).target}`);
      patch(String(id), { status: "stopped", status_note: "Stopped by the operator.", finished_at: now() });
      return null;
    },
    get_transcript: ({ id, phase }) => transcripts.get(`${String(id)}/${String(phase)}`) ?? [],
    get_activity: ({ id }) => activity(String(id)),
    search_findings: ({ filter }) => {
      const { query, severities, engagement_id } = filter as FindingFilter;
      const words = query.toLowerCase().split(/\s+/).filter(Boolean);
      return findings
        .filter((entry) => !engagement_id || entry.engagement_id === engagement_id)
        .filter((entry) => severities.length === 0 || severities.includes(entry.severity))
        .filter((entry) => words.every((word) => `${entry.title} ${entry.asset} ${entry.description} ${entry.cwe} ${entry.cve}`.toLowerCase().includes(word)))
        .sort((a, b) => SEVERITIES.indexOf(a.severity) - SEVERITIES.indexOf(b.severity));
    },
    sync_findings: () => 0,
    get_graph: ({ id }) => ({ graph: id === "past-lab" ? data.graph : { nodes: [], edges: [] }, captured_at: now(), stale_reason: null }),
    preview_report: ({ id }) => report(String(id)),
    export_report: ({ format }) => `/home/demo/report.${format === "pdf" ? "pdf" : "md"}`,
  };

  mockIPC(
    (command, args) => {
      const handler = commands[command];
      if (!handler) throw new Error(`The demo backend has no command "${command}"`);
      return structuredClone(handler((args ?? {}) as Args));
    },
    { shouldMockEvents: true },
  );
}
