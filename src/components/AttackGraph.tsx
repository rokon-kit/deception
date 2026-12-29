import { Maximize2 } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import ForceGraph2D, { type ForceGraphMethods, type LinkObject, type NodeObject } from "react-force-graph-2d";
import type { AttackGraph as Graph } from "@/bindings/AttackGraph";
import type { GraphNode } from "@/bindings/GraphNode";
import { Button } from "@/components/ui/button";
import { SEVERITY_LABEL, humanize } from "@/lib/labels";
import { cn } from "@/lib/utils";

type Node = NodeObject<GraphNode>;
type Edge = LinkObject<GraphNode, { kind: string }>;

/** The chain from the spec: host, then service, then vulnerability. */
const CORE_KINDS = new Set(["Host", "Service", "Vulnerability", "Finding", "Misconfiguration", "CVE", "URL", "Domain"]);
const VULNERABLE_KINDS = new Set(["Vulnerability", "Finding", "Misconfiguration", "CVE"]);

const SANS = '"Outfit Variable", "Hind Siliguri", sans-serif';
const MONO = '"Geist Mono Variable", monospace';
/** Hosts and services are read digit by digit, so they use the fixed-width font. */
const isAddress = (node: GraphNode) => shapeOf(node.kind) !== "diamond";

/** Larger graphs show labels only when zoomed in. */
const MAX_ALWAYS_LABELED = 40;

export type Shape = "square" | "circle" | "diamond" | "dot";

/** Shape says what a node is; color says how severe it is. */
export function shapeOf(kind: string): Shape {
  if (VULNERABLE_KINDS.has(kind)) return "diamond";
  if (kind === "Host" || kind === "Domain") return "square";
  return kind === "Service" || kind === "URL" ? "circle" : "dot";
}

/** Limits the graph to the main chain unless everything is asked for. */
export function visibleGraph(graph: Graph, everything: boolean): Graph {
  const nodes = everything ? graph.nodes : graph.nodes.filter((node) => CORE_KINDS.has(node.kind));
  const ids = new Set(nodes.map((node) => node.id));
  return { nodes, edges: graph.edges.filter((edge) => ids.has(edge.source) && ids.has(edge.target)) };
}

function trace(context: CanvasRenderingContext2D, shape: Shape, x: number, y: number, size: number) {
  context.beginPath();
  if (shape === "square") context.rect(x - size, y - size, size * 2, size * 2);
  else if (shape === "diamond") {
    context.moveTo(x, y - size * 1.35);
    context.lineTo(x + size * 1.35, y);
    context.lineTo(x, y + size * 1.35);
    context.lineTo(x - size * 1.35, y);
    context.closePath();
  } else context.arc(x, y, shape === "dot" ? size * 0.7 : size, 0, 2 * Math.PI);
}

