import { Activity, ArrowRight, type LucideIcon, Plus, ShieldAlert, Target } from "lucide-react";
import type { ReactNode } from "react";
import { Link } from "react-router";
import { StatusBadge } from "@/components/badges";
import { FindingsOverTime } from "@/components/charts/FindingsOverTime";
import { SeverityBars } from "@/components/charts/SeverityBars";
import { ErrorNotice, Loading, PageHeader } from "@/components/feedback";
import { GetStarted } from "@/components/GetStarted";
import { Button } from "@/components/ui/button";
import { Card, CardTitle } from "@/components/ui/card";
import { formatDateTime } from "@/lib/labels";
import { useDashboard } from "@/lib/queries";

interface StatProps {
  icon: LucideIcon;
  label: string;
  value: number;
  to: string;
  note?: ReactNode;
}

function Stat({ icon: Icon, label, value, to, note }: StatProps) {
  return (
    <Link
      to={to}
      className="group flex items-start justify-between rounded-lg border bg-card p-6 shadow-lift transition duration-200 ease-out hover:-translate-y-0.5 hover:border-primary/50"
    >
      <span>
        <span className="block text-sm font-medium text-muted-foreground">{label}</span>
        <span className="mt-1 block text-4xl font-bold tracking-tight">{value}</span>
        <span className="mt-1 block min-h-5 text-sm text-muted-foreground">{note}</span>
      </span>
      <span className="flex size-11 items-center justify-center rounded-md bg-soft text-primary-ink" aria-hidden>
        <Icon className="size-5" />
      </span>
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

  if (data.recent_engagements.length === 0) {
    return (
      <>
        <PageHeader title="Dashboard" />
        <GetStarted approvedScopes={data.approved_scopes} />
      </>
    );
  }

  return (
    <>
      <PageHeader title="Dashboard" actions={start} />
      {waiting && (
        <Link
          to={`/engagements/${waiting.id}`}
          className="group mb-5 flex items-center justify-between gap-4 rounded-lg border-2 border-waiting bg-waiting-soft px-6 py-5"
        >
          <span>
            <span className="text-lg font-semibold">
              {waiting.status === "plan_ready" ? "A plan is waiting for your review" : "The planner is waiting for your answer"}
            </span>
            <span className="block text-sm text-muted-foreground">
              {waiting.scope_name}, {waiting.target}
            </span>
          </span>
          <ArrowRight className="size-5 transition-transform duration-200 ease-out group-hover:translate-x-1" aria-hidden />
        </Link>
      )}
      <div className="grid gap-5 md:grid-cols-3">
        <Stat
          icon={Activity}
          label="Active engagements"
          value={data.active_engagements}
          to="/active"
          note={data.awaiting_review > 0 ? `${data.awaiting_review} waiting for you` : undefined}
        />
        <Stat icon={Target} label="Approved scopes" value={data.approved_scopes} to="/settings" />
        <Stat
          icon={ShieldAlert}
          label="Findings"
          value={total}
          to="/findings"
          note={urgent > 0 ? `${urgent} critical or high` : undefined}
        />
      </div>
      <div className="mt-5 grid gap-5 lg:grid-cols-[1.7fr_1fr]">
        <FindingsOverTime data={data.findings_over_time} />
        <SeverityBars counts={data.findings_by_severity} />
      </div>
      <Card className="mt-5">
        <CardTitle>Recent engagements</CardTitle>
        <ul className="mt-2 divide-y">
          {data.recent_engagements.map((engagement) => (
            <li key={engagement.id}>
              <Link
                to={`/engagements/${engagement.id}`}
                className="-mx-3 grid grid-cols-[10.5rem_1fr_auto] items-center gap-4 rounded-sm px-3 py-3.5 text-sm transition-colors hover:bg-raised"
              >
                <StatusBadge status={engagement.status} />
                <span className="min-w-0">
                  <span className="block truncate font-semibold">{engagement.scope_name}</span>
                  <span className="block truncate text-muted-foreground">{engagement.goal}</span>
                </span>
                <span className="text-muted-foreground">{formatDateTime(engagement.created_at)}</span>
              </Link>
            </li>
          ))}
        </ul>
      </Card>
    </>
  );
}
