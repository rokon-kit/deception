import type { Meta, StoryObj } from "@storybook/react-vite";
import type { EngagementStatus } from "@/bindings/EngagementStatus";
import type { Environment } from "@/bindings/Environment";
import { EnvironmentTag, SeverityBadge, StatusBadge } from "@/components/badges";
import { ENVIRONMENTS, SEVERITIES, STATUS_LABEL } from "@/lib/labels";

const meta: Meta = { title: "Badges" };
export default meta;

export const Severity: StoryObj = {
  render: () => <div className="flex flex-col gap-3">{SEVERITIES.map((s) => <SeverityBadge key={s} severity={s} />)}</div>,
};

export const Status: StoryObj = {
  render: () => (
    <div className="flex flex-col gap-3">
      {(Object.keys(STATUS_LABEL) as EngagementStatus[]).map((status) => <StatusBadge key={status} status={status} />)}
    </div>
  ),
};

export const Environments: StoryObj = {
  render: () => (
    <div className="flex gap-3">
      {(Object.keys(ENVIRONMENTS) as Environment[]).map((name) => <EnvironmentTag key={name} environment={name} />)}
    </div>
  ),
};
