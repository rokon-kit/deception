import { RefreshCw, Search } from "lucide-react";
import { Suspense, lazy, useDeferredValue, useState } from "react";
import { useSearchParams } from "react-router";
import type { Finding } from "@/bindings/Finding";
import type { Severity } from "@/bindings/Severity";
import { SeverityBadge } from "@/components/badges";
import { EmptyState, ErrorNotice, Loading, PageHeader } from "@/components/feedback";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/form";
import { Select } from "@/components/ui/select";
import { Tabs } from "@/components/ui/tabs";
import { api } from "@/lib/ipc";
import { SEVERITIES, formatDateTime, humanize } from "@/lib/labels";
import { useAction, useEngagements, useFindings, useGraph } from "@/lib/queries";
import { cn } from "@/lib/utils";

const AttackGraph = lazy(() => import("@/components/AttackGraph"));
const ALL = "all";
const SOURCE = { workspace: "Finding report", neo4j: "Knowledge graph", mcp: "SARIF export" };

export function Findings() {
  const [params, setParams] = useSearchParams();
  const [query, setQuery] = useState("");
  const [tab, setTab] = useState("list");
  const engagementId = params.get("engagement");
  const severities = params.getAll("severity").filter((value): value is Severity => SEVERITIES.some((s) => s === value));
  const engagements = useEngagements();
  const ran = engagements.data?.filter((engagement) => engagement.execution_started_at) ?? [];
  const findings = useFindings({ query: useDeferredValue(query), severities, engagement_id: engagementId });
  const sync = useAction(api.syncFindings);

  const change = (engagement: string | null, chosen: Severity[]) => {
    const next = new URLSearchParams(chosen.map((severity) => ["severity", severity]));
    if (engagement) next.set("engagement", engagement);
    setParams(next, { replace: true });
  };
  const filtered = query !== "" || severities.length > 0 || engagementId !== null;

  return (
    <>
      <PageHeader
        title="Findings"
        actions={
          engagementId && (
            <Button variant="outline" disabled={sync.isPending} onClick={() => sync.mutate([engagementId])}>
              <RefreshCw className={cn(sync.isPending && "animate-spin")} /> Read from Decepticon
            </Button>
          )
        }
      />
      <div className="mb-5 flex flex-wrap items-center gap-3">
        <div className="relative w-72">
          <Search className="absolute top-3.5 left-3.5 size-4 text-muted-foreground" aria-hidden />
          <Input
            type="search"
            aria-label="Search findings"
            placeholder="Search all findings"
            className="pl-10"
            value={query}
            onChange={(event) => setQuery(event.target.value)}
          />
        </div>
        <Select
          aria-label="Engagement"
          className="w-64"
          value={engagementId ?? ALL}
          onChange={(value) => change(value === ALL ? null : value, severities)}
          options={[
            { value: ALL, label: "All engagements" },
            ...ran.map((e) => ({ value: e.id, label: e.scope_name, detail: formatDateTime(e.created_at) })),
          ]}
        />
        <fieldset className="flex flex-wrap gap-1.5">
          <legend className="sr-only">Severity</legend>
          {SEVERITIES.map((severity) => (
            <label
              key={severity}
              className="cursor-pointer rounded-full border-2 border-transparent transition-colors hover:border-input/50 has-checked:border-foreground has-focus-visible:outline-2 has-focus-visible:outline-ring"
            >
              <input
                type="checkbox"
                className="sr-only"
                checked={severities.includes(severity)}
                onChange={(event) =>
                  change(engagementId, event.target.checked ? [...severities, severity] : severities.filter((s) => s !== severity))
                }
              />
              <SeverityBadge severity={severity} />
            </label>
          ))}
        </fieldset>
      </div>
      <ErrorNotice error={sync.error ?? findings.error} className="mb-5" />
      <Tabs
        aria-label="View"
        value={tab}
        onChange={setTab}
        tabs={[
          {
            value: "list",
            label: "List",
            content: findings.data ? <FindingList findings={findings.data} filtered={filtered} /> : <Loading />,
          },
          {
            value: "graph",
            label: "Graph",
            content: engagementId ? (
              <GraphTab id={engagementId} />
            ) : (
              <EmptyState title="Choose an engagement">
                The graph shows how hosts, services and vulnerabilities of one engagement connect.
              </EmptyState>
            ),
          },
        ]}
      />
    </>
  );
}

