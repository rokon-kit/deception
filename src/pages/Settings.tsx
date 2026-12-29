import { useState } from "react";
import type { Settings as SettingsData } from "@/bindings/Settings";
import { AuditLog } from "@/components/settings/AuditLog";
import { Scopes } from "@/components/settings/Scopes";
import { ErrorNotice, Loading, PageHeader } from "@/components/feedback";
import { Card } from "@/components/ui/card";
import { Segmented } from "@/components/ui/controls";
import { Tabs } from "@/components/ui/tabs";
import { api } from "@/lib/ipc";
import { PROFILES, SCAN_MODES } from "@/lib/labels";
import { useAction, useSettings } from "@/lib/queries";
import { useUi } from "@/store/ui";

export function Settings() {
  const [tab, setTab] = useState("scopes");
  return (
    <>
      <PageHeader title="Settings" />
      <Tabs
        aria-label="Settings"
        value={tab}
        onChange={setTab}
        tabs={[
          { value: "scopes", label: "Approved scopes", content: <Scopes /> },
          { value: "defaults", label: "Defaults", content: <Defaults /> },
          { value: "audit", label: "Audit log", content: <AuditLog /> },
        ]}
      />
    </>
  );
}

function Defaults() {
  const { data, error } = useSettings();
  const save = useAction(api.saveSettings);
  const { theme, setTheme } = useUi();
  if (error) return <ErrorNotice error={error} />;
  if (!data) return <Loading />;
  const change = (patch: Partial<SettingsData>) => save.mutate([{ ...data, ...patch }]);
  return (
    <Card className="max-w-2xl space-y-7 p-7">
      <Setting title="Model profile" hint="Preselected for new engagements. The running stack must use the same profile.">
        <Segmented
          aria-label="Default model profile"
          value={data.default_model_profile}
          onChange={(value) => change({ default_model_profile: value })}
          options={[
            { value: "eco", label: PROFILES.eco.label },
            { value: "max", label: PROFILES.max.label },
            { value: "test", label: PROFILES.test.label },
          ]}
        />
      </Setting>
      <Setting title="Depth" hint="Preselected for new engagements.">
        <Segmented
          aria-label="Default depth"
          value={data.default_scan_mode}
          onChange={(value) => change({ default_scan_mode: value })}
          options={[
            { value: "quick", label: SCAN_MODES.quick.label },
            { value: "standard", label: SCAN_MODES.standard.label },
            { value: "deep", label: SCAN_MODES.deep.label },
          ]}
        />
      </Setting>
      <Setting title="Theme" hint="Only changes this computer.">
        <Segmented
          aria-label="Theme"
          value={theme}
          onChange={setTheme}
          options={[
            { value: "light", label: "Light" },
            { value: "dark", label: "Dark" },
          ]}
        />
      </Setting>
      <ErrorNotice error={save.error} />
    </Card>
  );
}

function Setting({ title, hint, children }: { title: string; hint: string; children: React.ReactNode }) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-4">
      <div>
        <p className="text-sm font-semibold">{title}</p>
        <p className="text-sm text-muted-foreground">{hint}</p>
      </div>
      {children}
    </div>
  );
}
