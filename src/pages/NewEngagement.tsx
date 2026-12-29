import { Check, X } from "lucide-react";
import { useState } from "react";
import { Link, useNavigate } from "react-router";
import type { ModelProfile } from "@/bindings/ModelProfile";
import type { Preflight } from "@/bindings/Preflight";
import type { ScanMode } from "@/bindings/ScanMode";
import type { Scope } from "@/bindings/Scope";
import type { Settings } from "@/bindings/Settings";
import { EnvironmentTag } from "@/components/badges";
import { EmptyState, ErrorNotice, Loading, PageHeader } from "@/components/feedback";
import { Steps } from "@/components/Steps";
import { Button } from "@/components/ui/button";
import { Card, CardTitle } from "@/components/ui/card";
import { ChoiceCards } from "@/components/ui/controls";
import { Field, Textarea } from "@/components/ui/form";
import { Select } from "@/components/ui/select";
import { api } from "@/lib/ipc";
import { PROFILES, SCAN_MODES } from "@/lib/labels";
import { useAction, usePreflight, useScopes, useSettings } from "@/lib/queries";

const options = <T extends string>(entries: Record<T, { label: string; hint: string }>) =>
  (Object.keys(entries) as T[]).map((value) => ({ value, ...entries[value] }));

export function NewEngagement() {
  const scopes = useScopes();
  const settings = useSettings();
  const error = scopes.error ?? settings.error;
  const active = scopes.data?.filter((scope) => scope.active);
  return (
    <>
      <PageHeader title="New engagement">Decepticon first writes a plan. Nothing runs until you approve it.</PageHeader>
      <Steps engagement={null} />
      <ErrorNotice error={error} />
      {!error && (!active || !settings.data) && <Loading />}
      {active?.length === 0 && (
        <Card>
          <EmptyState
            title="No active approved scopes"
            action={
              <Button asChild>
                <Link to="/settings">Open Settings</Link>
              </Button>
            }
          >
            Targets come only from the approved list. Add one in Settings, together with what authorizes the test.
          </EmptyState>
        </Card>
      )}
      {active && active.length > 0 && settings.data && <EngagementForm scopes={active} defaults={settings.data} />}
    </>
  );
}

function EngagementForm({ scopes, defaults }: { scopes: Scope[]; defaults: Settings }) {
  const navigate = useNavigate();
  const [scopeId, setScopeId] = useState<string | null>(null);
  const [profile, setProfile] = useState<ModelProfile>(defaults.default_model_profile);
  const [scanMode, setScanMode] = useState<ScanMode>(defaults.default_scan_mode);
  const [goal, setGoal] = useState("");
  const scope = scopes.find((entry) => entry.id === scopeId);
  const preflight = usePreflight(scopeId, profile);
  const create = useAction(api.createEngagement);
  const described = goal.trim() !== "";
  const ready = preflight.data?.ready === true && described;
  /** Why the button is off. Someone who cannot continue should never have to guess. */
  const missing =
    scopeId === null
      ? "Choose an approved scope to continue."
      : preflight.data?.ready === false || preflight.error
        ? "Fix the failed safety check to continue."
        : !described
          ? "Describe your goal to continue."
          : null;

  return (
    <form
      className="grid items-start gap-6 lg:grid-cols-[1fr_22rem]"
      onSubmit={(event) => {
        event.preventDefault();
        if (!scopeId || !ready) return;
        create.mutate([{ scope_id: scopeId, goal, model_profile: profile, scan_mode: scanMode }], {
          onSuccess: (engagement) => void navigate(`/engagements/${engagement.id}`),
        });
      }}
    >
      <Card className="space-y-8 p-7">
        <Field
          id="scope"
          label="Approved scope"
          hint={
            <>
              Missing a target? <Link to="/settings" className="font-medium text-primary-ink underline underline-offset-3">Add it in Settings</Link>.
            </>
          }
        >
          <Select
            id="scope"
            value={scopeId ?? ""}
            onChange={setScopeId}
            placeholder="Choose what to test"
            options={scopes.map((entry) => ({ value: entry.id, label: entry.name, detail: entry.target }))}
          />
          {scope && (
            <div className="rounded-md bg-soft/60 p-4 text-sm">
              <p className="flex items-center gap-2">
                <span className="font-mono font-medium break-all">{scope.target}</span>
                <EnvironmentTag environment={scope.environment} />
              </p>
              <p className="mt-1 text-muted-foreground">Authorized by {scope.authorization_ref}</p>
            </div>
          )}
        </Field>
        <Field id="goal" label="Goal" hint="In plain language. Naming any other target is refused.">
          <Textarea
            id="goal"
            value={goal}
            maxLength={4000}
            onChange={(event) => setGoal(event.target.value)}
            placeholder="Find out whether someone without an account can read other customers' invoices."
          />
        </Field>
        <div className="space-y-2">
          <p className="text-sm font-semibold">Model profile</p>
          <ChoiceCards aria-label="Model profile" value={profile} onChange={setProfile} options={options(PROFILES)} />
        </div>
        <div className="space-y-2">
          <p className="text-sm font-semibold">Depth</p>
          <ChoiceCards aria-label="Depth" value={scanMode} onChange={setScanMode} options={options(SCAN_MODES)} />
        </div>
      </Card>
      <div className="space-y-4 lg:sticky lg:top-6">
        <Card>
          <CardTitle>Safety checks</CardTitle>
          {scopeId === null ? (
            <p className="mt-2 text-sm text-muted-foreground">
              Choose a scope to compare it with what your Decepticon stack would really test.
            </p>
          ) : preflight.data ? (
            <Checks preflight={preflight.data} />
          ) : (
            !preflight.error && <p className="mt-2 text-sm text-muted-foreground">Checking the stack…</p>
          )}
          <ErrorNotice error={preflight.error} className="mt-3" />
          {preflight.data?.ready === false && (
            <Button variant="outline" size="sm" className="mt-4" disabled={preflight.isFetching} onClick={() => void preflight.refetch()}>
              {preflight.isFetching ? "Checking…" : "Check again"}
            </Button>
          )}
        </Card>
        <Button type="submit" size="lg" className="w-full" disabled={!ready || create.isPending} aria-describedby="missing">
          {create.isPending ? "Asking the planner…" : "Create plan"}
        </Button>
        <p id="missing" className="text-center text-sm text-muted-foreground empty:hidden">
          {missing}
        </p>
        <ErrorNotice error={create.error} />
      </div>
    </form>
  );
}

function Checks({ preflight }: { preflight: Preflight }) {
  return (
    <ul className="mt-3 space-y-3 text-sm">
      {preflight.checks.map((check) => (
        <li key={check.label} className="flex gap-2.5">
          {check.passed ? (
            <span className="mt-px flex size-5 shrink-0 items-center justify-center rounded-full bg-soft">
              <Check className="size-3.5 text-success" strokeWidth={3} aria-label="Passed" />
            </span>
          ) : (
            <span className="mt-px flex size-5 shrink-0 items-center justify-center rounded-full bg-danger-soft">
              <X className="size-3.5 text-danger" strokeWidth={3} aria-label="Failed" />
            </span>
          )}
          <span className="min-w-0">
            {check.label}
            {!check.passed && <span className="mt-0.5 block break-words text-muted-foreground">{check.detail}</span>}
          </span>
        </li>
      ))}
    </ul>
  );
}
