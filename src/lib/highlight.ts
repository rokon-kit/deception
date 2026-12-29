export type TokenKind = "text" | "code" | "url" | "address" | "weakness" | "bad" | "good" | "string" | "key";

export interface Token {
  kind: TokenKind;
  text: string;
}

/** Order matters: earlier patterns win at the same position. */
const PATTERNS: readonly (readonly [Exclude<TokenKind, "text">, string])[] = [
  ["code", "`[^`\\n]+`"],
  ["url", "https?:\\/\\/[^\\s\"'<>)\\]]+"],
  ["address", "\\b\\d{1,3}(?:\\.\\d{1,3}){3}(?:\\/\\d{1,2}|:\\d{1,5})?\\b"],
  ["weakness", "\\b(?:CVE-\\d{4}-\\d+|CWE-\\d+|T\\d{4}(?:\\.\\d{3})?)\\b"],
  ["key", "\"[\\w.-]+\"(?=\\s*:)"],
  ["string", "\"[^\"\\n]*\""],
  ["bad", "\\b(?:critical|failed|failure|error|denied|refused|vulnerable|blocked)\\b"],
  ["good", "\\b(?:success|succeeded|completed|verified|passed)\\b"],
];

const PATTERN = new RegExp(PATTERNS.map(([, source]) => `(${source})`).join("|"), "gi");

/** Splits a log line into tokens. Joined back together they equal the input. */
export function highlight(text: string): Token[] {
  const tokens: Token[] = [];
  let end = 0;
  for (const match of text.matchAll(PATTERN)) {
    if (match.index > end) tokens.push({ kind: "text", text: text.slice(end, match.index) });
    const group = match.slice(1).findIndex((part: string | undefined) => part !== undefined);
    tokens.push({ kind: PATTERNS[group]?.[0] ?? "text", text: match[0] });
    end = match.index + match[0].length;
  }
  if (end < text.length) tokens.push({ kind: "text", text: text.slice(end) });
  return tokens;
}
