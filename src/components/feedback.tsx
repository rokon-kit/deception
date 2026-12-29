import { CircleAlert, ShieldX } from "lucide-react";
import type { ReactNode } from "react";
import { cn } from "@/lib/utils";
import { toBackendError } from "@/lib/ipc";

/** Shows why something failed. A safety refusal looks different from a fault. */
export function ErrorNotice({ error, className }: { error: unknown; className?: string }) {
  if (!error) return null;
  const { kind, message } = toBackendError(error);
  const blocked = kind === "blocked";
  const Icon = blocked ? ShieldX : CircleAlert;
  return (
    <div role="alert" className={cn("flex gap-3 rounded-md bg-danger-soft p-4 text-sm", className)}>
      <Icon className="mt-0.5 size-4 shrink-0 text-danger" aria-hidden />
      <div className="min-w-0 break-words">
        {blocked && <p className="font-semibold">Blocked by a safety check</p>}
        <p>{message}</p>
      </div>
    </div>
  );
}

export function EmptyState({ title, children, action }: { title: string; children: ReactNode; action?: ReactNode }) {
  return (
    <div className="flex flex-col items-center px-6 py-16 text-center">
      <h2 className="text-lg font-semibold">{title}</h2>
      <div className="mt-1.5 max-w-md text-sm text-muted-foreground">{children}</div>
      {action && <div className="mt-5">{action}</div>}
    </div>
  );
}

export function Loading({ label = "Loading" }: { label?: string }) {
  return (
    <p role="status" className="py-10 text-center text-sm text-muted-foreground">
      {label}…
    </p>
  );
}

export function PageHeader({ title, children, actions }: { title: string; children?: ReactNode; actions?: ReactNode }) {
  return (
    <header className="mb-7 flex flex-wrap items-start justify-between gap-4">
      <div className="min-w-0">
        <h1 className="text-3xl font-bold tracking-tight text-balance">{title}</h1>
        {children && <div className="mt-2 text-base text-muted-foreground">{children}</div>}
      </div>
      {actions && <div className="flex items-center gap-2">{actions}</div>}
    </header>
  );
}
