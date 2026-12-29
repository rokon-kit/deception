import { Pencil, Plus, Trash2 } from "lucide-react";
import { useState } from "react";
import type { Environment } from "@/bindings/Environment";
import type { Scope } from "@/bindings/Scope";
import { EnvironmentTag } from "@/components/badges";
import { EmptyState, ErrorNotice, Loading } from "@/components/feedback";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Switch } from "@/components/ui/controls";
import { Confirm, Dialog } from "@/components/ui/dialog";
import { Field, Input, Textarea } from "@/components/ui/form";
import { Select } from "@/components/ui/select";
import { api } from "@/lib/ipc";
import { ENVIRONMENTS, formatDateTime } from "@/lib/labels";
import { useAction, useScopes } from "@/lib/queries";

export function Scopes() {
  const { data, error } = useScopes();
  /** `"new"`, a scope to edit, or nothing. */
  const [editing, setEditing] = useState<Scope | "new" | null>(null);
  const setActive = useAction(api.setScopeActive);
  const remove = useAction(api.deleteScope);
  if (error) return <ErrorNotice error={error} />;
  if (!data) return <Loading />;
  const add = (
    <Button onClick={() => setEditing("new")}>
      <Plus /> Add scope
    </Button>
  );
  return (
    <>
      <div className="mb-4 flex items-center justify-between gap-4">
        <p className="max-w-[60ch] text-sm text-muted-foreground">
          The only targets Decepticon can be pointed at. Every change is recorded in the audit log.
        </p>
        {data.length > 0 && add}
      </div>
      <ErrorNotice error={setActive.error ?? remove.error} className="mb-4" />
      <Card className="overflow-x-auto p-0">
        {data.length === 0 ? (
          <EmptyState title="No approved scopes" action={add}>
            Add a target together with the contract, ticket or written approval that covers it.
          </EmptyState>
        ) : (
          <table className="w-full text-left text-sm">
            <thead className="text-muted-foreground">
              <tr>
                {["Name", "Target", "Authorization", "Added", "Active", ""].map((title) => (
                  <th key={title} className="px-5 py-4 font-medium">
                    {title || <span className="sr-only">Actions</span>}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {data.map((scope) => (
                <tr key={scope.id} className="border-t align-top">
                  <td className="px-5 py-4">
                    <p className="mb-1.5 font-semibold">{scope.name}</p>
                    <EnvironmentTag environment={scope.environment} />
                  </td>
                  <td className="px-5 py-4 font-mono break-all">{scope.target}</td>
                  <td className="max-w-64 px-5 py-4 break-words">{scope.authorization_ref}</td>
                  <td className="px-5 py-4 whitespace-nowrap text-muted-foreground">
                    {formatDateTime(scope.date_added)}
                    <span className="block">by {scope.added_by}</span>
                  </td>
                  <td className="px-5 py-4">
                    <Switch
                      aria-label={`${scope.name} is active`}
                      checked={scope.active}
                      disabled={setActive.isPending}
                      onChange={(active) => setActive.mutate([scope.id, active])}
                    />
                  </td>
                  <td className="px-2 py-2.5 whitespace-nowrap">
                    <Button variant="ghost" size="icon" aria-label={`Edit ${scope.name}`} onClick={() => setEditing(scope)}>
                      <Pencil />
                    </Button>
                    <Confirm
                      trigger={
                        <Button variant="ghost" size="icon" aria-label={`Delete ${scope.name}`}>
                          <Trash2 />
                        </Button>
                      }
                      title={`Delete "${scope.name}"?`}
                      description="Only scopes that no engagement used can be deleted. Deactivate the others instead."
                      action="Delete scope"
                      onConfirm={() => remove.mutate([scope.id])}
                    />
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </Card>
      <Dialog
        open={editing !== null}
        onOpenChange={(open) => !open && setEditing(null)}
        title={editing === "new" ? "Add an approved scope" : "Edit scope"}
        description="Only add systems you own or have written permission to test."
      >
        <ScopeForm scope={editing === "new" ? null : editing} onDone={() => setEditing(null)} />
      </Dialog>
    </>
  );
}

function ScopeForm({ scope, onDone }: { scope: Scope | null; onDone: () => void }) {
  const [name, setName] = useState(scope?.name ?? "");
  const [target, setTarget] = useState(scope?.target ?? "");
  const [environment, setEnvironment] = useState<Environment | "">(scope?.environment ?? "");
  const [authorization, setAuthorization] = useState(scope?.authorization_ref ?? "");
  const save = useAction(async (value: Environment) => {
    const input = { name, target, environment: value, authorization_ref: authorization };
    return scope ? api.updateScope(scope.id, input) : api.createScope(input);
  });
  return (
    <form
      className="space-y-4"
      onSubmit={(event) => {
        event.preventDefault();
        if (environment !== "") save.mutate([environment], { onSuccess: onDone });
      }}
    >
      <Field id="scope-name" label="Name">
        <Input id="scope-name" value={name} required maxLength={80} onChange={(event) => setName(event.target.value)} />
      </Field>
      <Field id="scope-target" label="Target" hint="One IP address, CIDR range or domain name.">
        <Input
          id="scope-target"
          className="font-mono"
          value={target}
          required
          spellCheck={false}
          autoComplete="off"
          onChange={(event) => setTarget(event.target.value)}
        />
      </Field>
      <Field id="scope-environment" label="Environment">
        <Select
          id="scope-environment"
          value={environment}
          placeholder="Choose one"
          onChange={(value) => setEnvironment(value as Environment)}
          options={Object.entries(ENVIRONMENTS).map(([value, label]) => ({ value, label }))}
        />
      </Field>
      <Field id="scope-authorization" label="Authorization" hint="The contract, ticket or written approval, and who gave it.">
        <Textarea
          id="scope-authorization"
          className="min-h-20"
          value={authorization}
          required
          onChange={(event) => setAuthorization(event.target.value)}
        />
      </Field>
      <ErrorNotice error={save.error} />
      <div className="flex justify-end gap-2 pt-1">
        <Button variant="outline" onClick={onDone}>
          Cancel
        </Button>
        <Button type="submit" disabled={environment === "" || save.isPending}>
          {scope ? "Save changes" : "Add scope"}
        </Button>
      </div>
    </form>
  );
}
