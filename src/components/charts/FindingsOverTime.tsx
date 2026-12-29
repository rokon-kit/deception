import { useMemo, useState } from "react";
import { Bar, BarChart, type BarShapeProps, CartesianGrid, Rectangle, ResponsiveContainer, Tooltip, XAxis, YAxis } from "recharts";
import type { DailyFindings } from "@/bindings/DailyFindings";
import type { Severity } from "@/bindings/Severity";
import { Button } from "@/components/ui/button";
import { Card, CardTitle } from "@/components/ui/card";
import { SEVERITIES, SEVERITY_LABEL } from "@/lib/labels";

const DAY_MS = 86_400_000;
const dayLabel = new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "short", timeZone: "UTC" });

export type DayRow = { day: string; label: string; total: number } & Record<Severity, number>;

/** One row per day, including days without findings, so that time is to scale. */
export function toDailyRows(data: DailyFindings[], days: number, today = Date.now()): DayRow[] {
  const rows = new Map<string, DayRow>();
  for (let offset = days - 1; offset >= 0; offset -= 1) {
    const date = new Date(today - offset * DAY_MS);
    const day = date.toISOString().slice(0, 10);
    rows.set(day, { day, label: dayLabel.format(date), total: 0, critical: 0, high: 0, medium: 0, low: 0, info: 0 });
  }
  for (const { day, severity, count } of data) {
    const row = rows.get(day);
    if (!row) continue;
    row[severity] += count;
    row.total += count;
  }
  return [...rows.values()];
}

/** Only the top of a stack is rounded, and which segment that is varies by day. */
function Segment({ severity, ...shape }: BarShapeProps & { severity: Severity }) {
  const row = shape.payload as DayRow;
  const isTop = SEVERITIES.slice(SEVERITIES.indexOf(severity) + 1).every((above) => row[above] === 0);
  const { x, y, width, height } = shape;
  // The missing 2px are the gap to the segment above.
  return (
    <Rectangle
      x={x}
      y={isTop ? y : y + 2}
      width={width}
      height={Math.max(0, isTop ? height : height - 2)}
      radius={isTop ? [4, 4, 0, 0] : 0}
      fill={`var(--${severity})`}
    />
  );
}

function DayTooltip({ row }: { row: DayRow }) {
  return (
    <div className="rounded-md border bg-card px-3 py-2 text-xs shadow-lg">
      <p className="mb-1.5 text-muted-foreground">{row.label}</p>
      {SEVERITIES.filter((severity) => row[severity] > 0).map((severity) => (
        <p key={severity} className="flex items-center gap-2 leading-5">
          <span className="h-0.5 w-3" style={{ background: `var(--${severity})` }} />
          <span className="font-semibold tabular-nums">{row[severity]}</span>
          <span className="text-muted-foreground">{SEVERITY_LABEL[severity]}</span>
        </p>
      ))}
      {row.total === 0 && <p>No findings</p>}
    </div>
  );
}

export function FindingsOverTime({ data, days = 30 }: { data: DailyFindings[]; days?: number }) {
  const [asTable, setAsTable] = useState(false);
  const rows = useMemo(() => toDailyRows(data, days), [data, days]);
  const shown = SEVERITIES.filter((severity) => rows.some((row) => row[severity] > 0));
  const found = rows.filter((row) => row.total > 0);
  return (
    <Card>
      <div className="flex items-start justify-between">
        <div>
          <CardTitle>New findings per day</CardTitle>
          <p className="mt-1 text-sm text-muted-foreground">Last {days} days, all engagements</p>
        </div>
        {found.length > 0 && (
          <Button variant="ghost" size="sm" onClick={() => setAsTable(!asTable)}>
            {asTable ? "Show chart" : "Show table"}
          </Button>
        )}
      </div>
      {found.length === 0 ? (
        <p className="py-20 text-center text-sm text-muted-foreground">No findings in this period.</p>
      ) : asTable ? (
        <div className="mt-4 max-h-64 overflow-y-auto">
          <table className="w-full text-sm tabular-nums">
            <thead className="text-left text-muted-foreground">
              <tr>
                <th className="py-1.5 font-normal">Day</th>
                {shown.map((severity) => (
                  <th key={severity} className="py-1.5 text-right font-normal">
                    {SEVERITY_LABEL[severity]}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {found.map((row) => (
                <tr key={row.day} className="border-t">
                  <td className="py-1.5">{row.label}</td>
                  {shown.map((severity) => (
                    <td key={severity} className="py-1.5 text-right">
                      {row[severity]}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      ) : (
        <>
          <ul className="mt-3 flex flex-wrap gap-x-4 gap-y-1 text-xs text-muted-foreground">
            {shown.map((severity) => (
              <li key={severity} className="flex items-center gap-1.5">
                <span className="size-2.5 rounded-xs" style={{ background: `var(--${severity})` }} />
                {SEVERITY_LABEL[severity]}
              </li>
            ))}
          </ul>
          <div className="mt-3 h-56" role="img" aria-label={`New findings per day, ${found.length} days with findings`}>
            <ResponsiveContainer width="100%" height="100%">
              <BarChart data={rows} margin={{ top: 4, right: 0, bottom: 0, left: -28 }}>
                <CartesianGrid vertical={false} stroke="var(--grid)" />
                <XAxis
                  dataKey="label"
                  tickLine={false}
                  axisLine={{ stroke: "var(--input)" }}
                  tick={{ fill: "var(--muted-foreground)", fontSize: 12 }}
                  minTickGap={40}
                />
                <YAxis
                  allowDecimals={false}
                  tickLine={false}
                  axisLine={false}
                  tick={{ fill: "var(--muted-foreground)", fontSize: 12 }}
                />
                <Tooltip
                  cursor={{ fill: "var(--raised)" }}
                  isAnimationActive={false}
                  content={({ active, payload }) => {
                    const row = payload[0]?.payload as DayRow | undefined;
                    return active && row ? <DayTooltip row={row} /> : null;
                  }}
                />
                {/* Bottom to top, so the most severe findings sit on the baseline. */}
                {SEVERITIES.map((severity) => (
                  <Bar
                    key={severity}
                    dataKey={severity}
                    stackId="day"
                    maxBarSize={24}
                    isAnimationActive={false}
                    shape={(shape: BarShapeProps) => <Segment {...shape} severity={severity} />}
                  />
                ))}
              </BarChart>
            </ResponsiveContainer>
          </div>
        </>
      )}
    </Card>
  );
}
