import { Link } from "react-router";
import type { SeverityCount } from "@/bindings/SeverityCount";
import { SeverityBadge } from "@/components/badges";
import { Card, CardTitle } from "@/components/ui/card";
import { SEVERITIES } from "@/lib/labels";

/** Every bar carries its label and value, so it needs no legend or table. */
export function SeverityBars({ counts }: { counts: SeverityCount[] }) {
  const count = (severity: string) => counts.find((entry) => entry.severity === severity)?.count ?? 0;
  const largest = Math.max(1, ...counts.map((entry) => entry.count));
  return (
    <Card>
      <CardTitle>Findings by severity</CardTitle>
      <p className="mt-1 mb-4 text-sm text-muted-foreground">All engagements</p>
      <ul className="space-y-1">
        {SEVERITIES.map((severity) => (
          <li key={severity}>
            <Link
              to={`/findings?severity=${severity}`}
              className="grid grid-cols-[5.5rem_1fr_2rem] items-center gap-3 rounded-sm py-2 transition-colors hover:bg-raised"
            >
              <SeverityBadge severity={severity} plain />
              <span className="h-3">
                {count(severity) > 0 && (
                  <span
                    className="block h-full min-w-1 rounded-r-[4px]"
                    style={{ width: `${(count(severity) / largest) * 100}%`, background: `var(--${severity})` }}
                  />
                )}
              </span>
              <span className="text-right text-sm tabular-nums">{count(severity)}</span>
            </Link>
          </li>
        ))}
      </ul>
    </Card>
  );
}
