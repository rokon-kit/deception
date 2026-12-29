import { useInfiniteQuery } from "@tanstack/react-query";
import { ShieldCheck } from "lucide-react";
import type { AuditEntry } from "@/bindings/AuditEntry";
import { EmptyState, ErrorNotice, Loading } from "@/components/feedback";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { api } from "@/lib/ipc";
import { formatDateTime, humanize } from "@/lib/labels";
import { keys, useAction } from "@/lib/queries";
import { cn } from "@/lib/utils";

export function AuditLog() {
  const log = useInfiniteQuery({
    queryKey: keys.audit,
    queryFn: ({ pageParam }) => api.listAudit(pageParam),
    initialPageParam: null as number | null,
    getNextPageParam: (page: AuditEntry[]) => {
      const oldest = page.at(-1)?.seq;
      return oldest !== undefined && oldest > 1 ? oldest : undefined;
    },
  });
  const verify = useAction(api.verifyAudit);
  if (log.error) return <ErrorNotice error={log.error} />;
  if (!log.data) return <Loading />;
  const entries = log.data.pages.flat();
  return (
    <>
      <div className="mb-4 flex items-center justify-between gap-4">
        <p className="max-w-[60ch] text-sm text-muted-foreground">
          Entries are never edited or removed. Each one carries a hash of the one before it, so later changes to the file
          show up.
        </p>
        <Button variant="outline" disabled={verify.isPending} onClick={() => verify.mutate([])}>
          <ShieldCheck /> Verify log
        </Button>
      </div>
      {verify.data && (
        <p
          role="status"
          className={cn("mb-4 rounded-md px-5 py-3.5 text-sm font-medium", verify.data.intact ? "bg-soft" : "bg-danger-soft text-danger")}
        >
          {verify.data.intact
            ? `All ${verify.data.entries} entries are intact.`
            : `The log was changed outside this application. The first damaged entry is ${verify.data.first_bad_seq ?? "unknown"}.`}
        </p>
      )}
      <ErrorNotice error={verify.error} className="mb-4" />
      <Card className="overflow-hidden p-0">
        {entries.length === 0 && <EmptyState title="The log is empty">Changes and engagements are recorded here.</EmptyState>}
        <ol className="divide-y text-sm">
          {entries.map((entry) => (
            <li key={entry.seq}>
              <details>
                <summary className="grid cursor-pointer list-none grid-cols-[3rem_10.5rem_7rem_1fr] gap-3 px-6 py-3 transition-colors hover:bg-raised">
                  <span className="text-muted-foreground tabular-nums">{entry.seq}</span>
                  <time className="text-muted-foreground" dateTime={entry.at}>
                    {formatDateTime(entry.at)}
                  </time>
                  <span className="truncate">{entry.actor}</span>
                  <span className="break-words">{entry.summary}</span>
                </summary>
                <div className="space-y-2 bg-background px-6 py-4 font-mono text-xs break-all">
                  <p>{humanize(entry.action)}</p>
                  <pre className="whitespace-pre-wrap">{pretty(entry.detail)}</pre>
                  <p className="text-muted-foreground">SHA-256 {entry.hash}</p>
                </div>
              </details>
            </li>
          ))}
        </ol>
      </Card>
      {log.hasNextPage && (
        <Button variant="outline" className="mt-4" disabled={log.isFetchingNextPage} onClick={() => void log.fetchNextPage()}>
          Show older entries
        </Button>
      )}
    </>
  );
}

function pretty(json: string): string {
  try {
    return JSON.stringify(JSON.parse(json), null, 2);
  } catch {
    return json;
  }
}
