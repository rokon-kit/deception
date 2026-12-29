import * as CheckboxPrimitive from "@radix-ui/react-checkbox";
import * as SwitchPrimitive from "@radix-ui/react-switch";
import { Check } from "lucide-react";
import { cn } from "@/lib/utils";

interface ToggleProps {
  id?: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
  "aria-label"?: string;
  className?: string;
}

export function Checkbox({ onChange, className, ...props }: ToggleProps) {
  return (
    <CheckboxPrimitive.Root
      className={cn(
        "flex size-5 shrink-0 items-center justify-center rounded border-2 border-input data-[state=checked]:border-primary data-[state=checked]:bg-primary",
        className,
      )}
      onCheckedChange={(state) => onChange(state === true)}
      {...props}
    >
      <CheckboxPrimitive.Indicator>
        <Check className="size-4 text-primary-foreground" strokeWidth={3} />
      </CheckboxPrimitive.Indicator>
    </CheckboxPrimitive.Root>
  );
}

export function Switch({ onChange, className, ...props }: ToggleProps) {
  return (
    <SwitchPrimitive.Root
      className={cn(
        "inline-flex h-5 w-9 shrink-0 items-center rounded-full bg-input p-0.5 transition-colors data-[state=checked]:bg-success disabled:opacity-50",
        className,
      )}
      onCheckedChange={onChange}
      {...props}
    >
      <SwitchPrimitive.Thumb className="size-4 rounded-full bg-white transition-transform data-[state=checked]:translate-x-4" />
    </SwitchPrimitive.Root>
  );
}

interface SegmentedProps<T extends string> {
  value: T;
  onChange: (value: T) => void;
  options: readonly { value: T; label: string }[];
  "aria-label": string;
}

/** A radio group drawn as one control. */
export function Segmented<T extends string>({ value, onChange, options, ...props }: SegmentedProps<T>) {
  return (
    <div role="radiogroup" className="inline-flex rounded-md border border-input p-0.5" {...props}>
      {options.map((option) => (
        <label
          key={option.value}
          className="cursor-pointer rounded px-3.5 py-1.5 text-sm text-muted-foreground has-checked:bg-raised has-checked:font-medium has-checked:text-foreground has-focus-visible:outline-2 has-focus-visible:outline-ring"
        >
          <input
            type="radio"
            className="sr-only"
            name={props["aria-label"]}
            checked={value === option.value}
            onChange={() => onChange(option.value)}
          />
          {option.label}
        </label>
      ))}
    </div>
  );
}
