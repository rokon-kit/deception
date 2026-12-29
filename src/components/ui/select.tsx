import * as Primitive from "@radix-ui/react-select";
import { Check, ChevronDown } from "lucide-react";
import type { ReactNode } from "react";
import { cn } from "@/lib/utils";

export interface Option {
  value: string;
  label: string;
  detail?: ReactNode;
}

interface SelectProps {
  id?: string;
  value: string;
  onChange: (value: string) => void;
  options: readonly Option[];
  placeholder?: string;
  "aria-label"?: string;
  className?: string;
}

export function Select({ value, onChange, options, placeholder, className, ...trigger }: SelectProps) {
  return (
    <Primitive.Root value={value} onValueChange={onChange}>
      <Primitive.Trigger
        className={cn(
          "flex h-11 w-full items-center justify-between gap-2 rounded-md border border-input/70 bg-card px-3.5 text-left text-sm transition-colors hover:border-input data-placeholder:text-muted-foreground [&>span]:truncate",
          className,
        )}
        {...trigger}
      >
        <Primitive.Value placeholder={placeholder} />
        <Primitive.Icon>
          <ChevronDown className="size-4 text-muted-foreground" />
        </Primitive.Icon>
      </Primitive.Trigger>
      <Primitive.Portal>
        <Primitive.Content
          position="popper"
          sideOffset={4}
          className="z-50 max-h-80 min-w-(--radix-select-trigger-width) overflow-hidden rounded-md border bg-card shadow-xl"
        >
          <Primitive.Viewport className="p-1.5">
            {options.map((option) => (
              <Primitive.Item
                key={option.value}
                value={option.value}
                className="relative flex cursor-default flex-col rounded-sm px-3 py-2 pr-9 text-sm outline-none data-highlighted:bg-soft"
              >
                <Primitive.ItemText>{option.label}</Primitive.ItemText>
                {option.detail && <span className="text-xs text-muted-foreground">{option.detail}</span>}
                <Primitive.ItemIndicator className="absolute top-2.5 right-2.5 text-primary-ink">
                  <Check className="size-4" />
                </Primitive.ItemIndicator>
              </Primitive.Item>
            ))}
          </Primitive.Viewport>
        </Primitive.Content>
      </Primitive.Portal>
    </Primitive.Root>
  );
}
