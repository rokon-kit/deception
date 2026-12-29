import type { EngagementStatus } from "@/bindings/EngagementStatus";
import type { Environment } from "@/bindings/Environment";
import type { ModelProfile } from "@/bindings/ModelProfile";
import type { ScanMode } from "@/bindings/ScanMode";
import type { Severity } from "@/bindings/Severity";

export const SEVERITIES: readonly Severity[] = ["critical", "high", "medium", "low", "info"];

export const SEVERITY_LABEL: Record<Severity, string> = {
  critical: "Critical",
  high: "High",
  medium: "Medium",
  low: "Low",
  info: "Info",
};

export const STATUS_LABEL: Record<EngagementStatus, string> = {
  planning: "Planning",
  plan_input: "Needs your answer",
  plan_ready: "Review the plan",
  rejected: "Plan rejected",
  executing: "Running",
  paused: "Paused",
  completed: "Completed",
  failed: "Failed",
  stopped: "Stopped",
};

export const ENVIRONMENTS: Record<Environment, string> = {
  production: "Production",
  staging: "Staging",
  development: "Development",
  lab: "Lab",
};

export const PROFILES: Record<ModelProfile, { label: string; hint: string }> = {
  eco: { label: "Eco", hint: "Strong models for hard steps, cheaper ones for the rest" },
  max: { label: "Max", hint: "The strongest models everywhere. Costs the most" },
  test: { label: "Test", hint: "The cheapest models. For checking the setup" },
};

export const SCAN_MODES: Record<ScanMode, { label: string; hint: string }> = {
  quick: { label: "Quick", hint: "A short pass over the most likely issues" },
  standard: { label: "Standard", hint: "A balanced assessment" },
  deep: { label: "Deep", hint: "Thorough and slow" },
};

/** `kill_chain-phase` -> `Kill chain phase` */
export function humanize(key: string): string {
  const words = key.replace(/[_-]+/g, " ").trim();
  return words.charAt(0).toUpperCase() + words.slice(1);
}

const dateTime = new Intl.DateTimeFormat("en-GB", { dateStyle: "medium", timeStyle: "short" });
const time = new Intl.DateTimeFormat("en-GB", { timeStyle: "medium" });

export const formatDateTime = (iso: string) => dateTime.format(new Date(iso));
export const formatTime = (iso: string) => time.format(new Date(iso));

export function formatDuration(fromIso: string, toIso: string | null, now = Date.now()): string {
  const seconds = Math.max(0, Math.floor(((toIso ? Date.parse(toIso) : now) - Date.parse(fromIso)) / 1000));
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  if (hours > 0) return `${hours} h ${minutes} min`;
  return minutes > 0 ? `${minutes} min ${seconds % 60} s` : `${seconds} s`;
}