export default function AttackGraph({ graph }: { graph: Graph }) {
  const box = useRef<HTMLDivElement>(null);
  const force = useRef<ForceGraphMethods<Node, Edge>>(undefined);
  const [size, setSize] = useState({ width: 0, height: 0 });
  const [selected, setSelected] = useState<GraphNode | null>(null);
  const [everything, setEverything] = useState(false);

  useEffect(() => {
    if (!box.current) return undefined;
    const observer = new ResizeObserver(([entry]) => {
      if (entry) setSize({ width: entry.contentRect.width, height: entry.contentRect.height });
    });
    observer.observe(box.current);
    return () => observer.disconnect();
  }, []);

  const shown = useMemo(() => visibleGraph(graph, everything), [graph, everything]);
  // The library adds positions to these objects, so give it its own copies.
  const data = useMemo(
    () => ({ nodes: shown.nodes.map((node) => ({ ...node })), links: shown.edges.map((edge) => ({ ...edge })) }),
    [shown],
  );
  // Canvas cannot resolve CSS variables. This object is live, so it follows the theme.
  const [style] = useState(() => getComputedStyle(document.documentElement));
  const color = (name: string) => style.getPropertyValue(`--${name}`).trim();

  useEffect(() => {
    // Leave room for labels, without pushing separate hosts far apart.
    // The library types its forces as `any`; these are d3's many-body and link forces.
    const forces = force.current as { d3Force: (name: string) => unknown } | undefined;
    const charge = forces?.d3Force("charge") as { strength: (value: number) => void; distanceMax: (value: number) => void } | undefined;
    charge?.strength(-90);
    charge?.distanceMax(110);
    (forces?.d3Force("link") as { distance: (value: number) => void } | undefined)?.distance(38);
  }, [size.width, data]);

  const neighbours = selected
    ? graph.edges.flatMap((edge) => {
        if (edge.source !== selected.id && edge.target !== selected.id) return [];
        const other = graph.nodes.find((node) => node.id === (edge.source === selected.id ? edge.target : edge.source));
        return other ? [{ edge, other }] : [];
      })
    : [];

  const draw = (node: Node, context: CanvasRenderingContext2D, scale: number) => {
    const { x = 0, y = 0 } = node;
    // Never smaller than about 10 pixels on screen, however far out the view is.
    const radius = Math.max(6, 5 / scale);
    trace(context, shapeOf(node.kind), x, y, radius);
    context.fillStyle = node.severity ? color(node.severity) : color("muted-foreground");
    context.fill();
    context.lineWidth = 2 / scale;
    context.strokeStyle = node.id === selected?.id ? color("foreground") : color("card");
    context.stroke();
    if (scale < 1.1 && shown.nodes.length > MAX_ALWAYS_LABELED && node.id !== selected?.id) return;
    const label = node.label.length > 28 ? `${node.label.slice(0, 27)}…` : node.label;
    context.font = `${(isAddress(node) ? 11 : 12) / scale}px ${isAddress(node) ? MONO : SANS}`;
    context.textAlign = "center";
    context.textBaseline = "top";
    // A halo keeps the text readable where it crosses a link.
    context.lineWidth = 4 / scale;
    context.strokeStyle = color("card");
    context.strokeText(label, x, y + radius + 4 / scale);
    context.fillStyle = color("foreground");
    context.fillText(label, x, y + radius + 4 / scale);
  };

  return (
    <div className="overflow-hidden rounded-lg border bg-card">
      <div className="flex flex-wrap items-center gap-x-5 gap-y-2 border-b px-4 py-2.5 text-xs text-muted-foreground">
        <Key shape="square" label="Host or domain" />
        <Key shape="circle" label="Service or URL" />
        <Key shape="diamond" label="Vulnerability, colored by severity" />
        <label className="ml-auto flex items-center gap-2">
          <input type="checkbox" checked={everything} onChange={(event) => setEverything(event.target.checked)} />
          Show every node type
        </label>
        <Button variant="ghost" size="icon" aria-label="Fit graph to view" onClick={() => force.current?.zoomToFit(300, 50)}>
          <Maximize2 />
        </Button>
      </div>
      <div className="grid h-[32rem] grid-cols-[1fr_17rem]">
        <div ref={box} className="min-w-0 overflow-hidden" data-testid="graph-canvas">
          {size.width > 0 && (
            <ForceGraph2D<Node, Edge>
              ref={force}
              width={size.width}
              height={size.height}
              graphData={data}
              nodeLabel={() => ""}
              nodeCanvasObject={draw}
              nodePointerAreaPaint={(node, paint, context) => {
                trace(context, "circle", node.x ?? 0, node.y ?? 0, 12);
                context.fillStyle = paint;
                context.fill();
              }}
              linkColor={() => color("input")}
              linkWidth={1.2}
              linkDirectionalArrowLength={4}
              linkDirectionalArrowRelPos={0.92}
              cooldownTime={2500}
              onEngineStop={() => force.current?.zoomToFit(300, 50)}
              onNodeClick={(node) => setSelected(graph.nodes.find((entry) => entry.id === node.id) ?? null)}
              onBackgroundClick={() => setSelected(null)}
            />
          )}
        </div>
        <aside className="overflow-y-auto border-l p-4 text-sm">
          {selected ? (
            <>
              <button type="button" className="mb-3 text-xs text-muted-foreground hover:text-foreground" onClick={() => setSelected(null)}>
                All nodes
              </button>
              <p className="text-xs text-muted-foreground">
                {selected.kind}
                {selected.severity && `, ${SEVERITY_LABEL[selected.severity].toLowerCase()} severity`}
              </p>
              <p className={cn("mt-0.5 font-medium break-words", isAddress(selected) && "font-mono")}>{selected.label}</p>
              <ul className="mt-4 space-y-3">
                {neighbours.map(({ edge, other }) => (
                  <li key={`${edge.source}|${edge.kind}|${edge.target}`}>
                    <p className="text-xs text-muted-foreground">
                      {edge.source === selected.id ? humanize(edge.kind.toLowerCase()) : `${humanize(edge.kind.toLowerCase())} (from)`}
                    </p>
                    <button type="button" className={cn("text-left break-words hover:underline", isAddress(other) && "font-mono text-[0.8125rem]")} onClick={() => setSelected(other)}>
                      {other.label}
                    </button>
                  </li>
                ))}
              </ul>
            </>
          ) : (
            <>
              <p className="mb-3 text-muted-foreground">
                {shown.nodes.length} nodes, {shown.edges.length} links. Select a node to see what it connects to.
              </p>
              {/* The same data for keyboard and screen-reader users. */}
              <ul className="space-y-1.5">
                {shown.nodes.map((node) => (
                  <li key={node.id}>
                    <button type="button" className="text-left break-words hover:underline" onClick={() => setSelected(node)}>
                      <span className={cn(isAddress(node) && "font-mono text-[0.8125rem]")}>{node.label}</span>{" "}
                      <span className="text-xs text-muted-foreground">{node.kind}</span>
                    </button>
                  </li>
                ))}
              </ul>
            </>
          )}
        </aside>
      </div>
    </div>
  );
}

function Key({ shape, label }: { shape: Shape; label: string }) {
  return (
    <span className="flex items-center gap-1.5">
      <svg viewBox="0 0 12 12" className="size-3 fill-muted-foreground" aria-hidden>
        {shape === "square" && <rect x="1.5" y="1.5" width="9" height="9" />}
        {shape === "circle" && <circle cx="6" cy="6" r="4.8" />}
        {shape === "diamond" && <path d="M6 0 12 6 6 12 0 6Z" />}
      </svg>
      {label}
    </span>
  );
}
