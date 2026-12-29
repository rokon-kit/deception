import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";
import { ErrorNotice } from "@/components/feedback";
import { Button } from "@/components/ui/button";
import { Checkbox, Segmented, Switch } from "@/components/ui/controls";
import { Confirm } from "@/components/ui/dialog";
import { Field, Input, Textarea } from "@/components/ui/form";
import { Select } from "@/components/ui/select";
import { BackendError } from "@/lib/ipc";

const meta: Meta = { title: "Controls" };
export default meta;

export const Buttons: StoryObj = {
  render: () => (
    <div className="flex flex-wrap items-center gap-3">
      <Button>Default</Button>
      <Button variant="outline">Outline</Button>
      <Button variant="ghost">Ghost</Button>
      <Button disabled>Disabled</Button>
      <Confirm
        trigger={<Button variant="destructive">Destructive</Button>}
        title="Stop this engagement?"
        description="It cannot be resumed."
        action="Stop engagement"
        onConfirm={() => undefined}
      />
    </div>
  ),
};

function FormDemo() {
  const [environment, setEnvironment] = useState("lab");
  const [depth, setDepth] = useState("standard");
  const [on, setOn] = useState(true);
  return (
    <div className="max-w-md space-y-5">
      <Field id="name" label="Name" hint="Up to 80 characters.">
        <Input id="name" defaultValue="Training lab" />
      </Field>
      <Field id="note" label="Authorization">
        <Textarea id="note" />
      </Field>
      <Field id="environment" label="Environment">
        <Select id="environment" value={environment} onChange={setEnvironment} options={[{ value: "lab", label: "Lab" }, { value: "production", label: "Production", detail: "Real users" }]} />
      </Field>
      <Segmented aria-label="Depth" value={depth} onChange={setDepth} options={[{ value: "quick", label: "Quick" }, { value: "standard", label: "Standard" }]} />
      <div className="flex items-center gap-4">
        <Switch aria-label="Active" checked={on} onChange={setOn} />
        <Checkbox aria-label="Reviewed" checked={on} onChange={setOn} />
      </div>
    </div>
  );
}

export const Form: StoryObj = { render: () => <FormDemo /> };

export const Errors: StoryObj = {
  render: () => (
    <div className="max-w-lg space-y-3">
      <ErrorNotice error={new BackendError("blocked", "The stack's rules of engagement allow 10.0.0.9, not 10.0.0.5.")} />
      <ErrorNotice error={new BackendError("unreachable", "Decepticon is not reachable: the MCP server closed the connection.")} />
    </div>
  ),
};
