import { Slot } from "@radix-ui/react-slot";
import { type VariantProps, cva } from "class-variance-authority";
import { type ButtonHTMLAttributes, forwardRef } from "react";
import { cn } from "@/lib/utils";

const buttonVariants = cva(
  "inline-flex shrink-0 items-center justify-center gap-2 rounded-md text-sm font-medium whitespace-nowrap transition-colors disabled:pointer-events-none disabled:opacity-45 [&_svg]:size-4 [&_svg]:shrink-0",
  {
    variants: {
      variant: {
        default: "bg-primary text-primary-foreground hover:bg-primary/88",
        outline: "border border-input bg-transparent hover:bg-raised",
        ghost: "text-muted-foreground hover:bg-raised hover:text-foreground",
        destructive: "border border-danger/50 text-danger hover:bg-danger/10",
      },
      size: { default: "h-9 px-4", sm: "h-8 px-3", lg: "h-12 px-6 text-base", icon: "size-8" },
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
