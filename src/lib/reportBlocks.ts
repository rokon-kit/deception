/** Parses the exact Markdown subset that `src-tauri/src/report` writes. */
export type ReportBlock =
  | { type: "heading"; level: number; text: string }
  | { type: "label" | "note" | "paragraph"; text: string }
  | { type: "fields"; fields: [string, string][] }
  | { type: "table"; rows: string[][] }
  | { type: "code"; text: string };

function plain(text: string): string {
  return text
    .replace(/\\([\\`*_[\]|~!$#=+-])/g, "$1")
    .replace(/&lt;/g, "<")
    .replace(/&gt;/g, ">")
    .replace(/&amp;/g, "&");
}

export function parseReport(markdown: string): ReportBlock[] {
  const lines = markdown.split("\n");
  const blocks: ReportBlock[] = [];
  let index = 0;
  const takeWhile = (test: (line: string) => boolean) => {
    const taken: string[] = [];
    for (let line = lines[index]; line !== undefined && test(line); line = lines[index]) {
      taken.push(line);
      index += 1;
    }
    return taken;
  };
  while (index < lines.length) {
    const line = lines[index] ?? "";
    const heading = /^(#{1,3}) (.*)$/.exec(line);
    const fence = /^(`{3,})text$/.exec(line)?.[1];
    if (line === "") {
      index += 1;
    } else if (heading) {
      blocks.push({ type: "heading", level: heading[1]?.length ?? 1, text: plain(heading[2] ?? "") });
      index += 1;
    } else if (fence) {
      index += 1;
      blocks.push({ type: "code", text: takeWhile((next) => next !== fence).join("\n") });
      index += 1;
    } else if (line.startsWith("| ")) {
      const rows = takeWhile((next) => next.startsWith("|")).filter((_, row) => row !== 1);
      blocks.push({ type: "table", rows: rows.map((row) => row.slice(2, -2).split(" | ").map(plain)) });
    } else if (line.startsWith("- **")) {
      const fields = takeWhile((next) => next.startsWith("- **")).map((next): [string, string] => {
        const [name = "", value = ""] = next.slice(4).split(/:\*\* (.*)/);
        return [plain(name), plain(value)];
      });
      blocks.push({ type: "fields", fields });
    } else if (line.startsWith("> ")) {
      blocks.push({ type: "note", text: plain(line.slice(2)) });
      index += 1;
    } else if (/^\*\*.*\*\*$/.test(line)) {
      blocks.push({ type: "label", text: plain(line.slice(2, -2)) });
      index += 1;
    } else {
      blocks.push({ type: "paragraph", text: takeWhile((next) => next !== "").map(plain).join("\n") });
    }
  }
  return blocks;
}
