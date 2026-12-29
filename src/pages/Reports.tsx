import { Download } from "lucide-react";
import { useMemo } from "react";
import { Link, useSearchParams } from "react-router";
import { StatusBadge } from "@/components/badges";
import { EmptyState, ErrorNotice, Loading, PageHeader } from "@/components/feedback";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { api } from "@/lib/ipc";
import { formatDateTime } from "@/lib/labels";
import { useAction, useEngagements, useReport } from "@/lib/queries";
import { type ReportBlock, parseReport } from "@/lib/reportBlocks";

export function Reports() {
  const { data, error } = useEngagements();
  const [params, setParams] = useSearchParams();
  if (error) return <ErrorNotice error={error} />;
  if (!data) return <Loading />;
  const reportable = data.filter((engagement) => engagement.execution_started_at);
  const selected = reportable.find((engagement) => engagement.id === params.get("engagement")) ?? reportable[0];
  if (!selected) {
    return (
      <>
        <PageHeader title="Reports" />
        <Card>
          <EmptyState title="No reports yet" action={<Button asChild><Link to="/new">New engagement</Link></Button>}>
            Every engagement that ran gets a report with its findings and remediation advice.
          </EmptyState>
        </Card>
      </>
    );
  }
  return (
    <>
      <PageHeader title="Reports" actions={<Export id={selected.id} />} />
      <div className="grid items-start gap-6 lg:grid-cols-[17rem_1fr]">
        <ul className="divide-y overflow-hidden rounded-lg border bg-card shadow-lift" aria-label="Engagements">
          {reportable.map((engagement) => (
            <li key={engagement.id}>
              <button
                type="button"
                aria-current={engagement.id === selected.id}
                onClick={() => setParams({ engagement: engagement.id }, { replace: true })}
                className="block w-full border-l-4 border-transparent py-4 pr-4 pl-4 text-left text-sm transition-colors hover:bg-raised aria-current:border-primary aria-current:bg-soft/50"
              >
                <span className="block truncate font-semibold">{engagement.scope_name}</span>
                <span className="mt-0.5 mb-2 block text-xs text-muted-foreground">{formatDateTime(engagement.created_at)}</span>
                <StatusBadge status={engagement.status} />
              </button>
            </li>
          ))}
        </ul>
        <Preview id={selected.id} />
      </div>
    </>
  );
}

function Export({ id }: { id: string }) {
  const save = useAction(api.exportReport);
  return (
    <div className="flex flex-col items-end gap-2">
      <div className="flex gap-2">
        <Button variant="outline" disabled={save.isPending} onClick={() => save.mutate([id, "markdown"])}>
          <Download /> Markdown
        </Button>
        <Button disabled={save.isPending} onClick={() => save.mutate([id, "pdf"])}>
          <Download /> PDF
        </Button>
      </div>
      {save.data && (
        <p className="max-w-md text-right text-xs break-all text-muted-foreground" role="status">
          Saved to {save.data}
        </p>
      )}
      <ErrorNotice error={save.error} />
    </div>
  );
}

function Preview({ id }: { id: string }) {
  const { data, error } = useReport(id);
  const blocks = useMemo(() => (data === undefined ? [] : parseReport(data)), [data]);
  if (error) return <ErrorNotice error={error} />;
  if (data === undefined) return <Loading />;
  return (
    <article className="min-w-0 space-y-3.5 rounded-lg border bg-card px-10 py-9 shadow-lift text-sm leading-relaxed" aria-label="Report preview">
      {blocks.map((block, index) => (
        <Block key={index} block={block} />
      ))}
    </article>
  );
}

function Block({ block }: { block: ReportBlock }) {
  switch (block.type) {
    case "heading":
      if (block.level === 1) return <h2 className="text-2xl font-bold tracking-tight">{block.text}</h2>;
      if (block.level === 2) return <h3 className="border-b pt-4 pb-1.5 text-base font-semibold">{block.text}</h3>;
      return <h4 className="pt-3 font-semibold break-words">{block.text}</h4>;
    case "label":
      return <p className="font-medium text-muted-foreground">{block.text}</p>;
    case "note":
      return <p className="border-l-2 pl-3 text-muted-foreground">{block.text}</p>;
    case "paragraph":
      return <p className="max-w-[75ch] break-words whitespace-pre-wrap">{block.text}</p>;
    case "code":
      return <pre className="overflow-x-auto rounded-md bg-background p-3 font-mono text-xs whitespace-pre-wrap">{block.text}</pre>;
    case "fields":
      return (
        <dl className="grid grid-cols-[9rem_1fr] gap-y-1">
          {block.fields.map(([name, value]) => (
            <div key={name} className="contents">
              <dt className="text-muted-foreground">{name}</dt>
              <dd className="min-w-0 break-words">{value}</dd>
            </div>
          ))}
        </dl>
      );
    case "table": {
      const [header = [], ...rows] = block.rows;
      return (
        <table className="w-full text-left">
          <thead className="text-muted-foreground">
            <tr>
              {header.map((cell) => (
                <th key={cell} className="py-1.5 pr-4 font-normal">
                  {cell}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {rows.map((row, index) => (
              <tr key={index} className="border-t align-top">
                {row.map((cell, column) => (
                  <td key={column} className="py-1.5 pr-4 break-words">
                    {cell}
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      );
    }
  }
}