function FindingList({ findings, filtered }: { findings: Finding[]; filtered: boolean }) {
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const selected = findings.find((finding) => finding.id === selectedId) ?? findings[0];
  if (!selected) {
    return filtered ? (
      <EmptyState title="No findings match">Try fewer filters or a different word.</EmptyState>
    ) : (
      <EmptyState title="No findings yet">Findings appear here while an engagement runs.</EmptyState>
    );
  }
  return (
    <div className="grid items-start gap-6 lg:grid-cols-[minmax(0,1fr)_minmax(0,1.15fr)]">
      <ul className="max-h-[calc(100vh-18rem)] divide-y overflow-y-auto rounded-lg border bg-card shadow-lift" aria-label="Findings">
        {findings.map((finding) => (
          <li key={finding.id}>
            <button
              type="button"
              aria-current={finding.id === selected.id}
              onClick={() => setSelectedId(finding.id)}
              className="block w-full border-l-4 border-transparent py-4 pr-5 pl-4 text-left transition-colors hover:bg-raised aria-current:border-primary aria-current:bg-soft/50"
            >
              <span className="flex items-center justify-between gap-3">
                <SeverityBadge severity={finding.severity} />
                <span className="truncate text-xs text-muted-foreground">{finding.engagement_name}</span>
              </span>
              <span className="mt-2 block font-medium break-words">{finding.title}</span>
              {finding.asset && (
                <span className="mt-0.5 block truncate font-mono text-xs text-muted-foreground">{finding.asset}</span>
              )}
            </button>
          </li>
        ))}
      </ul>
      <FindingDetail finding={selected} />
    </div>
  );
}

function FindingDetail({ finding }: { finding: Finding }) {
  const facts = [
    ["Where", finding.asset],
    ["Verification", humanize(finding.verification)],
    ["CWE", finding.cwe],
    ["CVE", finding.cve],
    ["Engagement", finding.engagement_name],
    ["First seen", formatDateTime(finding.first_seen)],
    ["Source", SOURCE[finding.source]],
  ].filter(([, value]) => value);
  return (
    <article className="space-y-6 rounded-lg border bg-card p-7 shadow-lift lg:sticky lg:top-6">
      <header>
        <SeverityBadge severity={finding.severity} />
        <h2 className="mt-3 text-xl font-semibold break-words">{finding.title}</h2>
      </header>
      <dl className="grid grid-cols-[7rem_1fr] gap-y-1.5 text-sm">
        {facts.map(([label, value]) => (
          <div key={label} className="contents">
            <dt className="text-muted-foreground">{label}</dt>
            <dd className={cn("min-w-0 break-words", label === "Where" && "font-mono text-[0.8125rem] leading-5")}>{value}</dd>
          </div>
        ))}
      </dl>
      <Section title="Description" text={finding.description} />
      {finding.evidence && (
        <section>
          <h3 className="mb-1.5 text-sm font-semibold">Evidence</h3>
          <pre className="max-h-72 overflow-auto rounded-md bg-background p-4 font-mono text-xs whitespace-pre-wrap">{finding.evidence}</pre>
        </section>
      )}
      <Section title="Remediation" text={finding.remediation || "Decepticon gave no advice. The report adds general guidance."} />
    </article>
  );
}

function Section({ title, text }: { title: string; text: string }) {
  if (!text) return null;
  return (
    <section>
      <h3 className="mb-1.5 text-sm font-semibold">{title}</h3>
      <p className="text-sm leading-relaxed break-words whitespace-pre-wrap">{text}</p>
    </section>
  );
}

function GraphTab({ id }: { id: string }) {
  const { data, error } = useGraph(id);
  if (error) return <ErrorNotice error={error} />;
  if (!data) return <Loading />;
  return (
    <>
      {data.stale_reason && (
        <p className="mb-3 rounded-md bg-waiting-soft px-4 py-3 text-sm text-waiting-ink" role="status">
          Showing the last saved copy. {data.stale_reason}.
        </p>
      )}
      {data.graph.nodes.length === 0 ? (
        <EmptyState title="The knowledge graph is empty">
          Decepticon has not recorded any hosts or services for this engagement.
        </EmptyState>
      ) : (
        <Suspense fallback={<Loading />}>
          <AttackGraph graph={data.graph} />
        </Suspense>
      )}
    </>
  );
}
