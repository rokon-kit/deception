import { ChevronRight } from "lucide-react";
import type { Plan } from "@/bindings/Plan";
import { Card, CardTitle } from "@/components/ui/card";
import { humanize } from "@/lib/labels";
import { DOCUMENTS, enforcedScope, isEmptyValue, isRecord, missingCharacters } from "@/lib/plan";

/** Shows any JSON value as readable text. Plan documents vary between versions. */
function Value({ value }: { value: unknown }) {
  if (isEmptyValue(value)) return <span className="text-muted-foreground">Not stated</span>;
  if (typeof value === "boolean") return value ? "Yes" : "No";
  if (typeof value === "string" || typeof value === "number") {
    return <span className="break-words whitespace-pre-wrap">{value}</span>;
  }
  if (Array.isArray(value)) {
    const plain = value.every((item) => !isRecord(item) && !Array.isArray(item));
    return (
      <ul className={plain ? "list-disc space-y-1 pl-4" : "space-y-3"}>
        {value.map((item: unknown, index) => (
          <li key={index} className={plain ? undefined : "border-l-2 pl-3"}>
            <Value value={item} />
          </li>
        ))}
      </ul>
    );
  }
  return isRecord(value) ? <Fields record={value} /> : JSON.stringify(value);
}

function Fields({ record }: { record: Record<string, unknown> }) {
  return (
    <dl className="space-y-2.5">
      {Object.entries(record).map(([key, value]) => (
        <div key={key} className="grid gap-x-4 sm:grid-cols-[11rem_1fr]">
          <dt className="text-muted-foreground">{humanize(key)}</dt>
          <dd className="min-w-0">
            <Value value={value} />
          </dd>
        </div>
      ))}
    </dl>
  );
}

function Targets({ label, targets, empty }: { label: string; targets: string[]; empty: string }) {
  return (
    <div>
      <h3 className="text-sm font-medium text-muted-foreground">{label}</h3>
      {targets.length === 0 ? (
        <p className="mt-1 text-sm">{empty}</p>
      ) : (
        <ul className="mt-1 space-y-0.5 font-mono text-sm break-all">
          {targets.map((target) => (
            <li key={target}>{target}</li>
          ))}
        </ul>
      )}
    </div>
  );
}

export function PlanView({ plan }: { plan: Plan }) {
  const { content } = plan;
  const { allowed, excluded } = enforcedScope(content);
  const missing = missingCharacters(content.narrative);
  const order = Object.keys(DOCUMENTS);
  const documents = [...content.documents].sort((a, b) => order.indexOf(a.name) - order.indexOf(b.name));
  return (
    <div className="space-y-5">
      <Card>
        <CardTitle>What Decepticon proposes</CardTitle>
        <p className="mt-3 max-w-[70ch] leading-relaxed break-words whitespace-pre-wrap">
          {content.narrative || "The planner wrote no summary. Read the documents below."}
        </p>
        {missing > 0 && (
          <p role="alert" className="mt-4 rounded-md bg-waiting-soft p-3.5 text-sm">
            This summary is incomplete: Decepticon left out its last {missing.toLocaleString("en")} characters. Ask for a
            shorter one, or read the documents below, which are complete.
          </p>
        )}
      </Card>
      <Card>
        <CardTitle>What it can reach</CardTitle>
        <p className="mt-1 mb-4 text-sm text-muted-foreground">Decepticon&apos;s runtime enforces these rules.</p>
        <div className="grid gap-5 sm:grid-cols-2">
          <Targets label="Allowed" targets={allowed} empty="Nothing is listed." />
          <Targets label="Excluded" targets={excluded} empty="No exclusions." />
        </div>
      </Card>
      <Card className="overflow-hidden p-0">
        <div className="px-6 pt-6 pb-4">
          <CardTitle>Planning documents</CardTitle>
          <p className="mt-1 text-sm text-muted-foreground">
            {content.published
              ? "Decepticon checked this set as complete and consistent."
              : "Decepticon has not validated this set as complete, so read each document with care."}
          </p>
        </div>
        {documents.map((document) => {
          const known = DOCUMENTS[document.name];
          return (
            <details key={document.name} className="group border-t">
              <summary className="flex cursor-pointer list-none items-center gap-3 px-6 py-3.5 transition-colors hover:bg-raised">
                <ChevronRight className="size-4 text-muted-foreground transition-transform group-open:rotate-90" aria-hidden />
                <span className="text-sm font-semibold">{known?.title ?? document.name}</span>
                <span className="hidden text-sm text-muted-foreground md:inline">{known?.about}</span>
                {!document.from_this_run && (
                  <span className="ml-auto rounded-full bg-waiting-soft px-2.5 py-0.5 text-xs font-medium text-waiting-ink">Written before this engagement</span>
                )}
              </summary>
              <div className="px-6 pt-1 pb-6 pl-13 text-sm">
                <Value value={document.content} />
              </div>
            </details>
          );
        })}
        {documents.length === 0 && (
          <p className="border-t px-6 py-4 text-sm text-muted-foreground">The planner left no documents in the workspace.</p>
        )}
      </Card>
    </div>
  );
}
