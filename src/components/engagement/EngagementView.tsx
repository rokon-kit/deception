import { FileText, Pause, Play, Square } from "lucide-react";
import { useEffect, useState } from "react";
import { Link } from "react-router";
import type { Engagement } from "@/bindings/Engagement";
import type { EngagementDetail } from "@/bindings/EngagementDetail";
import { EnvironmentTag, SeverityBadge, StatusBadge } from "@/components/badges";
import { ErrorNotice, Loading, PageHeader } from "@/components/feedback";
import { LogPanel } from "@/components/engagement/LogPanel";
import { PlanGate } from "@/components/engagement/PlanGate";
import { PlanView } from "@/components/engagement/PlanView";
import { PlannerReply } from "@/components/engagement/PlannerReply";
import { Agents, Objectives, PhaseTrack } from "@/components/engagement/Progress";
import { Steps } from "@/components/Steps";
import { Button } from "@/components/ui/button";
import { Card, CardTitle } from "@/components/ui/card";
import { Confirm } from "@/components/ui/dialog";
import { api } from "@/lib/ipc";
import { formatDuration } from "@/lib/labels";
import { isRunning, useAction, useActivity, useEngagement, useFindings } from "@/lib/queries";

export function EngagementView({ id }: { id: string }) {
  const { data, error } = useEngagement(id);
  if (error) return <ErrorNotice error={error} />;
  if (!data) return <Loading />;
  const { engagement } = data;
  return (
    <>
      <PageHeader title={engagement.scope_name} actions={<Controls engagement={engagement} />}>
        <span className="flex flex-wrap items-center gap-x-3 gap-y-1.5">
          <span className="text-foreground">
            <StatusBadge status={engagement.status} />
          </span>
          <span className="font-mono">{engagement.target}</span>
          <EnvironmentTag environment={engagement.environment} />
        </span>
        <span className="mt-2 block max-w-[70ch]">{engagement.goal}</span>
      </PageHeader>
      <Steps engagement={engagement} />
      <Stage detail={data} />
    </>
  );
}

function Stage({ detail: { engagement, plan, approval } }: { detail: EngagementDetail }) {
  switch (engagement.status) {
    case "planning":
      return (
        <Card>
          <CardTitle>Decepticon is writing a plan</CardTitle>
          <p className="mt-1 mb-5 text-sm text-muted-foreground">
            The planner only writes documents and cannot reach the target. You review the plan before anything runs.
          </p>
          <LogPanel id={engagement.id} phase="planning" live />
        </Card>
      );
    case "plan_input":
      return (
        <div className="space-y-5">
          <Card className="border-2 border-waiting bg-waiting-soft">
            <CardTitle>The planner needs an answer</CardTitle>
            <p className="mt-2 max-w-[70ch] whitespace-pre-wrap">{engagement.status_note}</p>
          </Card>
          <PlannerReply id={engagement.id} question={engagement.status_note ?? ""} />
          <LogPanel id={engagement.id} phase="planning" live={false} />
        </div>
      );
    case "plan_ready":
      if (!plan) return <Loading />;
      return (
        <div className="grid items-start gap-6 lg:grid-cols-[1fr_23rem]">
          <PlanView plan={plan} />
          <div className="space-y-5 lg:sticky lg:top-6">
            <PlanGate key={plan.digest} engagement={engagement} plan={plan} />
            <PlannerReply id={engagement.id} question={null} />
          </div>
        </div>
      );
    default:
      return (
        <div className="space-y-6">
          {engagement.status_note && (
            <p className="rounded-md border bg-card px-5 py-3.5 text-sm" role="status">
              {engagement.status_note}
            </p>
          )}
          {engagement.execution_thread_id && <Monitor engagement={engagement} />}
          {!engagement.execution_thread_id && engagement.planning_thread_id && (
            <LogPanel id={engagement.id} phase="planning" live={false} />
          )}
          {plan && (
            <details>
              <summary className="cursor-pointer text-sm font-semibold text-primary-ink">
                {approval ? `Plan approved by ${approval.approved_by}` : "Plan that was not approved"}
              </summary>
              <div className="mt-4">
                <PlanView plan={plan} />
              </div>
            </details>
          )}
        </div>
      );
  }
}

function useNow(ticking: boolean): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!ticking) return undefined;
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, [ticking]);
  return now;
}

function Monitor({ engagement }: { engagement: Engagement }) {
  const live = isRunning(engagement.status);
  const now = useNow(live);
  const { data: activity = { objectives: [], agents: [], current_phase: null } } = useActivity(engagement.id, live);
  const { data: findings = [] } = useFindings({ query: "", severities: [], engagement_id: engagement.id });
  return (
    <>
      <PhaseTrack activity={activity} />
      <div className="grid items-start gap-6 lg:grid-cols-[1fr_20rem]">
        <LogPanel id={engagement.id} phase="execution" live={live} />
        <div className="space-y-5">
          <Agents activity={activity} />
          <Objectives objectives={activity.objectives} />
          <Card>
            <div className="flex items-baseline justify-between">
              <CardTitle>Findings</CardTitle>
              <Link to={`/findings?engagement=${engagement.id}`} className="text-sm font-medium text-primary-ink underline-offset-3 hover:underline">
                See all {findings.length > 0 && findings.length}
              </Link>
            </div>
            {findings.length === 0 && <p className="mt-3 text-sm text-muted-foreground">None recorded so far.</p>}
            <ul className="mt-3 space-y-2.5 text-sm">
              {findings.slice(0, 5).map((finding) => (
                <li key={finding.id}>
                  <SeverityBadge severity={finding.severity} />
                  <p className="mt-1 break-words">{finding.title}</p>
                </li>
              ))}
            </ul>
          </Card>
          {engagement.execution_started_at && (
            <p className="text-sm text-muted-foreground tabular-nums">
              {live ? "Running for" : "Took"} {formatDuration(engagement.execution_started_at, engagement.finished_at, now)}
            </p>
          )}
        </div>
      </div>
    </>
  );
}

function Controls({ engagement: { id, status, execution_thread_id: thread } }: { engagement: Engagement }) {
  const pause = useAction(api.pause);
  const resume = useAction(api.resume);
  const stop = useAction(api.stop);
  const busy = pause.isPending || resume.isPending || stop.isPending;
  return (
    <div className="flex max-w-md flex-col items-end gap-3">
      <div className="flex gap-2">
        {status === "executing" && (
          <Button variant="outline" disabled={busy} onClick={() => pause.mutate([id])}>
            <Pause /> Pause
          </Button>
        )}
        {(status === "paused" || (status === "failed" && thread)) && (
          <Button disabled={busy} onClick={() => resume.mutate([id])}>
            <Play /> Resume
          </Button>
        )}
        {(isRunning(status) || status === "paused") && (
          <Confirm
            trigger={
              <Button variant="destructive" disabled={busy}>
                <Square /> Stop
              </Button>
            }
            title="Stop this engagement?"
            description="Decepticon's run is cancelled and the engagement closes. It cannot be resumed, but its log and findings stay."
            action="Stop engagement"
            onConfirm={() => stop.mutate([id])}
          />
        )}
        {["completed", "failed", "stopped"].includes(status) && (
          <Button asChild variant="outline">
            <Link to={`/reports?engagement=${id}`}>
              <FileText /> Report
            </Link>
          </Button>
        )}
      </div>
      <ErrorNotice error={pause.error ?? resume.error ?? stop.error} />
    </div>
  );
}
