import type { Meta, StoryObj } from "@storybook/react-vite";
import type { Severity } from "@/bindings/Severity";
import AttackGraph from "@/components/AttackGraph";
import { FindingsOverTime } from "@/components/charts/FindingsOverTime";
import { SeverityBars } from "@/components/charts/SeverityBars";
import { SEVERITIES } from "@/lib/labels";
import { daysAgo, graph } from "@/mock/data";

const entry = (days: number, severity: Severity, count: number) => ({ day: daysAgo(days).slice(0, 10), severity, count });

const meta: Meta = { title: "Charts" };
export default meta;

export const OverTime: StoryObj = {
  render: () => (
    <div className="max-w-2xl">
      <FindingsOverTime
        data={[entry(2, "critical", 1), entry(2, "high", 3), entry(2, "medium", 4), entry(2, "low", 6), entry(2, "info", 2), entry(3, "high", 2), entry(9, "low", 5), entry(10, "medium", 2)]}
      />
    </div>
  ),
};

export const OverTimeEmpty: StoryObj = { render: () => <div className="max-w-2xl"><FindingsOverTime data={[]} /></div> };

export const BySeverity: StoryObj = {
  render: () => (
    <div className="max-w-md">
      <SeverityBars counts={SEVERITIES.map((severity, index) => ({ severity, count: index * index }))} />
    </div>
  ),
};

export const Graph: StoryObj = { render: () => <AttackGraph graph={graph} /> };
