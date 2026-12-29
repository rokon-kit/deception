import { describe, expect, it } from "vitest";
import type { TranscriptEntry } from "@/bindings/TranscriptEntry";
import { shapeOf, visibleGraph } from "@/components/AttackGraph";
import { toDailyRows } from "@/components/charts/FindingsOverTime";
import { highlight } from "@/lib/highlight";
import { BackendError, toBackendError } from "@/lib/ipc";
import { formatDuration, humanize } from "@/lib/labels";
import { enforcedScope } from "@/lib/plan";
import { parseReport } from "@/lib/reportBlocks";
import { appendEntries } from "@/lib/useBackendEvents";
import { graph } from "@/mock/data";
import sample from "@/test/report-sample.md?raw";

describe("highlight", () => {
  const line = 'GET https://a.example.com/x on 10.0.0.5:443 failed with CVE-2024-1234 {"port": "443"} see `plan/roe.json`';

  it("never loses or changes text", () => {
    for (const text of [line, "", "plain words", "`unclosed", '"', "10.0.0", "ERROR error"]) {
      expect(highlight(text).map((token) => token.text).join("")).toBe(text);
    }
  });

  it("recognizes the parts of a log line", () => {
    const kinds = highlight(line).filter((token) => token.kind !== "text").map((token) => [token.kind, token.text]);
    expect(kinds).toEqual([
      ["url", "https://a.example.com/x"],
      ["address", "10.0.0.5:443"],
      ["bad", "failed"],
      ["weakness", "CVE-2024-1234"],
      ["key", '"port"'],
      ["string", '"443"'],
      ["code", "`plan/roe.json`"],
    ]);
  });
});

describe("parseReport", () => {
  const blocks = parseReport(sample);

  it("reads the report the Rust exporter writes", () => {
    expect(blocks[0]).toEqual({ type: "heading", level: 1, text: "Security report: Billing staging" });
    const headings = blocks.flatMap((block) => (block.type === "heading" && block.level === 2 ? [block.text] : []));
    expect(headings).toEqual(["Summary", "Findings", "Details and remediation", "Authorization and approval", "Timeline"]);
    expect(blocks.find((block) => block.type === "fields")).toMatchObject({ fields: [["Target", "billing.staging.example.com"], ["Authorization", "SOW-2026-014"], ["Goal", "Check the login flow"], ["Outcome", "Completed"], ["Started", "2026-12-01 10:30 UTC"], ["Finished", "2026-12-01 12:00 UTC"], ["Depth and models", "Standard scan, eco profile"], ["Generated", "2026-12-02 08:00 UTC"]] });
  });

  it("restores escaped characters", () => {
    expect(blocks).toContainEqual({ type: "heading", level: 3, text: "[CRITICAL] Reads *any* invoice | id=1 <b>" });
    expect(blocks).toContainEqual({ type: "code", text: "```\nfenced\n```" });
    expect(blocks).toContainEqual({ type: "paragraph", text: "Check the owner.\n- Return 404\n# not a heading" });
    const table = blocks.find((block) => block.type === "table");
    expect(table?.rows[1]).toEqual(["Critical", "Reads *any* invoice | id=1 <b>", "https://billing.staging.example.com/login", "verified"]);
  });
});

describe("plan", () => {
  const content = (roe: unknown) => ({ narrative: "", published: false, documents: [{ name: "roe.json", content: roe, from_this_run: true }] });

  it("reads both forms of enforced targets", () => {
    const roe = { machine_enforcement: { in_scope: ["10.0.0.5", { target: "a.example.com", type: "domain" }, 7], out_of_scope: [] } };
    expect(enforcedScope(content(roe))).toEqual({ allowed: ["10.0.0.5", "a.example.com"], excluded: [] });
  });

  it("shows nothing as allowed when the document is unreadable", () => {
    for (const roe of ["broken", null, {}, { machine_enforcement: [] }]) {
      expect(enforcedScope(content(roe)).allowed).toEqual([]);
    }
  });
});

describe("charts", () => {
  const today = Date.parse("2026-12-29T01:00:00Z");

  it("keeps days without findings and drops days outside the range", () => {
    const rows = toDailyRows(
      [
        { day: "2026-12-28", severity: "high", count: 2 },
        { day: "2026-12-28", severity: "low", count: 1 },
        { day: "2026-11-01", severity: "low", count: 9 },
      ],
      3,
      today,
    );
    expect(rows.map((row) => [row.day, row.total])).toEqual([["2026-12-27", 0], ["2026-12-28", 3], ["2026-12-29", 0]]);
  });

  it("limits the graph to hosts, services and vulnerabilities", () => {
    const main = visibleGraph(graph, false);
    expect(main.nodes.some((node) => node.kind === "Technology")).toBe(false);
    expect(main.edges.every((edge) => main.nodes.some((node) => node.id === edge.target))).toBe(true);
    expect(visibleGraph(graph, true).nodes).toHaveLength(graph.nodes.length);
    expect(["Host", "Service", "Vulnerability", "Technology"].map(shapeOf)).toEqual(["square", "circle", "diamond", "dot"]);
  });
});

it("adds transcript entries once and in order", () => {
  const entry = (idx: number): TranscriptEntry => ({ phase: "execution", idx, role: "assistant", text: "", tool_calls: [], name: null, seen_at: "" });
  expect(appendEntries([entry(0), entry(2)], [entry(2), entry(1)]).map(({ idx }) => idx)).toEqual([0, 1, 2]);
});

it("formats labels and durations", () => {
  expect(humanize("rate_limit-per_second")).toBe("Rate limit per second");
  expect(formatDuration("2026-01-01T00:00:00Z", "2026-01-01T02:05:09Z")).toBe("2 h 5 min");
  expect(formatDuration("2026-01-01T00:00:00Z", "2026-01-01T00:01:05Z")).toBe("1 min 5 s");
  expect(formatDuration("2026-01-01T00:00:10Z", "2026-01-01T00:00:00Z")).toBe("0 s");
});

it("keeps the error kind from the backend", () => {
  expect(toBackendError({ kind: "blocked", message: "no" })).toEqual(new BackendError("blocked", "no"));
  expect(toBackendError("plain text").kind).toBe("internal");
});
