/**
 * The only module that talks to the Rust backend. Types come from
 * `src/bindings`, which `cargo test` generates from the Rust definitions.
 */
import { type InvokeArgs, invoke } from "@tauri-apps/api/core";
import { type UnlistenFn, listen } from "@tauri-apps/api/event";
import type { Activity } from "@/bindings/Activity";
import type { AuditEntry } from "@/bindings/AuditEntry";
import type { AuditVerification } from "@/bindings/AuditVerification";
import type { BackendEvent } from "@/bindings/BackendEvent";
import type { ConnectionStatus } from "@/bindings/ConnectionStatus";
import type { DashboardSummary } from "@/bindings/DashboardSummary";
import type { Engagement } from "@/bindings/Engagement";
import type { EngagementDetail } from "@/bindings/EngagementDetail";
import type { Finding } from "@/bindings/Finding";
import type { FindingFilter } from "@/bindings/FindingFilter";
import type { GraphView } from "@/bindings/GraphView";
import type { ModelProfile } from "@/bindings/ModelProfile";
import type { NewEngagement } from "@/bindings/NewEngagement";
import type { Phase } from "@/bindings/Phase";
import type { Preflight } from "@/bindings/Preflight";
import type { ReportFormat } from "@/bindings/ReportFormat";
import type { Scope } from "@/bindings/Scope";
import type { ScopeInput } from "@/bindings/ScopeInput";
import type { Settings } from "@/bindings/Settings";
import type { TranscriptEntry } from "@/bindings/TranscriptEntry";

export const BACKEND_EVENT = "backend-event";

/** Mirrors the serialized form of Rust's `AppError`. */
export class BackendError extends Error {
  constructor(
    readonly kind: string,
    message: string,
  ) {
    super(message);
    this.name = "BackendError";
  }
}

export function toBackendError(error: unknown): BackendError {
  if (error instanceof BackendError) return error;
  if (typeof error === "object" && error !== null && "kind" in error && "message" in error) {
    return new BackendError(String(error.kind), String(error.message));
  }
  return new BackendError("internal", error instanceof Error ? error.message : String(error));
}

async function call<T>(command: string, args?: InvokeArgs): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    throw toBackendError(error);
  }
}

export const api = {
  listScopes: () => call<Scope[]>("list_scopes"),
  createScope: (input: ScopeInput) => call<Scope>("create_scope", { input }),
  updateScope: (id: string, input: ScopeInput) => call<Scope>("update_scope", { id, input }),
  setScopeActive: (id: string, active: boolean) => call<Scope>("set_scope_active", { id, active }),
  deleteScope: (id: string) => call<null>("delete_scope", { id }),
  getSettings: () => call<Settings>("get_settings"),
  saveSettings: (settings: Settings) => call<null>("save_settings", { settings }),
  listAudit: (before: number | null) => call<AuditEntry[]>("list_audit", { before }),
  verifyAudit: () => call<AuditVerification>("verify_audit"),

  connectionStatus: () => call<ConnectionStatus>("connection_status"),
  dashboard: () => call<DashboardSummary>("dashboard"),

  listEngagements: () => call<Engagement[]>("list_engagements"),
  getEngagement: (id: string) => call<EngagementDetail>("get_engagement", { id }),
  preflight: (scopeId: string, modelProfile: ModelProfile) => call<Preflight>("preflight", { scopeId, modelProfile }),
  createEngagement: (input: NewEngagement) => call<Engagement>("create_engagement", { input }),
  approveAndExecute: (id: string, planDigest: string, acknowledged: boolean) =>
    call<Engagement>("approve_and_execute", { id, planDigest, acknowledged }),
  requestPlanChanges: (id: string, message: string) => call<null>("request_plan_changes", { id, message }),
  rejectPlan: (id: string) => call<null>("reject_plan", { id }),
  pause: (id: string) => call<null>("pause_engagement", { id }),
  resume: (id: string) => call<null>("resume_engagement", { id }),
  stop: (id: string) => call<null>("stop_engagement", { id }),
  getTranscript: (id: string, phase: Phase) => call<TranscriptEntry[]>("get_transcript", { id, phase }),
  getActivity: (id: string) => call<Activity>("get_activity", { id }),

  searchFindings: (filter: FindingFilter) => call<Finding[]>("search_findings", { filter }),
  syncFindings: (id: string) => call<number>("sync_findings", { id }),
  getGraph: (id: string) => call<GraphView>("get_graph", { id }),
  previewReport: (id: string) => call<string>("preview_report", { id }),
  exportReport: (id: string, format: ReportFormat) => call<string | null>("export_report", { id, format }),
};

export function onBackendEvent(handler: (event: BackendEvent) => void): Promise<UnlistenFn> {
  return listen<BackendEvent>(BACKEND_EVENT, (event) => handler(event.payload));
}
