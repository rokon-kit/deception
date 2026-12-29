import { motion } from "framer-motion";
import {
  Check,
  CircleAlert,
  CircleHelp,
  CircleSlash,
  type LucideIcon,
  Octagon,
  OctagonAlert,
  Pause,
  ShieldQuestion,
  TriangleAlert,
  X,
} from "lucide-react";
import { Fragment } from "react";
import type { EngagementStatus } from "@/bindings/EngagementStatus";
import type { Environment } from "@/bindings/Environment";
import type { Severity } from "@/bindings/Severity";
import { ENVIRONMENTS, SEVERITY_LABEL, STATUS_LABEL } from "@/lib/labels";
import { cn } from "@/lib/utils";

const SEVERITY: Record<Severity, { icon: LucideIcon; color: string }> = {
  critical: { icon: OctagonAlert, color: "text-critical" },
  high: { icon: TriangleAlert, color: "text-high" },
  medium: { icon: CircleAlert, color: "text-medium" },
  low: { icon: CircleAlert, color: "text-low" },
  info: { icon: CircleHelp, color: "text-info" },
};

/** Icon, color and word together, so that color never carries the meaning alone. */
export function SeverityBadge({ severity, plain = false }: { severity: Severity; plain?: boolean }) {
  const { icon: Icon, color } = SEVERITY[severity];
  return (
    <span
      className={cn("inline-flex items-center gap-1.5 text-sm font-medium", !plain && "rounded-full py-1 pr-3 pl-2")}
      style={plain ? undefined : { background: `color-mix(in oklab, var(--${severity}) 13%, var(--card))` }}
    >
      <Icon className={cn("size-4", color)} strokeWidth={2.4} aria-hidden />
      {SEVERITY_LABEL[severity]}
    </span>
  );
}

const STATUS: Record<EngagementStatus, { icon: LucideIcon | null; color: string; chip: string }> = {
  planning: { icon: null, color: "text-running", chip: "bg-running-soft" },
  executing: { icon: null, color: "text-running", chip: "bg-running-soft" },
  plan_input: { icon: CircleHelp, color: "text-waiting", chip: "bg-waiting-soft" },
  plan_ready: { icon: ShieldQuestion, color: "text-waiting", chip: "bg-waiting-soft" },
  paused: { icon: Pause, color: "text-waiting", chip: "bg-waiting-soft" },
  completed: { icon: Check, color: "text-success", chip: "bg-soft" },
  failed: { icon: X, color: "text-danger", chip: "bg-danger-soft" },
  rejected: { icon: CircleSlash, color: "text-muted-foreground", chip: "bg-raised" },
  stopped: { icon: Octagon, color: "text-muted-foreground", chip: "bg-raised" },
};

export function StatusBadge({ status }: { status: EngagementStatus }) {
  const { icon: Icon, color, chip } = STATUS[status];
  return (
    <motion.span
      // A new key replays the entrance, which marks the change of state.
      key={status}
      initial={{ opacity: 0, y: 3 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.2 }}
      className={cn("inline-flex items-center gap-1.5 justify-self-start rounded-full py-1 pr-3 pl-2 text-sm font-medium whitespace-nowrap", chip)}
      data-status={status}
    >
      {Icon ? (
        <Icon className={cn("size-4", color)} strokeWidth={2.4} aria-hidden />
      ) : (
        <span className={cn("flex size-4 items-center justify-center", color)} aria-hidden>
          <span className="size-2.5 animate-status-pulse rounded-full bg-current" />
        </span>
      )}
      {STATUS_LABEL[status]}
    </motion.span>
  );
}

export function EnvironmentTag({ environment }: { environment: Environment }) {
  return (
    <span
      className={cn(
        "rounded-full border bg-card px-2.5 py-0.5 text-xs font-medium whitespace-nowrap text-muted-foreground",
        environment === "production" && "border-danger/40 bg-danger-soft text-danger",
      )}
    >
      {ENVIRONMENTS[environment]}
    </span>
  );
}

/** A target in full. Long names wrap after a dot, never inside a label. */
export function TargetName({ target }: { target: string }) {
  return target.split(/(?<=\.)/).map((part, index) => (
    <Fragment key={index}>
      {index > 0 && <wbr />}
      {part}
    </Fragment>
  ));
}
