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
      <div className="mb-5 flex items-center justify-between gap-4">
        <Primitive.List className="inline-flex gap-1 rounded-md bg-raised p-1" {...props}>
          {tabs.map((tab) => (
            <Primitive.Trigger
              key={tab.value}
              value={tab.value}
              className="rounded-sm px-4 py-1.5 text-sm font-medium text-muted-foreground transition-colors hover:text-foreground data-[state=active]:bg-card data-[state=active]:text-primary-ink data-[state=active]:shadow-sm"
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
