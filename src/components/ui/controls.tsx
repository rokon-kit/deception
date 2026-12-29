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
        "flex size-5 shrink-0 items-center justify-center rounded-sm border-2 border-input bg-card transition-colors data-[state=checked]:border-primary data-[state=checked]:bg-primary",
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
        "inline-flex h-6 w-11 shrink-0 items-center rounded-full bg-input p-0.5 transition-colors data-[state=checked]:bg-primary disabled:opacity-50",
        className,
      )}
      onCheckedChange={onChange}
      {...props}
    >
      <SwitchPrimitive.Thumb className="size-5 rounded-full bg-white shadow transition-transform data-[state=checked]:translate-x-5" />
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
    <div role="radiogroup" className="inline-flex rounded-md bg-raised p-1" {...props}>
      {options.map((option) => (
        <label
          key={option.value}
          className="cursor-pointer rounded-sm px-4 py-1.5 text-sm font-medium text-muted-foreground transition-colors hover:text-foreground has-checked:bg-card has-checked:text-primary-ink has-checked:shadow-sm has-focus-visible:outline-2 has-focus-visible:outline-ring"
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

interface ChoiceCardsProps<T extends string> {
  value: T;
  onChange: (value: T) => void;
  options: readonly { value: T; label: string; hint: string }[];
  "aria-label": string;
}

/** A radio group that explains every option before one is picked. */
export function ChoiceCards<T extends string>({ value, onChange, options, ...props }: ChoiceCardsProps<T>) {
  return (
    <div role="radiogroup" className="grid gap-2.5 sm:grid-cols-3" {...props}>
      {options.map((option) => (
        <label
          key={option.value}
          className="cursor-pointer rounded-md border-2 p-3.5 transition-colors hover:border-input/60 has-checked:border-primary has-checked:bg-soft/50 has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-ring"
        >
          <input
            type="radio"
            className="peer sr-only"
            name={props["aria-label"]}
            checked={value === option.value}
            onChange={() => onChange(option.value)}
          />
          <span className="text-sm font-semibold peer-checked:text-primary-ink">{option.label}</span>
          <span className="mt-1 block text-sm leading-snug text-muted-foreground">{option.hint}</span>
        </label>
      ))}
    </div>
  );
}
