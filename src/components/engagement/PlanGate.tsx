import { motion } from "framer-motion";
import { ShieldAlert } from "lucide-react";
import { useId, useState } from "react";
import type { Engagement } from "@/bindings/Engagement";
import type { Plan } from "@/bindings/Plan";
import { EnvironmentTag, TargetName } from "@/components/badges";
import { ErrorNotice } from "@/components/feedback";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/controls";
import { api } from "@/lib/ipc";
import { formatDateTime } from "@/lib/labels";
import { useAction } from "@/lib/queries";

interface PlanGateProps {
  engagement: Engagement;
  plan: Plan;
}

/**
 * The one place an execution can start from. The backend repeats every check,
 * so this component can only make the decision clear, not make it.
 *
 * Mount it with `key={plan.digest}`: a new plan must not inherit the checkbox.
 */
export function PlanGate({ engagement, plan }: PlanGateProps) {
  const [reviewed, setReviewed] = useState(false);
  const approve = useAction(api.approveAndExecute);
  const checkbox = useId();
  const production = engagement.environment === "production";
  return (
    <motion.section
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.3, ease: "easeOut" }}
      aria-label="Authorize this test"
      className="overflow-hidden rounded-lg border-2 border-waiting bg-card shadow-lift"
    >
      <div className="flex items-center gap-2.5 border-b-2 border-waiting bg-waiting-soft px-6 py-4">
        <ShieldAlert className="size-6 text-waiting-ink" aria-hidden />
        <h2 className="text-lg font-semibold text-waiting-ink">Nothing has run yet</h2>
      </div>
      <div className="space-y-5 p-6">
        <div>
          <p className="text-sm text-muted-foreground">If you approve, Decepticon will attack</p>
          <p className="mt-1 font-mono text-xl font-semibold break-words" data-testid="gate-target">
            <TargetName target={engagement.target} />
          </p>
          <div className="mt-2 flex items-center gap-2 text-sm">
            <EnvironmentTag environment={engagement.environment} />
            <span className="truncate">{engagement.scope_name}</span>
          </div>
        </div>
        <dl className="space-y-2 text-sm">
          <Row label="Authorization">{engagement.authorization_ref}</Row>
          <Row label="Plan">
            Revision {plan.revision}, {formatDateTime(plan.created_at)}
          </Row>
          <Row label="Fingerprint">
            <span className="font-mono text-xs" title={plan.digest}>
              {plan.digest.slice(0, 16)}
            </span>
          </Row>
        </dl>
        {production && (
          <p className="rounded-md bg-danger-soft p-3.5 text-sm font-medium">
            This is a production system. Testing can disrupt it for real users.
          </p>
        )}
        <label htmlFor={checkbox} className="flex cursor-pointer gap-3 rounded-md border-2 border-input/60 p-4 text-sm leading-relaxed font-medium transition-colors hover:border-input has-data-[state=checked]:border-primary has-data-[state=checked]:bg-soft/50">
          <Checkbox id={checkbox} checked={reviewed} onChange={setReviewed} className="mt-0.5" />
          <span>I read this plan, and I am authorized to test this target.</span>
        </label>
        <Button
          size="lg"
          className="w-full"
          disabled={!reviewed || approve.isPending}
          onClick={() => approve.mutate([engagement.id, plan.digest, reviewed])}
        >
          {approve.isPending ? "Checking and starting…" : "Approve and start testing"}
        </Button>
        <ErrorNotice error={approve.error} />
      </div>
    </motion.section>
  );
}

function Row({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div className="flex justify-between gap-4">
      <dt className="text-muted-foreground">{label}</dt>
      <dd className="min-w-0 text-right break-words">{children}</dd>
    </div>
  );
}
