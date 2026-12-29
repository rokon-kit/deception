import { Check, X } from "lucide-react";
import type { Engagement } from "@/bindings/Engagement";
import { cn } from "@/lib/utils";

const STEPS = ["Describe", "Plan", "Review", "Test", "Report"] as const;

type Tone = "active" | "running" | "waiting" | "ended" | "done";
interface Position {
  step: number;
  tone: Tone;
}

/** Where an engagement stands. One that ended early stays at the step it reached. */
export function position(engagement: Pick<Engagement, "status" | "execution_started_at"> | null): Position {
  if (!engagement) return { step: 0, tone: "active" };
  switch (engagement.status) {
    case "planning":
      return { step: 1, tone: "running" };
    case "plan_input":
      return { step: 1, tone: "waiting" };
    case "plan_ready":
      return { step: 2, tone: "waiting" };
    case "rejected":
      return { step: 2, tone: "ended" };
    case "executing":
      return { step: 3, tone: "running" };
    case "paused":
      return { step: 3, tone: "waiting" };
    case "completed":
      return { step: 4, tone: "done" };
    case "failed":
    case "stopped":
      return { step: engagement.execution_started_at ? 3 : 1, tone: "ended" };
  }
}

const CURRENT: Record<Tone, string> = {
  active: "border-primary bg-soft text-primary-ink",
  running: "border-running bg-running-soft text-foreground",
  waiting: "border-waiting bg-waiting-soft text-waiting-ink",
  ended: "border-danger bg-danger-soft text-danger",
  done: "border-primary bg-primary text-primary-foreground",
};

export function Steps({ engagement }: { engagement: Engagement | null }) {
  const { step: current, tone } = position(engagement);
  return (
    <ol aria-label="Steps" className="mb-7 flex items-center gap-2 text-sm">
      {STEPS.map((label, step) => {
        const passed = step < current;
        const here = step === current;
        return (
          <li key={label} aria-current={here ? "step" : undefined} className={cn("flex items-center gap-2", step > 0 && "flex-1")}>
            {step > 0 && <span className={cn("h-0.5 flex-1 rounded-full", passed || here ? "bg-primary" : "bg-border")} aria-hidden />}
            <span
              className={cn(
                "flex size-7 items-center justify-center rounded-full border-2 text-xs font-semibold",
                here ? CURRENT[tone] : passed ? "border-primary bg-primary text-primary-foreground" : "text-muted-foreground",
              )}
              aria-hidden
            >
              {passed || (here && tone === "done") ? (
                <Check className="size-4" strokeWidth={3} />
              ) : here && tone === "ended" ? (
                <X className="size-4" strokeWidth={3} />
              ) : (
                step + 1
              )}
            </span>
            <span className={cn(here ? "font-semibold" : "text-muted-foreground")}>{label}</span>
          </li>
        );
      })}
    </ol>
  );
}
