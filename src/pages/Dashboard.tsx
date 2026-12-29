import { ArrowRight, Plus } from "lucide-react";
import type { ReactNode } from "react";
import { Link } from "react-router";
import { StatusBadge } from "@/components/badges";
import { FindingsOverTime } from "@/components/charts/FindingsOverTime";
import { SeverityBars } from "@/components/charts/SeverityBars";
import { EmptyState, ErrorNotice, Loading, PageHeader } from "@/components/feedback";
import { Button } from "@/components/ui/button";
import { Card, CardTitle } from "@/components/ui/card";
import { formatDateTime } from "@/lib/labels";
import { useDashboard } from "@/lib/queries";

function Stat({ label, value, to, note }: { label: string; value: number; to: string; note?: ReactNode }) {
  return (
    <Link to={to} className="rounded-lg border bg-card p-5 transition-colors hover:border-input">
      <p className="text-sm text-muted-foreground">{label}</p>
      <p className="mt-1.5 text-3xl font-semibold tracking-tight">{value}</p>
      <p className="mt-1 min-h-5 text-sm text-muted-foreground">{note}</p>
    </Link>
  );
}

export function Dashboard() {
  const { data, error } = useDashboard();
  if (error) return <ErrorNotice error={error} />;
  if (!data) return <Loading />;
  const count = (severity: string) => data.findings_by_severity.find((entry) => entry.severity === severity)?.count ?? 0;
  const total = data.findings_by_severity.reduce((sum, entry) => sum + entry.count, 0);
  const urgent = count("critical") + count("high");
  const waiting = data.recent_engagements.find(({ status }) => status === "plan_ready" || status === "plan_input");
  const start = (
    <Button asChild>
      <Link to="/new">
        <Plus /> New engagement
      </Link>
    </Button>
  );

  if (data.approved_scopes === 0 && data.recent_engagements.length === 0) {
    return (
      <>
        <PageHeader title="Dashboard" />
        <Card>
          <EmptyState
            title="Start by approving a target"
            action={
              <Button asChild>
                <Link to="/settings">Add an approved scope</Link>
              </Button>
            }
          >
            Decepticon can only be pointed at targets on your approved list. Add one with the contract or ticket that
            authorizes testing it.
          </EmptyState>
        </Card>
      </>
    );
  }

  return (
    <>
      <PageHeader title="Dashboard" actions={start} />
      {waiting && (
        <Link
          to={`/engagements/${waiting.id}`}
          className="mb-5 flex items-center justify-between gap-4 rounded-lg border-2 border-waiting bg-waiting/10 px-5 py-4"
        >
          <span>
            <span className="font-medium">
              {waiting.status === "plan_ready" ? "A plan is waiting for your review" : "The planner is waiting for your answer"}
            </span>
            <span className="block text-sm text-muted-foreground">
              {waiting.scope_name}, {waiting.target}
            </span>
          </span>
          <ArrowRight className="size-5" aria-hidden />
        </Link>
      )}
      <div className="grid gap-4 md:grid-cols-3">
        <Stat
          label="Active engagements"
          value={data.active_engagements}
          to="/active"
          note={data.awaiting_review > 0 ? `${data.awaiting_review} waiting for you` : undefined}
        />
        <Stat label="Approved scopes" value={data.approved_scopes} to="/settings" />
        <Stat
          label="Findings"
          value={total}
          to="/findings"
          note={urgent > 0 ? `${urgent} critical or high` : undefined}
        />
      </div>
      <div className="mt-4 grid gap-4 lg:grid-cols-[1.7fr_1fr]">
        <FindingsOverTime data={data.findings_over_time} />
        <SeverityBars counts={data.findings_by_severity} />
      </div>
      <Card className="mt-4">
        <CardTitle>Recent engagements</CardTitle>
        {data.recent_engagements.length === 0 ? (
          <EmptyState title="No engagements yet" action={start}>
            Pick an approved scope and describe what you want to find out.
          </EmptyState>
        ) : (
          <ul className="mt-2 divide-y">
            {data.recent_engagements.map((engagement) => (
              <li key={engagement.id}>
                <Link
                  to={`/engagements/${engagement.id}`}
                  className="grid grid-cols-[10rem_1fr_auto] items-center gap-4 py-3 text-sm hover:bg-raised"
                >
                  <StatusBadge status={engagement.status} />
                  <span className="min-w-0">
                    <span className="block truncate font-medium">{engagement.scope_name}</span>
                    <span className="block truncate text-muted-foreground">{engagement.goal}</span>
                  </span>
                  <span className="text-muted-foreground">{formatDateTime(engagement.created_at)}</span>
                </Link>
              </li>
            ))}
          </ul>
        )}
      </Card>
    </>
  );
}
