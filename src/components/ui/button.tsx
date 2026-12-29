import { Slot } from "@radix-ui/react-slot";
import { type VariantProps, cva } from "class-variance-authority";
import { type ButtonHTMLAttributes, forwardRef } from "react";
import { cn } from "@/lib/utils";

const buttonVariants = cva(
  "inline-flex shrink-0 items-center justify-center gap-2 rounded-md text-sm font-semibold whitespace-nowrap transition duration-200 ease-out disabled:pointer-events-none [&_svg]:size-4 [&_svg]:shrink-0",
  {
    variants: {
      variant: {
        default: 
          "bg-primary bg-brand text-primary-foreground shadow-glow hover:-translate-y-px hover:brightness-108 active:translate-y-0 disabled:bg-raised disabled:bg-none disabled:text-muted-foreground disabled:shadow-none",
        outline: "border border-input/50 bg-card hover:border-primary-ink hover:text-primary-ink disabled:opacity-50",
        ghost: "text-muted-foreground hover:bg-soft hover:text-primary-ink disabled:opacity-50",
        destructive: "border border-danger/45 bg-card text-danger hover:border-danger hover:bg-danger-soft disabled:opacity-50",
      },
      size: { default: "h-11 px-5", sm: "h-9 px-3.5", lg: "h-13 px-6 text-base", icon: "size-9" },
    },
    defaultVariants: { variant: "default", size: "default" },
  },
);

interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement>, VariantProps<typeof buttonVariants> {
  asChild?: boolean;
}

export const Button = forwardRef<HTMLButtonElement, ButtonProps>(
  ({ className, variant, size, asChild = false, type = "button", ...props }, ref) => {
    const styles = cn(buttonVariants({ variant, size }), className);
    if (asChild) return <Slot ref={ref} className={styles} {...props} />;
    return <button ref={ref} type={type} className={styles} {...props} />;
  },
);
Button.displayName = "Button";
