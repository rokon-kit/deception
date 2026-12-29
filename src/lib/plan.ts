import type { PlanContent } from "@/bindings/PlanContent";

/** Decepticon's planning bundle, in reading order. */
export const DOCUMENTS: Record<string, { title: string; about: string }> = {
  "roe.json": { title: "Rules of engagement", about: "What may be touched, and when" },
  "conops.json": { title: "Approach", about: "How the test will be carried out" },
  "threat-profile.json": { title: "Attacker profile", about: "Whose behavior the test imitates" },
  "deconfliction.json": { title: "Telling the test from a real attack", about: "How defenders can recognize it" },
  "contact.json": { title: "Contacts", about: "Who to reach if something goes wrong" },
  "data-handling.json": { title: "Data handling", about: "What happens to data that is found" },
  "abort.json": { title: "Stop conditions", about: "When the test must stop" },
  "cleanup.json": { title: "Cleanup", about: "What is removed afterwards" },
};

const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === "object" && value !== null && !Array.isArray(value);

/** `machine_enforcement` entries are strings or `{ target, type }`. */
function targets(value: unknown): string[] {
  if (!Array.isArray(value)) return [];
  return value.flatMap((entry: unknown) => {
    if (typeof entry === "string") return [entry];
    return isRecord(entry) && typeof entry.target === "string" ? [entry.target] : [];
  });
}

/** The part of the rules of engagement that Decepticon's runtime enforces. */
export function enforcedScope(content: PlanContent): { allowed: string[]; excluded: string[] } {
  const roe = content.documents.find((document) => document.name === "roe.json")?.content;
  const rules = isRecord(roe) && isRecord(roe.machine_enforcement) ? roe.machine_enforcement : {};
  return { allowed: targets(rules.in_scope), excluded: targets(rules.out_of_scope) };
}

/** How many characters Decepticon's MCP server cut off a message, if any. */
export function missingCharacters(message: string): number {
  return Number(/… \(\+(\d+) chars\)$/.exec(message)?.[1] ?? 0);
}

export function isEmptyValue(value: unknown): boolean {
  if (value === null || value === undefined || value === "") return true;
  if (Array.isArray(value)) return value.length === 0;
  return isRecord(value) && Object.keys(value).length === 0;
}

export { isRecord };
