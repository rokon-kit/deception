import { Activity, FileText, LayoutDashboard, type LucideIcon, Plus, Settings, ShieldAlert, ShieldCheck } from "lucide-react";
import { NavLink, Outlet } from "react-router";
import { isOpen, useConnection, useEngagements } from "@/lib/queries";
import { cn } from "@/lib/utils";

const NAV: readonly { to: string; label: string; icon: LucideIcon }[] = [
  { to: "/", label: "Dashboard", icon: LayoutDashboard },
  { to: "/new", label: "New Engagement", icon: Plus },
  { to: "/active", label: "Active", icon: Activity },
  { to: "/findings", label: "Findings", icon: ShieldAlert },
  { to: "/reports", label: "Reports", icon: FileText },
  { to: "/settings", label: "Settings", icon: Settings },
];

function ActiveMarker() {
  const { data } = useEngagements();
  const open = data?.find((engagement) => isOpen(engagement.status));
  if (!open) return null;
  const waiting = open.status === "plan_ready" || open.status === "plan_input";
  return (
    <span
      className={cn("ml-auto size-2.5 rounded-full", waiting ? "bg-waiting" : "bg-running", !waiting && "animate-status-pulse")}
      title={waiting ? "Waiting for you" : "In progress"}
    />
  );
}

function Connection() {
  const { data, isPending } = useConnection();
  const connected = data?.connected ?? false;
  return (
    <section aria-label="Decepticon" className="m-3 rounded-md bg-background p-3.5 text-xs text-muted-foreground">
      <p className="flex items-center gap-2 text-sm font-semibold text-foreground">
        <span className={cn("size-2.5 rounded-full", isPending ? "bg-info" : connected ? "bg-success" : "bg-danger")} />
        {isPending ? "Checking Decepticon" : connected ? "Decepticon connected" : "Decepticon unreachable"}
      </p>
      {data && !connected && (
        <p className="mt-1.5 line-clamp-4 break-words" title={data.message}>
          {data.message}
        </p>
      )}
      {data?.engagement && <p className="mt-1.5 truncate" title={data.engagement}>Workspace: {data.engagement}</p>}
      {data?.model_profile && <p className="mt-0.5">Model profile: {data.model_profile}</p>}
    </section>
  );
}

export function Layout() {
  return (
    <div className="flex h-screen">
      <aside className="flex w-62 shrink-0 flex-col border-r bg-card">
        <p className="flex items-center gap-3 px-5 pt-6 pb-6">
          <span className="flex size-10 items-center justify-center rounded-md bg-brand text-white shadow-glow" aria-hidden>
            <ShieldCheck className="size-5.5" strokeWidth={2.2} />
          </span>
          <span className="text-xl leading-tight font-bold text-primary-ink">
            Decepticon
            <span className="block text-sm font-medium tracking-normal text-muted-foreground">Console</span>
          </span>
        </p>
        <nav aria-label="Main" className="flex-1 space-y-1 px-3">
          {NAV.map(({ to, label, icon: Icon }) => (
            <NavLink
              key={to}
              to={to}
              end={to === "/"}
              className={({ isActive }) =>
                cn(
                  "flex h-11 items-center gap-3 rounded-md px-3 text-[0.9375rem] font-medium text-muted-foreground transition-colors hover:bg-raised hover:text-foreground",
                  isActive && "bg-soft font-semibold text-primary-ink hover:bg-soft hover:text-primary-ink",
                )
              }
            >
              <Icon className="size-4.5" aria-hidden />
              {label}
              {to === "/active" && <ActiveMarker />}
            </NavLink>
          ))}
        </nav>
        {import.meta.env.MODE === "mock" && (
          <p className="mx-3 rounded-md bg-waiting-soft px-3.5 py-2.5 text-xs font-medium text-waiting-ink">
            Demo data. Nothing here talks to Decepticon.
          </p>
        )}
        <Connection />
      </aside>
      <main className="min-w-0 flex-1 overflow-y-auto">
        <div className="mx-auto max-w-6xl px-9 py-9">
          <Outlet />
        </div>
      </main>
    </div>
  );
}
