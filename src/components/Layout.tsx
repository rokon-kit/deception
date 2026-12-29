import { Activity, FileText, LayoutDashboard, type LucideIcon, Plus, Settings, ShieldAlert } from "lucide-react";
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
      className={cn("ml-auto size-2 rounded-full", waiting ? "bg-waiting" : "bg-running", !waiting && "animate-status-pulse")}
      title={waiting ? "Waiting for you" : "In progress"}
    />
  );
}

function Connection() {
  const { data, isPending } = useConnection();
  const connected = data?.connected ?? false;
  return (
    <div className="border-t px-5 py-4 text-xs text-muted-foreground" title={data?.message}>
      <p className="flex items-center gap-2 font-medium text-foreground">
        <span className={cn("size-2 rounded-full", isPending ? "bg-info" : connected ? "bg-success" : "bg-danger")} />
        {isPending ? "Checking Decepticon" : connected ? "Decepticon connected" : "Decepticon unreachable"}
      </p>
      {data?.engagement && <p className="mt-1 truncate">Workspace: {data.engagement}</p>}
      {data?.model_profile && <p className="mt-0.5">Model profile: {data.model_profile}</p>}
    </div>
  );
}

export function Layout() {
  return (
    <div className="flex h-screen">
      <aside className="flex w-58 shrink-0 flex-col border-r bg-card">
        <p className="px-5 pt-6 pb-5 text-base font-semibold tracking-tight">Decepticon Console</p>
        <nav aria-label="Main" className="flex-1 space-y-0.5 px-3">
          {NAV.map(({ to, label, icon: Icon }) => (
            <NavLink
              key={to}
              to={to}
              end={to === "/"}
              className={({ isActive }) =>
                cn(
                  "flex items-center gap-3 rounded-md px-2.5 py-2 text-sm text-muted-foreground transition-colors hover:text-foreground",
                  isActive && "bg-raised font-medium text-foreground",
                )
              }
            >
              <Icon className="size-4" aria-hidden />
              {label}
              {to === "/active" && <ActiveMarker />}
            </NavLink>
          ))}
        </nav>
        {import.meta.env.MODE === "mock" && (
          <p className="mx-3 mb-3 rounded-md border border-waiting/60 px-3 py-2 text-xs">
            Demo data. Nothing here talks to Decepticon.
          </p>
        )}
        <Connection />
      </aside>
      <main className="min-w-0 flex-1 overflow-y-auto">
        <div className="mx-auto max-w-6xl px-8 py-8">
          <Outlet />
        </div>
      </main>
    </div>
  );
}
