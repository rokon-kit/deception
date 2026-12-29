import { Check } from "lucide-react";
import type { ReactNode } from "react";
import { Link } from "react-router";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { useConnection } from "@/lib/queries";
import { cn } from "@/lib/utils";

interface Step {
  title: string;
  text: ReactNode;
  done: boolean;
  action?: ReactNode;
}

/** What to do before the first engagement. The first open step is the one to act on. */
export function GetStarted({ approvedScopes }: { approvedScopes: number }) {
  const { data: connection } = useConnection();
  const connected = connection?.connected ?? false;
  const steps: Step[] = [
    {
      title: "Start Decepticon",
      done: connected,
      text: connected ? (
        "Connected to the Decepticon stack on this computer."
      ) : (
        <>
          Run <code className="rounded-sm bg-raised px-1.5 py-0.5 font-mono text-xs">decepticon start</code> in a terminal. This page notices
          when it is up.
        </>
      ),
    },
    {
      title: "Approve a target",
      done: approvedScopes > 0,
      text: "Decepticon can only be pointed at targets on your approved list. Add one with the contract or ticket that authorizes testing it.",
      action: (
        <Button asChild>
          <Link to="/settings">Add an approved scope</Link>
        </Button>
      ),
    },
    {
      title: "Ask for a plan",
      done: false,
      text: "Describe what you want to find out. Decepticon writes a plan, and nothing runs until you approve it.",
      action: (
        <Button asChild>
          <Link to="/new">New engagement</Link>
        </Button>
      ),
    },
  ];
  // Approving a target needs no running stack, so it never waits for step one.
  const next = steps.findIndex((step) => !step.done && step.action);
  return (
    <Card className="p-8">
      <h2 className="text-xl font-semibold">Three steps to your first engagement</h2>
      <ol className="mt-6 space-y-6">
        {steps.map((step, index) => (
          <li key={step.title} className="flex gap-4">
            <span
              className={cn(
                "flex size-9 shrink-0 items-center justify-center rounded-full font-semibold",
                step.done ? "bg-primary text-primary-foreground" : "bg-soft text-primary-ink",
              )}
              aria-hidden
            >
              {step.done ? <Check className="size-5" strokeWidth={3} /> : index + 1}
            </span>
            <div className="min-w-0 pt-1">
              <h3 className="font-semibold">
                {step.title} {step.done && <span className="sr-only">(done)</span>}
              </h3>
              <p className="mt-0.5 max-w-[60ch] text-sm text-muted-foreground">{step.text}</p>
              {index === next && <div className="mt-3.5">{step.action}</div>}
            </div>
          </li>
        ))}
      </ol>
    </Card>
  );
}
