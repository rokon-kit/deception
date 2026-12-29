import { Check, Circle, CircleSlash, Lock } from "lucide-react";
import type { Activity } from "@/bindings/Activity";
import type { Objective } from "@/bindings/Objective";
import { Card, CardTitle } from "@/components/ui/card";
import { humanize } from "@/lib/labels";
import { cn } from "@/lib/utils";

/** Decepticon's kill-chain phases, in order (`ObjectivePhase`). */
const PHASES = ["recon", "initial-access", "post-exploit", "c2", "exfiltration", "reporting"] as const;
const PHASE_LABEL: Record<string, string> = { recon: "Recon", c2: "Command and control", "post-exploit": "Post-exploitation" };

const phaseLabel = (phase: string) => PHASE_LABEL[phase] ?? humanize(phase);

function ObjectiveIcon({ status }: { status: string }) {
  if (status === "completed") return <Check className="size-4 text-success" aria-hidden />;
  if (status === "blocked") return <Lock className="size-4 text-waiting" aria-hidden />;
  if (status === "cancelled") return <CircleSlash className="size-4 text-muted-foreground" aria-hidden />;
  if (status === "in-progress") {
    return (
      <span className="flex size-4 items-center justify-center">
        <span className="size-2.5 animate-status-pulse rounded-full bg-running" />
      </span>
    );
  }
  return <Circle className="size-4 text-muted-foreground/60" aria-hidden />;
}

export function PhaseTrack({ activity }: { activity: Activity }) {
  const used = PHASES.filter((phase) => activity.objectives.some((objective) => objective.phase === phase));
  if (used.length === 0) return null;
  return (
    <ol className="flex flex-wrap gap-x-1 gap-y-2" aria-label="Phases">
      {used.map((phase) => {
        const objectives = activity.objectives.filter((objective) => objective.phase === phase);
        const done = objectives.filter((objective) => objective.status === "completed" || objective.status === "cancelled").length;
        const current = activity.current_phase === phase;
        return (
          <li key={phase} className="min-w-28 flex-1" aria-current={current ? "step" : undefined}>
            <span className="block h-1.5 rounded-full bg-border">
              <span
                className={cn("block h-full rounded-full", current ? "bg-running" : "bg-success")}
                style={{ width: `${(done / objectives.length) * 100}%` }}
              />
            </span>
            <span className={cn("mt-2 block text-sm", current ? "font-semibold" : "text-muted-foreground")}>
              {phaseLabel(phase)} <span className="text-muted-foreground tabular-nums">{done}/{objectives.length}</span>
            </span>
          </li>
        );
      })}
    </ol>
  );
}

export function Objectives({ objectives }: { objectives: Objective[] }) {
  return (
    <Card>
      <CardTitle>Objectives</CardTitle>
      {objectives.length === 0 ? (
        <p className="mt-3 text-sm text-muted-foreground">Decepticon has not listed any objectives yet.</p>
      ) : (
        <ul className="mt-3 space-y-2.5 text-sm">
          {objectives.map((objective) => (
            <li key={objective.id} className="flex gap-2.5">
              <span className="mt-0.5" title={humanize(objective.status)}>
                <ObjectiveIcon status={objective.status} />
              </span>
              <span>
                {objective.title}
                <span className="block text-xs text-muted-foreground">
                  {humanize(objective.status)}
                  {objective.owner && `, ${objective.owner}`}
                </span>
              </span>
            </li>
          ))}
        </ul>
      )}
    </Card>
  );
}

export function Agents({ activity }: { activity: Activity }) {
  return (
    <Card>
      <CardTitle>Agents</CardTitle>
      {activity.agents.length === 0 ? (
        <p className="mt-3 text-sm text-muted-foreground">No specialist has been called yet.</p>
      ) : (
        <ul className="mt-3 space-y-2 text-sm">
          {activity.agents.map((agent) => (
            <li key={agent.name} className="flex items-center gap-2.5">
              <span className={cn("size-2.5 rounded-full", agent.active ? "animate-status-pulse bg-running" : "bg-input")} />
              {humanize(agent.name)}
              <span className="ml-auto text-xs text-muted-foreground">
                {agent.active ? "Working" : "Idle"}, called {agent.dispatches === 1 ? "once" : `${agent.dispatches} times`}
              </span>
            </li>
          ))}
        </ul>
      )}
    </Card>
  );
}
