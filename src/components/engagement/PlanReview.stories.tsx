import type { Meta, StoryObj } from "@storybook/react-vite";
import { PlanGate } from "@/components/engagement/PlanGate";
import { PlanView } from "@/components/engagement/PlanView";
import { engagement, planContent } from "@/mock/data";

const subject = engagement({ id: "story", status: "plan_ready" });
const plan = {
  id: "plan",
  revision: 2,
  digest: "3f9a1c7e5b2d".padEnd(64, "0"),
  content: planContent(subject.target, 2),
  created_at: "2026-12-01T10:00:00Z",
};

const meta: Meta = { title: "Plan review" };
export default meta;

export const Gate: StoryObj = {
  render: () => <div className="max-w-88"><PlanGate engagement={subject} plan={plan} /></div>,
};

export const GateForProduction: StoryObj = {
  render: () => (
    <div className="max-w-88">
      <PlanGate engagement={{ ...subject, environment: "production", target: "portal.example.com" }} plan={plan} />
    </div>
  ),
};

export const Plan: StoryObj = { render: () => <div className="max-w-3xl"><PlanView plan={plan} /></div> };

export const PlanWithoutValidation: StoryObj = {
  render: () => (
    <div className="max-w-3xl">
      <PlanView plan={{ ...plan, content: { ...plan.content, published: false, narrative: "" } }} />
    </div>
  ),
};
