import { useEffect, useMemo, useRef, useState } from "react";
import type { LiveEvent } from "@/bindings/LiveEvent";
import type { Phase } from "@/bindings/Phase";
import type { TranscriptEntry } from "@/bindings/TranscriptEntry";
import { Tabs } from "@/components/ui/tabs";
import { type TokenKind, highlight } from "@/lib/highlight";
import { formatTime } from "@/lib/labels";
import { useTranscript } from "@/lib/queries";
import { cn } from "@/lib/utils";
import { useUi } from "@/store/ui";

const TOKEN: Record<TokenKind, string> = {
  text: "",
  code: "text-sky-700 dark:text-sky-300",
  url: "text-blue-700 underline decoration-dotted dark:text-blue-300",
  address: "text-violet-700 dark:text-violet-300",
  weakness: "font-medium text-amber-800 dark:text-amber-300",
  key: "text-muted-foreground",
  string: "text-teal-700 dark:text-teal-300",
  bad: "font-medium text-danger",
  good: "font-medium text-success",
};

export function LogText({ text }: { text: string }) {
  const tokens = useMemo(() => highlight(text), [text]);
  return (
    <>
      {tokens.map((token, index) => (
        <span key={index} className={TOKEN[token.kind]}>
          {token.text}
        </span>
      ))}
    </>
  );
}

function speaker({ role, name }: TranscriptEntry): string {
  if (role === "tool") return name ?? "tool";
  return role === "user" ? "you" : "agent";
}

function Entry({ entry }: { entry: TranscriptEntry }) {
  return (
    <li className="grid grid-cols-[4.5rem_6rem_1fr] gap-3 px-4 py-1.5">
      <time className="text-muted-foreground" dateTime={entry.seen_at}>
        {formatTime(entry.seen_at)}
      </time>
      <span className={cn("truncate", entry.role === "assistant" ? "text-foreground" : "text-muted-foreground")}>
        {speaker(entry)}
      </span>
      <div className="min-w-0 break-words whitespace-pre-wrap">
        <LogText text={entry.text} />
        {entry.tool_calls.map((call, index) => (
          <p key={index} className="text-muted-foreground">
            runs <span className="text-sky-700 dark:text-sky-300">{call}</span>
          </p>
        ))}
      </div>
    </li>
  );
}

const NO_EVENTS: LiveEvent[] = [];

function Scroller({ count, empty, children }: { count: number; empty: string; children: React.ReactNode }) {
  const box = useRef<HTMLDivElement>(null);
  const follow = useUi((state) => state.followLog);
  useEffect(() => {
    if (follow && box.current) box.current.scrollTop = box.current.scrollHeight;
  }, [count, follow]);
  return (
    <div ref={box} role="log" tabIndex={0} aria-label="Engagement log" className="h-[calc(100vh-24rem)] min-h-72 overflow-y-auto rounded-lg border bg-card py-3 font-mono shadow-lift text-xs leading-relaxed">
      {count === 0 ? <p className="p-4 text-muted-foreground">{empty}</p> : <ol>{children}</ol>}
    </div>
  );
}

export function LogPanel({ id, phase, live }: { id: string; phase: Phase; live: boolean }) {
  const [tab, setTab] = useState("log");
  const { data: transcript = [] } = useTranscript(id, phase, live);
  const events = useUi((state) => state.live[id]) ?? NO_EVENTS;
  const { followLog, setFollowLog } = useUi();
  return (
    <Tabs
      aria-label="Log"
      value={tab}
      onChange={setTab}
      extra={
        <label className="flex cursor-pointer items-center gap-2 text-sm font-medium text-muted-foreground">
          <input type="checkbox" className="size-4 accent-primary" checked={followLog} onChange={(event) => setFollowLog(event.target.checked)} />
          Follow
        </label>
      }
      tabs={[
        {
          value: "log",
          label: "Log",
          content: (
            <Scroller count={transcript.length} empty={live ? "Waiting for the first message…" : "No messages were recorded."}>
              {transcript.map((entry) => (
                <Entry key={entry.idx} entry={entry} />
              ))}
            </Scroller>
          ),
        },
        {
          value: "stream",
          label: "Raw stream",
          content: (
            <Scroller count={events.length} empty="Low-level agent events appear here while a run is active. They are not saved.">
              {events.map((event, index) => (
                <li key={index} className="grid grid-cols-[4.5rem_6rem_1fr] gap-3 px-4 py-1">
                  <time className="text-muted-foreground">{formatTime(event.at)}</time>
                  <span className="truncate text-muted-foreground">{event.kind}</span>
                  <span className="min-w-0 break-words">
                    <LogText text={event.data} />
                  </span>
                </li>
              ))}
            </Scroller>
          ),
        },
      ]}
    />
  );
}
