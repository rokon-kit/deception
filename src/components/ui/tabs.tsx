import * as Primitive from "@radix-ui/react-tabs";
import type { ReactNode } from "react";

interface TabsProps {
  value: string;
  onChange: (value: string) => void;
  tabs: readonly { value: string; label: string; content: ReactNode }[];
  "aria-label": string;
  /** Shown at the right end of the tab row. */
  extra?: ReactNode;
}

export function Tabs({ value, onChange, tabs, extra, ...props }: TabsProps) {
  return (
    <Primitive.Root value={value} onValueChange={onChange}>
      <div className="mb-5 flex items-end justify-between border-b">
        <Primitive.List className="flex gap-6" {...props}>
          {tabs.map((tab) => (
            <Primitive.Trigger
              key={tab.value}
              value={tab.value}
              className="-mb-px border-b-2 border-transparent pb-2.5 text-sm text-muted-foreground hover:text-foreground data-[state=active]:border-foreground data-[state=active]:font-medium data-[state=active]:text-foreground"
            >
              {tab.label}
            </Primitive.Trigger>
          ))}
        </Primitive.List>
        {extra}
      </div>
      {tabs.map((tab) => (
        <Primitive.Content key={tab.value} value={tab.value} className="outline-none">
          {tab.content}
        </Primitive.Content>
      ))}
    </Primitive.Root>
  );
}
