import { useQueryClient } from "@tanstack/react-query";
import { useEffect } from "react";
import type { TranscriptEntry } from "@/bindings/TranscriptEntry";
import { onBackendEvent } from "@/lib/ipc";
import { keys } from "@/lib/queries";
import { useUi } from "@/store/ui";

/** Adds new entries to what is shown, ignoring any already there. */
export function appendEntries(shown: TranscriptEntry[], added: TranscriptEntry[]): TranscriptEntry[] {
  const known = new Set(shown.map((entry) => entry.idx));
  return [...shown, ...added.filter((entry) => !known.has(entry.idx))].sort((a, b) => a.idx - b.idx);
}

/** Mounted once. Turns backend events into cache updates. */
export function useBackendEvents(): void {
  const client = useQueryClient();
  const addLive = useUi((state) => state.addLive);
  useEffect(() => {
    const listening = onBackendEvent((event) => {
      switch (event.type) {
        case "engagement_changed":
          for (const queryKey of [keys.engagements, keys.dashboard, keys.activity(event.id), keys.report(event.id), keys.audit]) {
            void client.invalidateQueries({ queryKey });
          }
          break;
        case "transcript_appended": {
          const [first] = event.entries;
          if (!first) break;
          client.setQueryData<TranscriptEntry[]>(keys.transcript(event.id, first.phase), (shown) =>
            shown ? appendEntries(shown, event.entries) : shown,
          );
          void client.invalidateQueries({ queryKey: keys.activity(event.id) });
          break;
        }
        case "live_activity":
          addLive(event.id, event.events);
          break;
        case "findings_changed":
          for (const queryKey of [keys.findings, keys.graph(event.id), keys.dashboard, keys.report(event.id)]) {
            void client.invalidateQueries({ queryKey });
          }
          break;
      }
    });
    return () => void listening.then((stop) => stop());
  }, [client, addLive]);
}
