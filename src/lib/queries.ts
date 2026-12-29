import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import type { EngagementStatus } from "@/bindings/EngagementStatus";
import type { FindingFilter } from "@/bindings/FindingFilter";
import type { ModelProfile } from "@/bindings/ModelProfile";
import type { Phase } from "@/bindings/Phase";
import { api } from "@/lib/ipc";

export const keys = {
  scopes: ["scopes"] as const,
  settings: ["settings"] as const,
  audit: ["audit"] as const,
  connection: ["connection"] as const,
  dashboard: ["dashboard"] as const,
  engagements: ["engagements"] as const,
  engagement: (id: string) => ["engagements", id] as const,
  transcript: (id: string, phase: Phase) => ["transcript", id, phase] as const,
  activity: (id: string) => ["activity", id] as const,
  findings: ["findings"] as const,
  graph: (id: string) => ["graph", id] as const,
  report: (id: string) => ["report", id] as const,
};

const OPEN: readonly EngagementStatus[] = ["planning", "plan_input", "plan_ready", "executing", "paused"];
const RUNNING: readonly EngagementStatus[] = ["planning", "executing"];

export const isOpen = (status: EngagementStatus) => OPEN.includes(status);
export const isRunning = (status: EngagementStatus) => RUNNING.includes(status);

/** Events update the UI at once; polling covers any event that gets lost. */
const POLL_MS = 4_000;

export const useScopes = () => useQuery({ queryKey: keys.scopes, queryFn: api.listScopes });
export const useSettings = () => useQuery({ queryKey: keys.settings, queryFn: api.getSettings });
export const useDashboard = () => useQuery({ queryKey: keys.dashboard, queryFn: api.dashboard });
export const useEngagements = () => useQuery({ queryKey: keys.engagements, queryFn: api.listEngagements });

export const useConnection = () =>
  useQuery({ queryKey: keys.connection, queryFn: api.connectionStatus, refetchInterval: 30_000 });

export const useEngagement = (id: string) =>
  useQuery({
    queryKey: keys.engagement(id),
    queryFn: () => api.getEngagement(id),
    refetchInterval: ({ state }) => (state.data && isRunning(state.data.engagement.status) ? POLL_MS : false),
  });

export const usePreflight = (scopeId: string | null, profile: ModelProfile) =>
  useQuery({
    queryKey: ["preflight", scopeId, profile],
    queryFn: () => api.preflight(scopeId ?? "", profile),
    enabled: scopeId !== null,
    // The stack can change at any time, so never show an old result as current.
    staleTime: 0,
    gcTime: 0,
  });

export const useTranscript = (id: string, phase: Phase, live: boolean) =>
  useQuery({
    queryKey: keys.transcript(id, phase),
    queryFn: () => api.getTranscript(id, phase),
    refetchInterval: live ? POLL_MS : false,
  });

export const useActivity = (id: string, live: boolean) =>
  useQuery({ queryKey: keys.activity(id), queryFn: () => api.getActivity(id), refetchInterval: live ? POLL_MS : false });

export const useFindings = (filter: FindingFilter) =>
  useQuery({
    queryKey: [...keys.findings, filter],
    queryFn: () => api.searchFindings(filter),
    placeholderData: keepPreviousData,
  });

export const useGraph = (id: string) => useQuery({ queryKey: keys.graph(id), queryFn: () => api.getGraph(id) });
export const useReport = (id: string) => useQuery({ queryKey: keys.report(id), queryFn: () => api.previewReport(id) });

/** Runs a backend action, then refetches everything on screen. */
export function useAction<Args extends unknown[], Result>(action: (...args: Args) => Promise<Result>) {
  const client = useQueryClient();
  return useMutation<Result, Error, Args>({
    mutationFn: (args) => action(...args),
    // Also after a refusal: it means that what was on screen is out of date.
    onSettled: () => client.invalidateQueries(),
  });
}
