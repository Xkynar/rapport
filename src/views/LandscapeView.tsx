// The landscape, as three focused views of the same graph (DESIGN §10.1):
// Org (who is where: boxes, no lines), Network (who gets on with whom:
// people and relationship lines, "centre on me"). Org can also highlight who
// knows something: a topic, project or unit lights up the right people. Companies, departments and teams are nested boxes with
// their people inside; lines are for how people get along and what they
// work on. Someone in several units also appears in each of the others as a
// copy linked to them: dashed for an external or contractor, looking just
// like them for an employee of two teams.
// Cytoscape is bundled, nothing loads from the network.
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import cytoscape, { type Core, type ElementDefinition, type NodeSingular } from "cytoscape";
import { Crosshair, Focus, Maximize, Minus, Plus, RotateCcw, Route as RouteIcon, Search, Sparkles, User, Waypoints, X } from "lucide-react";
import { api, errorText } from "../api";
import { nestedLayout, type LayoutNode, type Positions, type Size } from "../landscapeLayout";
import { attachPan } from "../mapPan";
import { MEMBERSHIP_KIND_LABELS, type Candidate, type Landscape, type LandscapeKind, type LandscapeNode, type MembershipKind, type NodePosition, type OrgUnit, type Project, type Target, type Topic } from "../types";
import { sortBy, unitOptions } from "../sorting";
import { useToast, useVault } from "../context";
import { Avatar, Button, EmptyState, EntityIcon, ENTITY, IconButton, ScalePill, Segmented, initials, avatarColor, monthYear } from "../components/ui";

type LayoutMode = "units" | "free";
type View = "org" | "network";
const TEAM_HUES = ["#4fd1c5", "#5fb4e8", "#b9a6ff", "#ffc46b", "#ff9f5a", "#7fd8a6", "#ff7ab6", "#e8d35f"];
// The view survives switching tabs (not restarts): Org opens first.
let lastView: View = "org";
type Group = "people" | "org" | "projects" | "relationships";
type Mood = "all" | "friendly" | "tensions";
const GROUP_OF: Record<LandscapeKind, Group> = {
  person: "people", company: "org", department: "org", team: "org", project: "projects", topic: "projects",
};

function cssVar(name: string) {
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim();
}

function scaleVar(v: number) {
  return cssVar(v >= 2 ? "--scale-p2" : v === 1 ? "--scale-p1" : v === 0 ? "--scale-0" : v === -1 ? "--scale-n1" : "--scale-n2");
}

/** Initials avatar as an SVG data URL, so people without a photo still get a face. */
function initialsImage(id: number, name: string) {
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="96" height="96"><rect width="96" height="96" fill="${avatarColor(id)}"/><text x="48" y="60" font-family="Inter Variable,system-ui,sans-serif" font-size="36" font-weight="650" fill="#fff" text-anchor="middle">${initials(name).replace(/[<&>]/g, "")}</text></svg>`;
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
}

const ORG_KINDS = "node[kind = 'company'], node[kind = 'department'], node[kind = 'team']";
const ORG_SET = new Set(["company", "department", "team"]);

function buildStyle(): cytoscape.StylesheetJson {
  const v = (n: string) => cssVar(n);
  const font = "Inter Variable, system-ui, sans-serif";
  const dark = document.documentElement.dataset.theme !== "light";
  const onFill = dark ? "#130f1c" : "#ffffff";
  return [
    { selector: "node", style: { label: "data(label)", "font-family": font, "font-size": 11, "font-weight": 600, color: v("--text"), "text-valign": "bottom", "text-margin-y": 6, "text-wrap": "ellipsis", "text-max-width": "120px", "text-outline-color": v("--bg"), "text-outline-width": 2, "overlay-opacity": 0, "transition-property": "opacity", "transition-duration": 150 } },
    { selector: "node[kind = 'person']", style: { label: "data(caption)", "text-wrap": "wrap", "text-max-width": "130px", "line-height": 1.25, shape: "ellipse", width: "data(size)", height: "data(size)", "background-image": "data(img)", "background-fit": "cover", "background-color": v("--surface-3"), "border-width": 2, "border-color": v("--surface") } },
    // Copies of people working somewhere that isn't their employer's (externals,
    // contractors, project leads from elsewhere) are dashed. An employee in two
    // teams belongs to both equally, so both look the same.
    { selector: "node[?ghost][tag != 'employee']", style: { opacity: 0.6, "border-style": "dashed", "border-width": 2.5, "border-color": v("--c-department"), "font-style": "italic", "font-weight": 500 } },
    { selector: "node[?me]", style: { "border-width": 4, "border-color": v("--warm"), "underlay-color": v("--warm"), "underlay-opacity": dark ? 0.25 : 0.15, "underlay-padding": 7, "underlay-shape": "ellipse" } },
    // Org units with people or sub-units inside are boxes, labelled on top.
    { selector: ORG_KINDS, style: { shape: "round-rectangle", "background-color": "data(box)", "border-color": "data(box)" } },
    { selector: `${ORG_KINDS.split(", ").map((x) => `${x}:parent`).join(", ")}`, style: {
      "background-opacity": dark ? 0.07 : 0.06, "border-width": 1.5, "border-opacity": 0.7, padding: "30px",
      "text-valign": "top", "text-halign": "center", "text-margin-y": -7, color: "data(box)", "font-family": "Space Grotesk Variable, " + font,
      "font-size": 13, "font-weight": 700, "text-outline-width": 0, "text-max-width": "260px",
      "corner-radius": 18 as unknown as string,
    } as cytoscape.Css.Node },
    { selector: "node[kind = 'company']:parent", style: { "font-size": 15, "border-width": 2, "background-opacity": dark ? 0.05 : 0.04 } },
    { selector: "node[kind = 'team']:parent", style: { "border-style": "solid", "background-opacity": dark ? 0.1 : 0.08 } },
    // Empty units are small solid tiles.
    { selector: `${ORG_KINDS.split(", ").map((x) => `${x}:childless`).join(", ")}`, style: { width: "label", height: 26, padding: "10px", "text-valign": "center", "text-margin-y": 0, color: onFill, "text-outline-width": 0, "font-size": 11.5, "font-weight": 700 } },
    { selector: "node[kind = 'project']", style: { shape: "diamond", width: 34, height: 34 } },
    { selector: "node[kind = 'project']", style: { "background-color": v("--c-project") } },
    // A project whose teams all sit in one unit is drawn as an outline around them.
    { selector: "node[kind = 'project']:parent", style: {
      shape: "round-rectangle", "background-color": v("--c-project"), "background-opacity": dark ? 0.04 : 0.05,
      "border-width": 1.5, "border-style": "dashed", "border-color": v("--c-project"), "border-opacity": 0.8, padding: "26px",
      label: "data(outline)", "text-wrap": "wrap", "text-valign": "top", "text-halign": "center", "text-margin-y": -6, color: v("--c-project"),
      "font-family": "Space Grotesk Variable, " + font, "font-size": 12.5, "font-weight": 700, "text-outline-width": 0, "text-max-width": "300px",
      "corner-radius": 14 as unknown as string,
    } as cytoscape.Css.Node },
    { selector: "edge", style: { width: 1.2, "line-color": v("--border-strong"), "curve-style": "unbundled-bezier", "control-point-distances": [18], "control-point-weights": [0.5], opacity: 0.8, "overlay-opacity": 0, "transition-property": "opacity", "transition-duration": 150 } },
    { selector: "edge[kind = 'works_on']", style: { width: 2, "line-color": v("--c-project"), opacity: 0.75, "curve-style": "bezier", "target-arrow-shape": "triangle", "target-arrow-color": v("--c-project"), "arrow-scale": 0.7 } },
    // Network view: former teammates as faint dotted lines; invisible links pull teammates together.
    { selector: "edge[kind = 'colleague']", style: { width: 1.4, "line-style": "dotted", "line-color": v("--text-faint"), opacity: 0.7, "curve-style": "bezier" } },
    { selector: "edge[kind = 'teamlink']", style: { opacity: 0, width: 0, events: "no" } as unknown as cytoscape.Css.Edge },
    { selector: "node.net[teamColor]", style: { "border-color": "data(teamColor)", "border-width": 3.5 } },
    // Lens: the people who matter stay lit with their level; everyone else steps back.
    { selector: "node.lensdim", style: { opacity: 0.22 } },
    { selector: "node.lenslit", style: { label: "data(lensCaption)", "border-color": v("--scale-p2"), "border-width": 4, "underlay-color": v("--scale-p2"), "underlay-opacity": dark ? 0.22 : 0.14, "underlay-padding": 6, "underlay-shape": "ellipse", "z-index": 20 } },
    { selector: "edge[kind = 'ghost']", style: { width: 1.6, "line-style": "dashed", "line-dash-pattern": [6, 4], "line-color": v("--c-department"), opacity: 0.55, "curve-style": "bezier" } },
    { selector: "edge[kind = 'ghost'][label = 'employee']", style: { "line-style": "solid", opacity: 0.35 } },
    { selector: "edge[kind = 'relationship']", style: { width: 2.4, "line-color": "data(color)", opacity: 0.95, "line-style": "data(ls)" as unknown as "solid",
      "control-point-distances": [32], "underlay-color": "data(color)", "underlay-opacity": dark ? 0.22 : 0.1, "underlay-padding": 3 } },
    // The same relationship drawn again inside a shared unit.
    { selector: "edge[?echo]", style: { opacity: 0.6, width: 1.8, "underlay-opacity": 0 } },
    { selector: "edge[?past]", style: { "line-style": "dotted", opacity: 0.4, width: 1.2 } },
    { selector: ".faded", style: { opacity: 0.12 } },
    // A box's opacity would also fade everything inside it, so boxes are
    // dimmed through their fill, border and label only.
    { selector: ":parent.dim", style: { "background-opacity": 0.02, "border-opacity": 0.25, "text-opacity": 0.35 } },
    { selector: "node.hl", style: { "border-color": v("--accent"), "border-width": 4 } },
    { selector: "edge.hl", style: { width: 4, "line-color": v("--accent"), opacity: 1 } },
    // Path from me draws its own steps, so it shows in every view.
    { selector: "edge[kind = 'pathstep']", style: { width: 4, "line-color": v("--accent"), opacity: 1, "curve-style": "bezier", "line-style": "solid", events: "no" } as unknown as cytoscape.Css.Edge },
    { selector: "node[kind = 'person']:selected", style: { "border-color": v("--accent"), "border-width": 4, "underlay-color": v("--accent"), "underlay-opacity": 0.18, "underlay-padding": 8, "underlay-shape": "ellipse" } },
    { selector: ":parent:selected", style: { "border-color": v("--accent"), "border-width": 2.5, "border-opacity": 1 } },
  ] as cytoscape.StylesheetJson;
}

/**
 * Runs the nested layout, then checks it against the boxes Cytoscape really
 * draws: a long title or caption can make a box bigger than estimated, and
 * its neighbours would overlap it. Bigger boxes go back in as minimum sizes
 * until everything fits (a few passes at most). Nodes end up where they were,
 * so the caller can animate to the result.
 */
function settleNested(cy: Core, visible: cytoscape.CollectionReturnValue, nodes: LayoutNode[]): Positions {
  const leaves = visible.nodes().filter((n) => !n.isParent());
  const boxes = visible.nodes().filter((n) => n.isParent() || ORG_SET.has(n.data("kind")));
  const before = new Map(leaves.map((n) => [n.id(), { ...(n as NodeSingular).position() }]));
  const measured = new Map<string, Size>();
  let result = nestedLayout(nodes);
  for (let pass = 0; pass < 4; pass++) {
    cy.batch(() => leaves.forEach((n) => { const p = result.pos[n.id()]; if (p) n.position(p); }));
    let grew = false;
    boxes.forEach((b) => {
      const bb = b.boundingBox({ includeLabels: true });
      const est = result.sizes.get(b.id());
      if (!est) return;
      if (bb.w > est.w + 1 || bb.h > est.h + 1) grew = true;
      const m = measured.get(b.id());
      measured.set(b.id(), { w: Math.max(bb.w, m?.w ?? 0), h: Math.max(bb.h, m?.h ?? 0) });
    });
    if (!grew) break;
    result = nestedLayout(nodes, measured);
  }
  cy.batch(() => leaves.forEach((n) => { const p = before.get(n.id()); if (p) n.position(p); }));
  return result.pos;
}

/** Centre on me: one dashed ring per closeness level, labelled like the design. */
const RING_LABELS = ["", "Know directly", "One intro away", "Two or more intros", "No friendly path"];
const MAX_RING = RING_LABELS.length - 1;

/** Draws the closeness rings behind the graph, in screen coordinates. */
function drawRings(svg: SVGSVGElement | null, cy: Core | null, rings: { me: string; level: Map<string, number> } | null) {
  if (!svg) return;
  const meNode = rings && cy ? cy.getElementById(rings.me) : null;
  if (!rings || !cy || !meNode || meNode.empty() || !meNode.visible()) { svg.innerHTML = ""; return; }
  const c = meNode.position();
  const sum = new Map<number, { total: number; n: number; angles: number[] }>();
  cy.nodes(":visible").forEach((n) => {
    const l = rings.level.get(n.id());
    if (!l) return;
    const p = n.position();
    const s = sum.get(l) ?? { total: 0, n: 0, angles: [] };
    s.total += Math.hypot(p.x - c.x, p.y - c.y); s.n++;
    s.angles.push(Math.atan2(p.y - c.y, p.x - c.x));
    sum.set(l, s);
  });
  const z = cy.zoom(), pan = cy.pan();
  const cx = c.x * z + pan.x, cyy = c.y * z + pan.y, w = cy.width(), h = cy.height();
  let out = "";
  for (const [l, s] of [...sum.entries()].sort((a, b) => a[0] - b[0])) {
    const r = (s.total / s.n) * z;
    if (r < 4) continue;
    // The label goes on screen, as far as it can get from that ring's people
    // (upper half preferred, where it reads like a caption).
    let at = -Math.PI / 2, best = -Infinity;
    for (let k = 0; k < 72; k++) {
      const t = (k / 72) * 2 * Math.PI - Math.PI;
      const x = cx + Math.cos(t) * r, y = cyy + Math.sin(t) * r;
      if (x < 90 || x > w - 90 || y < 90 || y > h - 20) continue;
      const clear = Math.min(...s.angles.map((q) => { const d = Math.abs(q - t) % (2 * Math.PI); return Math.min(d, 2 * Math.PI - d); }));
      const score = clear * r - (Math.sin(t) > 0 ? 40 : 0);
      if (score > best) { best = score; at = t; }
    }
    out += `<circle cx="${cx}" cy="${cyy}" r="${r}" />`;
    // Just outside the ring, and only once there's room for it.
    if (best > -Infinity && r >= 70) out += `<text x="${cx + Math.cos(at) * (r + 12)}" y="${cyy + Math.sin(at) * (r + 12)}">${RING_LABELS[l]}</text>`;
  }
  svg.innerHTML = out;
}

/** Takes Path from me off the map. */
function clearPath(cy: Core) {
  cy.edges("[kind = 'pathstep']").remove();
  cy.elements().removeClass("hl");
}

export default function LandscapeView() {
  const { thumbs, route, openPerson, go, me } = useVault();
  const toast = useToast();
  const box = useRef<HTMLDivElement>(null);
  const cyRef = useRef<Core | null>(null);
  const [data, setData] = useState<Landscape | null>(null);
  const [view, setViewState] = useState<View>(route.target ? "org" : lastView);
  const setView = (v: View) => { lastView = v; setViewState(v); };
  const [showProjects, setShowProjects] = useState(true);
  const [mood, setMood] = useState<Mood>("all");
  // Network: one team at a time (a unit node id), and "centre on me".
  const [team, setTeam] = useState("");
  const [centred, setCentred] = useState(false);
  const centredRef = useRef(false);
  const ringsSvg = useRef<SVGSVGElement>(null);
  const ringsRef = useRef<{ me: string; level: Map<string, number> } | null>(null);
  centredRef.current = view === "network" && centred;
  // Org highlight ("who knows"): what to look at, and who comes up.
  const [lensTarget, setLensTarget] = useState<Target | null>(route.target ?? null);
  const [lensHits, setLensHits] = useState<Candidate[] | null>(null);
  const [lensOptions, setLensOptions] = useState<{ topics: Topic[]; projects: Project[]; units: OrgUnit[] } | null>(null);
  const show = useMemo<Record<Group, boolean>>(() => view === "network"
    ? { people: true, org: false, projects: false, relationships: true }
    : { people: true, org: true, projects: showProjects, relationships: false }, [view, showProjects]);
  const [selected, setSelected] = useState<LandscapeNode | null>(null);
  const [find, setFind] = useState("");
  const [pathInfo, setPathInfo] = useState<string | null>(null);
  // Re-applies the selection's highlight after filters change what's on screen.
  const refadeRef = useRef<() => void>(() => {});

  // Where the user has moved things, per mode ("units" = nested boxes, "free" = no boxes).
  // Kept in the vault so the arrangement survives switching tabs and restarts.
  const saved = useRef<Record<LayoutMode, Map<string, { x: number; y: number }>>>({ units: new Map(), free: new Map() });
  const modeRef = useRef<LayoutMode>(show.org ? "units" : "free");
  modeRef.current = show.org ? "units" : "free";

  useEffect(() => {
    const asMap = (ps: NodePosition[]) => new Map(ps.map((p) => [p.id, { x: p.x, y: p.y }]));
    Promise.all([api.landscape(), api.landscapePositions("units"), api.landscapePositions("free")])
      .then(([d, units, free]) => { saved.current = { units: asMap(units), free: asMap(free) }; setData(d); })
      .catch((e) => toast(errorText(e), "error"));
  }, [toast]);

  const outlines = useMemo(() => projectOutlines(data), [data]);

  const elements = useMemo<ElementDefinition[]>(() => {
    if (!data) return [];
    const maxDeg = Math.max(1, ...data.nodes.map((n) => n.degree));
    // People on a project but not in its teams (a PO, say) sit inside the
    // project's outline, captioned with their project role.
    const leadOf = new Map<string, string | null>();
    for (const o of outlines.values()) for (const l of o.leads) if (!l.copy) leadOf.set(l.node, l.role);
    const degreeOf = new Map(data.nodes.filter((n) => !n.ghost).map((n) => [n.ref_id, n.degree]));
    const nodes = data.nodes.map((n) => ({
      group: "nodes" as const,
      data: {
        ...n, id: n.id, me: n.is_me, parent: n.parent ?? undefined, home: n.parent ?? undefined,
        label: n.tag && n.kind !== "person" ? `${n.label} · ${n.tag}` : n.label,
        // People show their role (home unit, or the client unit for a ghost) on a second line.
        caption: n.kind === "person" ? personCaption(n.label, n.subtitle) : clip(n.label, 22),
        box: n.kind === "company" || n.kind === "department" || n.kind === "team" ? n.color || cssVar(`--c-${n.kind}`) : undefined,
        size: n.kind === "person"
          ? (n.ghost && n.tag !== "employee" ? 30 : 34 + Math.round(((degreeOf.get(n.ref_id) ?? n.degree) / maxDeg) * 22) + (n.is_me ? 6 : 0))
          : undefined,
        img: n.kind === "person" ? thumbs[n.ref_id] ?? initialsImage(n.ref_id, n.label) : undefined,
        outline: n.kind === "project" ? `${n.label}${n.tag ? " · ongoing" : ""}` : undefined,
        leadCaption: leadOf.has(n.id) ? personCaption(n.label, leadOf.get(n.id) ?? null) : undefined,
      },
    }));
    // A copy of a project lead whose home is elsewhere, like an external's ghost.
    const byId = new Map(data.nodes.map((n) => [n.id, n]));
    const leadCopies = [...outlines.entries()].flatMap(([project, o]) => o.leads.filter((l) => l.copy).flatMap((l) => {
      const p = byId.get(`p${l.ref}`);
      if (!p) return [];
      return [
        { group: "nodes" as const, data: {
          ...p, id: l.node, ghost: true, tag: "project", parent: undefined, home: undefined, projcopy: project, me: p.is_me,
          caption: personCaption(p.label, l.role), size: 30, img: thumbs[p.ref_id] ?? initialsImage(p.ref_id, p.label),
        } },
        { group: "edges" as const, data: { id: `ghost-${l.node}`, source: l.node, target: p.id, kind: "ghost", label: "project", value: 0, past: false, until: null } },
      ];
    }));
    const edges = data.edges.map((e) => ({
      group: "edges" as const,
      data: {
        ...e,
        color: e.kind === "relationship" ? scaleVar(e.value) : undefined,
        ls: e.value < 0 && e.kind === "relationship" ? "dashed" : "solid",
      },
    }));
    // When two people who know each other both appear in the same unit (say two
    // colleagues from the same employer working as externals at a client), draw
    // their relationship there too, not only between their home nodes.
    const copies = new Map<string, { id: string; unit: string }[]>();
    for (const n of data.nodes) {
      if (n.kind !== "person" || !n.parent) continue;
      const key = `p${n.ref_id}`;
      copies.set(key, [...(copies.get(key) ?? []), { id: n.id, unit: n.parent }]);
    }
    const echoes = edges.flatMap((e) => {
      if (e.data.kind !== "relationship") return [];
      const a = copies.get(e.data.source) ?? [];
      const b = copies.get(e.data.target) ?? [];
      return a.flatMap((x) => b
        .filter((y) => y.unit === x.unit && !(x.id === e.data.source && y.id === e.data.target))
        .map((y) => ({ group: "edges" as const, data: { ...e.data, id: `${e.data.id}@${x.unit}`, source: x.id, target: y.id, echo: true } })));
    });
    // Network view: teammates are pulled together by invisible links, and
    // each person's ring takes their home unit's colour.
    // A unit's own colour if it has one, else one of a few distinct hues so teams tell apart.
    const colourOf = (unit: string) => { const u = byId.get(unit); return u ? u.color || TEAM_HUES[u.ref_id % TEAM_HUES.length] : undefined; };
    const members = new Map<string, string[]>();
    for (const n of nodes) {
      const d = n.data;
      if (d.kind !== "person" || d.ghost || !d.home) continue;
      (d as Record<string, unknown>).teamColor = colourOf(d.home);
      members.set(d.home, [...(members.get(d.home) ?? []), d.id]);
    }
    const teamlinks = [...members.entries()].flatMap(([unit, ids]) => ids.length < 2 ? [] : ids.map((id, i) => ({
      group: "edges" as const, data: { id: `team-${unit}-${i}`, source: id, target: ids[(i + 1) % ids.length], kind: "teamlink", unit },
    })).slice(0, ids.length === 2 ? 1 : undefined));
    return [...nodes, ...leadCopies, ...edges, ...echoes, ...teamlinks];
  }, [data, thumbs, outlines]);

  const runLayout = useCallback((cy: Core, animate = true) => {
    const visible = cy.elements(":visible");
    if (visible.nodes().length === 0) return;
    const meNode = cy.nodes("[?me]").filter((n) => !n.data("ghost") && n.visible());
    if (centredRef.current && meNode.nonempty()) {
      // Centre on me: rings by how many steps away people are (friendly
      // relationships and shared teams, never a bad relationship).
      const dist = new Map<string, number>([[meNode.id(), 0]]);
      const links = visible.edges().filter((e) => e.data("kind") === "colleague" || e.data("kind") === "teamlink"
        || (e.data("kind") === "relationship" && (e.data("value") as number) >= 0));
      let frontier = [meNode.id()];
      for (let d = 1; frontier.length && d < 6; d++) {
        const next: string[] = [];
        for (const id of frontier) for (const e of links.filter((x) => x.data("source") === id || x.data("target") === id)) {
          const other = e.data("source") === id ? e.data("target") : e.data("source");
          if (!dist.has(other)) { dist.set(other, d); next.push(other); }
        }
        frontier = next;
      }
      // Levels as in the design: me, know directly, one intro away, two or
      // more, and nobody-friendly-links-to-them on the outside.
      const level = new Map<string, number>();
      visible.nodes().forEach((n) => { const d = dist.get(n.id()); level.set(n.id(), d === undefined ? MAX_RING : Math.min(d, MAX_RING - 1)); });
      ringsRef.current = { me: meNode.id(), level };
      visible.layout({
        name: "concentric", concentric: (n: cytoscape.NodeSingular) => 10 - (level.get(n.id()) ?? MAX_RING), levelWidth: () => 1,
        minNodeSpacing: 60, fit: true, padding: 80, animate, animationDuration: 400,
      } as cytoscape.LayoutOptions).run();
      return;
    }
    ringsRef.current = null;
    const mine = saved.current[visible.nodes(":parent").nonempty() ? "units" : "free"];
    const leaves = visible.nodes().filter((n) => !n.isParent());
    if (mine.size > 0 && leaves.every((n) => mine.has((n as NodeSingular).id()))) {
      // Everything on screen has a place the user chose: put it back exactly there.
      visible.layout({
        name: "preset", positions: (n: cytoscape.NodeSingular) => mine.get(n.id()) ?? n.position(),
        fit: true, padding: 80, animate, animationDuration: 350,
      } as cytoscape.LayoutOptions).run();
      return;
    }
    if (visible.nodes(":parent").nonempty()) {
      // Teams shown: nested boxes in a fixed arrangement.
      const layoutNodes = visible.nodes().map((n) => ({
        // A project outline is laid out like a unit box.
        id: n.id(), kind: n.data("kind") === "project" && n.isParent() ? "team" : n.data("kind"), outline: n.data("kind") === "project" && n.isParent(),
        parent: (n.data("parent") as string | undefined) ?? null, ghost: !!n.data("ghost"), label: n.data("label"), size: n.data("size") as number | undefined,
      }));
      const positions = settleNested(cy, visible, layoutNodes);
      visible.layout({
        name: "preset", positions: (n: cytoscape.NodeSingular) => mine.get(n.id()) ?? positions[n.id()] ?? n.position(),
        fit: true, padding: 80, animate, animationDuration: 350,
      } as cytoscape.LayoutOptions).run();
      return;
    }
    // Built-in CoSE force layout: fCoSE's dependency breaks under Tauri's frozen Object.prototype.
    // Anything new gets placed by the force layout, then moved nodes go back where the user left them.
    const restore = () => cy.batch(() => leaves.forEach((n) => { const p = mine.get(n.id()); if (p) n.position(p); }));
    visible.layout({
      stop: mine.size > 0 ? restore : undefined,
      name: "cose", randomize: true, animate: animate ? "end" : false, animationDuration: 450, fit: true, padding: 90,
      nodeRepulsion: () => 14000, idealEdgeLength: (e: cytoscape.EdgeSingular) => (e.data("kind") === "relationship" ? 130 : e.data("kind") === "teamlink" ? 70 : e.data("kind") === "colleague" ? 170 : 90),
      edgeElasticity: (e: cytoscape.EdgeSingular) => (e.data("kind") === "teamlink" ? 30 : e.data("kind") === "relationship" ? 80 : 120),
      gravity: 0.6, numIter: 1500, nodeOverlap: 12, componentSpacing: 90,
    } as cytoscape.LayoutOptions).run();
  }, []);

  // Create the graph once the data is in.
  useEffect(() => {
    if (!box.current || !data) return;
    const cy = cytoscape({ container: box.current, elements, style: buildStyle(), wheelSensitivity: 0.25, minZoom: 0.15, maxZoom: 3, boxSelectionEnabled: false });
    cyRef.current = cy;
    // Middle-drag, Space-drag and two-finger scroll pan without moving anything.
    const detachPan = attachPan(cy, box.current);

    // What a node lights up. A box: it, everything inside it and their links.
    // A person: every copy of them (home and other teams). Only lines that are
    // on screen count, so in Structure a relationship or a former team, which
    // aren't drawn, can't light up a box that looks unrelated. A project still
    // lights its teams and people, which is what hovering it is for.
    const litFor = (n: NodeSingular) => {
      const isProject = n.data("kind") === "project";
      const core = n.isParent() ? n.union(n.descendants())
        : n.data("kind") === "person" ? cy.nodes(`[kind = 'person'][ref_id = ${n.data("ref_id")}]`) : n;
      const edges = core.connectedEdges().filter((e) => e.visible()
        || (isProject && !e.data("past") && (e.data("kind") === "project" || e.data("kind") === "works_on")));
      const nodes = core.union(edges.connectedNodes().filter((m) => m.visible()));
      // The boxes around anything lit stay readable too.
      return nodes.union(edges).union(nodes.ancestors());
    };
    const fadeExcept = (lit: cytoscape.CollectionReturnValue | null) => cy.batch(() => {
      cy.elements().removeClass("faded dim");
      if (!lit) return;
      cy.elements().not(lit).not(":parent").addClass("faded");
      cy.nodes(":parent").not(lit).addClass("dim");
    });
    // A clicked node keeps its highlight; hovering something else previews
    // it, and leaving goes back to the selection.
    const selectedLit = () => {
      const s = cy.nodes(":selected").first();
      if (s.empty() || !s.visible()) return null;
      // A path from me stays readable along with the selection.
      const path = cy.elements("node.hl, edge[kind = 'pathstep']");
      return litFor(s).union(path).union(path.nodes().ancestors());
    };
    const clearFade = () => fadeExcept(selectedLit());
    refadeRef.current = clearFade;
    cy.on("mouseover", "node", (e) => fadeExcept(litFor(e.target as NodeSingular)));
    cy.on("mouseout", "node", clearFade);
    cy.on("select unselect", "node", clearFade);
    cy.on("tap", "node", (e) => {
      const d = e.target.data() as LandscapeNode;
      // A ghost stands for a person: inspect the person.
      setSelected(d.ghost ? (cy.getElementById(`p${d.ref_id}`).data() as LandscapeNode) ?? d : d);
    });
    cy.on("tap", (e) => { if (e.target === cy) { cy.elements().unselect(); setSelected(null); clearPath(cy); setPathInfo(null); } });
    cy.on("dbltap", "node[kind = 'person']", (e) => openPerson(e.target.data("ref_id")));
    // A small graph shouldn't be blown up to fill the screen.
    let ringFrame = 0;
    cy.on("render", () => {
      if (ringFrame) return;
      ringFrame = requestAnimationFrame(() => { ringFrame = 0; drawRings(ringsSvg.current, cy, centredRef.current ? ringsRef.current : null); });
    });
    cy.on("layoutstop", () => { if (cy.zoom() > 1.15) { cy.zoom(1.15); cy.center(cy.elements(":visible")); } });

    // Remember where the user drops things. Dragging a box moves everything in it.
    let pending: Map<string, NodePosition> = new Map();
    let timer: ReturnType<typeof setTimeout> | undefined;
    cy.on("dragfree", "node", (e) => {
      if (centredRef.current) return; // the rings are automatic
      const n = e.target as NodeSingular;
      const mode = modeRef.current;
      const moved = n.union(n.descendants()).nodes().filter((m) => !m.isParent());
      moved.forEach((m) => {
        const p = { id: m.id(), x: m.position("x"), y: m.position("y") };
        saved.current[mode].set(p.id, { x: p.x, y: p.y });
        pending.set(p.id, p);
      });
      // Pin the rest of the current arrangement too, so a later layout run doesn't shuffle it.
      cy.nodes(":visible").filter((m) => !m.isParent() && !saved.current[mode].has(m.id())).forEach((m) => {
        const p = { id: m.id(), x: m.position("x"), y: m.position("y") };
        saved.current[mode].set(p.id, { x: p.x, y: p.y });
        pending.set(p.id, p);
      });
      clearTimeout(timer);
      timer = setTimeout(() => {
        const batch = [...pending.values()];
        pending = new Map();
        api.saveLandscapePositions(mode, batch).catch((err) => toast(errorText(err), "error"));
      }, 400);
    });

    // Re-colour on theme / accent changes.
    const mo = new MutationObserver(() => cy.style(buildStyle()));
    mo.observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme", "data-accent"] });
    return () => { mo.disconnect(); detachPan(); cy.destroy(); cyRef.current = null; };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [data]);

  // Keep photos fresh without rebuilding the graph.
  useEffect(() => {
    const cy = cyRef.current;
    if (!cy) return;
    cy.nodes("[kind = 'person']").forEach((n) => { n.data("img", thumbs[n.data("ref_id")] ?? initialsImage(n.data("ref_id"), n.data("label"))); });
  }, [thumbs]);

  // Filters, then layout.
  useEffect(() => {
    const cy = cyRef.current;
    if (!cy) return;
    cy.batch(() => {
      // Hiding teams takes people out of their boxes (and drops the ghosts).
      // Project outlines sit where their teams were, and the teams go inside.
      const wrap = show.org && show.projects;
      const inside = new Map<string, string | null>();
      if (wrap) for (const [project, o] of outlines) {
        inside.set(project, o.parent);
        o.teams.forEach((t) => inside.set(t, project));
        o.leads.forEach((l) => inside.set(l.node, project));
      }
      // Parents first, so a team never moves into a project that is still inside it.
      const all = cy.nodes();
      all.filter((n) => n.data("kind") === "project").forEach((n) => {
        const want = inside.get(n.id()) ?? null;
        if (((n.data("parent") as string | undefined) ?? null) !== want) n.move({ parent: want });
      });
      all.filter((n) => n.data("kind") !== "project").forEach((n) => {
        const home = n.data("home") as string | undefined;
        const want = show.org ? (inside.has(n.id()) ? inside.get(n.id())! : home ?? null) : null;
        if (((n.data("parent") as string | undefined) ?? null) !== want) n.move({ parent: want });
        const lead = n.data("leadCaption") as string | undefined;
        if (lead) {
          if (n.data("baseCaption") === undefined) n.data("baseCaption", n.data("caption"));
          n.data("caption", inside.has(n.id()) ? lead : n.data("baseCaption"));
        }
      });
      // Org draws no lines: who works on what shows through the
      // boxes, and hovering a project lights its people and teams. Past
      // units live on the person's History tab.
      cy.edges("[kind = 'project'], [kind = 'works_on'], [kind = 'member'], [kind = 'ghost']").style("display", "none");
      const network = view === "network";
      cy.edges("[kind = 'colleague'], [kind = 'teamlink']").style("display", network ? "element" : "none");
      cy.nodes("[kind = 'person']").toggleClass("net", network);
      cy.nodes().forEach((n) => {
        const visible = show[GROUP_OF[n.data("kind") as LandscapeKind]] && (!n.data("ghost") || show.org) && (!n.data("projcopy") || wrap);
        n.style("display", visible ? "element" : "none");
      });
      cy.edges("[kind = 'relationship']").forEach((e) => {
        const v = e.data("value") as number;
        const ok = show.relationships && (mood === "all" || (mood === "friendly" ? v > 0 : v < 0)) && (!e.data("echo") || show.org);
        e.style("display", ok ? "element" : "none");
      });
      // Network, one team at a time: its people (sub-teams too) and whoever they're linked to.
      if (network && team) {
        const inTeam = (n: NodeSingular) => {
          for (let u = n.data("home") as string | undefined, i = 0; u && i < 50; u = cy.getElementById(u).data("home") ?? cy.getElementById(u).data("parent"), i++) if (u === team) return true;
          return false;
        };
        const core = cy.nodes("[kind = 'person']").filter((n) => !n.data("ghost") && inTeam(n));
        const links = core.connectedEdges().filter((e) => e.style("display") !== "none" && e.data("kind") !== "teamlink");
        const keep = core.union(links.connectedNodes());
        cy.nodes("[kind = 'person']").not(keep).style("display", "none");
      }
    });
    runLayout(cy, false);
    refadeRef.current();
    const focus = route.focus;
    if (focus) {
      const n = cy.getElementById(focus);
      if (n.nonempty()) { n.select(); setSelected(n.data()); cy.animate({ center: { eles: n }, zoom: 1.3 }, { duration: 400 }); }
    }
  }, [show, mood, data, runLayout, route.focus, outlines, view, team, centred]);

  // Highlight: ask Who to ask, then light up the people it names.
  const highlighting = view === "org" && !!lensTarget;
  useEffect(() => {
    if (view !== "org") return;
    if (!lensOptions) {
      Promise.all([api.listTopics(), api.listProjects(), api.listOrgUnits()])
        .then(([topics, projects, units]) => setLensOptions({ topics, projects, units }))
        .catch((e) => toast(errorText(e), "error"));
    }
    if (!lensTarget) { setLensHits(null); return; }
    api.whoToAsk(lensTarget).then(setLensHits).catch((e) => { toast(errorText(e), "error"); setLensHits(null); });
  }, [view, lensTarget, lensOptions, toast]);

  useEffect(() => {
    const cy = cyRef.current;
    if (!cy) return;
    cy.batch(() => {
      cy.nodes().removeClass("lensdim lenslit");
      if (!highlighting || !lensHits) return;
      const hits = new Map(lensHits.map((c) => [c.person.id, c]));
      cy.nodes("[kind = 'person']").forEach((n) => {
        const c = hits.get(n.data("ref_id") as number);
        if (!c) { n.addClass("lensdim"); return; }
        n.data("lensCaption", personCaption(n.data("label"), shortReason(c.reasons[0])));
        n.addClass("lenslit");
      });
      cy.nodes("[kind = 'project']").filter((n) => !n.isParent()).addClass("lensdim");
    });
  }, [highlighting, lensHits, data, show]);

  // Clicking empty space, Close or Esc lets go of the selection and its highlight.
  const deselect = useCallback(() => {
    const cy = cyRef.current;
    setSelected(null);
    setPathInfo(null);
    if (cy) { clearPath(cy); cy.elements().unselect(); }
  }, []);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented) return;
      const t = e.target as HTMLElement | null;
      if (t && (t.tagName === "INPUT" || t.tagName === "SELECT" || t.tagName === "TEXTAREA" || t.isContentEditable)) return;
      deselect();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [deselect]);

  const resetLayout = async () => {
    const mode = modeRef.current;
    try {
      await api.resetLandscapePositions(mode);
      saved.current[mode] = new Map();
      if (cyRef.current) runLayout(cyRef.current);
      toast("Layout reset");
    } catch (e) { toast(errorText(e), "error"); }
  };

  const focusOn = (id: string) => {
    const cy = cyRef.current;
    const n = cy?.getElementById(id);
    if (!cy || !n || n.empty()) return;
    cy.elements().unselect();
    n.select();
    setSelected(n.data());
    cy.animate({ center: { eles: n }, zoom: Math.max(cy.zoom(), 1.2) }, { duration: 350 });
  };

  const showPath = async (node: LandscapeNode) => {
    const cy = cyRef.current;
    if (!cy) return;
    clearPath(cy);
    try {
      const path = await api.introPath(node.ref_id);
      if (!path) { setPathInfo(`No friendly path from you to ${node.label} yet.`); return; }
      const ids = path.map((p) => `p${p.id}`);
      cy.batch(() => ids.forEach((id, i) => {
        cy.getElementById(id).addClass("hl");
        if (i > 0) cy.add({ group: "edges", data: { id: `path-${i}`, source: ids[i - 1], target: id, kind: "pathstep" } });
      }));
      refadeRef.current();
      cy.animate({ fit: { eles: cy.nodes().filter((n) => ids.includes(n.id())), padding: 120 } }, { duration: 400 });
      setPathInfo(path.length === 1 ? "That's you." : `${path.length - 2} ${path.length - 2 === 1 ? "introduction" : "introductions"} away: ${path.map((p) => p.name.split(" ")[0]).join(" → ")}`);
    } catch (e) {
      setPathInfo(errorText(e));
    }
  };

  const neighbours = useMemo(() => {
    if (!selected || !data) return [];
    const byId = new Map(data.nodes.map((n) => [n.id, n]));
    return data.edges
      .filter((e) => e.kind !== "ghost" && (e.source === selected.id || e.target === selected.id))
      .map((e) => ({ edge: e, other: byId.get(e.source === selected.id ? e.target : e.source)! }))
      .filter((x) => x.other);
  }, [selected, data]);

  // Which boxes a person is in (home first, then where they work as an
  // external), or what an org unit holds.
  const placement = useMemo(() => {
    if (!selected || !data) return [] as { node: LandscapeNode; tag: string | null }[];
    const byId = new Map(data.nodes.map((n) => [n.id, n]));
    if (selected.kind === "person") {
      const home = selected.parent ? byId.get(selected.parent) : undefined;
      const ghosts = data.nodes.filter((n) => n.ghost && n.ref_id === selected.ref_id && n.parent);
      return [
        ...(home ? [{ node: home, tag: null }] : []),
        ...ghosts.map((g) => ({ node: byId.get(g.parent!)!, tag: kindTag(g.tag) })).filter((x) => x.node),
      ];
    }
    return data.nodes.filter((n) => n.parent === selected.id).map((n) => ({ node: n, tag: n.ghost ? kindTag(n.tag) : null }));
  }, [selected, data]);

  const target: Target | null = selected
    ? selected.kind === "project" ? { type: "project", id: selected.ref_id }
    : selected.kind !== "person" ? { type: "org_unit", id: selected.ref_id } : null
    : null;

  const zoom = (f: number) => { const cy = cyRef.current; if (cy) cy.animate({ zoom: { level: cy.zoom() * f, renderedPosition: { x: cy.width() / 2, y: cy.height() / 2 } } }, { duration: 150 }); };

  if (data && data.nodes.filter((n) => n.kind === "person").length < 2) {
    return (
      <>
        <header className="page-head"><h1>Landscape</h1></header>
        <div className="page-body"><EmptyState icon={Waypoints} title="Your landscape is empty"
          action={<Button variant="primary" icon={User} onClick={() => go({ view: "people", personId: -1 })}>Add person</Button>}>
          Add a few people, their units, projects and how they get along, and this becomes a map of your workplace.
        </EmptyState></div>
      </>
    );
  }

  const lensValue = lensTarget ? `${lensTarget.type}:${lensTarget.id}` : "";
  const unitList = lensOptions ? unitOptions(lensOptions.units) : [];
  const teamList = data ? unitOptions(data.nodes.filter((n) => n.kind === "company" || n.kind === "department" || n.kind === "team").map((n) => ({
    id: n.ref_id, name: n.label, alias: "", parent_id: n.parent ? Number(n.parent.slice(1)) : null,
  }) as unknown as OrgUnit)) : [];

  return (
    <div className="landscape">
      <svg className="ls-rings" ref={ringsSvg} aria-hidden />
      <div className="cy" ref={box} aria-label={view === "network" ? "Graph of people and how they get along" : "Map of units, projects and people"} />
      <div className="float ls-toolbar">
        <form className="input-icon" onSubmit={(e) => { e.preventDefault(); const n = data?.nodes.find((x) => x.label.toLowerCase().includes(find.trim().toLowerCase())); if (n && find.trim()) focusOn(n.id); }}>
          <Search size={14} aria-hidden />
          <input className="input" list="ls-find" placeholder="Find…" value={find} onChange={(e) => setFind(e.target.value)} aria-label="Find in landscape" style={{ height: 30 }} />
          <datalist id="ls-find">{data?.nodes.map((n) => <option key={n.id} value={n.label} />)}</datalist>
        </form>
        <span className="sep" />
        <Segmented label="View" value={view} onChange={(v) => { setView(v); deselect(); }} options={[
          { value: "org", label: "Structure" }, { value: "network", label: "Network" },
        ]} />
        <span className="sep" />
        {view === "org" && (
          <button type="button" className="chip toggle" aria-pressed={showProjects} onClick={() => setShowProjects((v) => !v)}>
            <ENTITY.project.icon size={13} style={{ color: ENTITY.project.color }} /><span>Projects</span>
          </button>
        )}
        {view === "network" && (
          <>
            <Segmented label="Relationships" value={mood} onChange={setMood} options={[
              { value: "all", label: "All" }, { value: "friendly", label: "Friendly" }, { value: "tensions", label: "Tensions" },
            ]} />
            <select className="select" aria-label="Team" value={team} onChange={(e) => setTeam(e.target.value)} style={{ height: 30, width: 190 }}>
              <option value="">All teams</option>
              {teamList.map((o) => <option key={o.id} value={`o${o.id}`}>{o.label}</option>)}
            </select>
            {me && (
              <button type="button" className="chip toggle" aria-pressed={centred} onClick={() => setCentred((v) => !v)} title="Rings by how many introductions away people are">
                <Crosshair size={13} aria-hidden /><span>Centre on me</span>
              </button>
            )}
          </>
        )}
        {view === "org" && (
          <select className="select" aria-label="Highlight" value={lensValue} style={{ height: 30, width: 230 }} title="Light up the people who know a skill, project or unit"
            onChange={(e) => { const [type, id] = e.target.value.split(":"); setLensTarget(type ? { type: type as Target["type"], id: Number(id) } : null); }}>
            <option value="">Highlight who knows…</option>
            {!!lensOptions?.topics.length && <optgroup label="Skills & topics">{sortBy(lensOptions.topics, (t) => t.name).map((t) => <option key={`t${t.id}`} value={`topic:${t.id}`}>{t.name}</option>)}</optgroup>}
            {!!lensOptions?.projects.length && <optgroup label="Projects">{sortBy(lensOptions.projects, (p) => p.name).map((p) => <option key={`j${p.id}`} value={`project:${p.id}`}>{p.name}</option>)}</optgroup>}
            {!!unitList.length && <optgroup label="Units">{unitList.map((u) => <option key={`o${u.id}`} value={`org_unit:${u.id}`}>{u.label}</option>)}</optgroup>}
          </select>
        )}
        {view === "org" && lensTarget && <IconButton icon={X} label="Clear highlight" onClick={() => setLensTarget(null)} />}
        {!(view === "network" && centred) && !highlighting && <IconButton icon={RotateCcw} label="Reset layout" onClick={resetLayout} />}
      </div>

      {highlighting && !selected && lensHits && (
        <aside className="float ls-inspector" aria-label="Who knows it">
          {lensTarget && (
            <>
              <div className="overline">Who to ask · {lensHits.length}</div>
              <ul className="conn" style={{ maxHeight: "none" }}>
                {lensHits.slice(0, 15).map((c) => (
                  <li key={c.person.id} onClick={() => focusOn(`p${c.person.id}`)} style={{ alignItems: "flex-start" }}>
                    <Avatar id={c.person.id} name={c.person.name} src={thumbs[c.person.id]} size={24} />
                    <span className="grow"><span className="truncate" style={{ display: "block", fontWeight: 600 }}>{c.person.name}</span><span className="faint">{c.reasons.slice(0, 2).join(" · ")}</span></span>
                  </li>
                ))}
                {!lensHits.length && <li className="faint">Nobody yet. Add skills or members to people to see them here.</li>}
              </ul>
              <Button size="sm" variant="ghost" icon={Sparkles} onClick={() => go({ view: "who", target: lensTarget })}>Open in Who to ask</Button>
            </>
          )}
        </aside>
      )}

      {selected && (
        <aside className="float ls-inspector" aria-label={selected.label}>
          <div className="head">
            {selected.kind === "person"
              ? <Avatar id={selected.ref_id} name={selected.label} src={thumbs[selected.ref_id]} size={44} me={selected.is_me} />
              : <EntityIcon kind={selected.kind} />}
            <div className="grow">
              <h2 className="truncate">{selected.label}</h2>
              <div className="xs muted truncate">{selected.subtitle ?? ENTITY[selected.kind].label}</div>
            </div>
            <IconButton icon={X} label="Close" size="sm" onClick={deselect} />
          </div>
          <div className="row wrap">
            {selected.kind === "person" && <Button size="sm" variant="primary" icon={User} onClick={() => openPerson(selected.ref_id)}>Open profile</Button>}
            {selected.kind === "person" && me && !selected.is_me && <Button size="sm" icon={RouteIcon} onClick={() => showPath(selected)}>Path from me</Button>}
            {target && <Button size="sm" variant="primary" icon={Sparkles} onClick={() => go({ view: "who", target })}>Who to ask</Button>}
          </div>
          {pathInfo && <p className="xs muted" style={{ marginTop: 10 }}>{pathInfo}</p>}
          {!!placement.length && (
            <>
              <div className="overline" style={{ marginTop: 16 }}>{selected.kind === "person" ? "Works in" : "Inside"} · {placement.length}</div>
              <ul className="conn">
                {placement.map(({ node, tag }) => (
                  <li key={node.id} onClick={() => focusOn(node.ghost ? `p${node.ref_id}` : node.id)}>
                    {node.kind === "person" ? <Avatar id={node.ref_id} name={node.label} src={thumbs[node.ref_id]} size={20} /> : <EntityIcon kind={node.kind} size="sm" />}
                    <span className="grow truncate">{node.label}{node.kind !== "person" && node.tag ? <span className="faint"> · {node.tag}</span> : null}</span>
                    {tag && <span className="kind-tag">{tag}</span>}
                  </li>
                ))}
              </ul>
            </>
          )}
          <div className="overline" style={{ marginTop: 16 }}>Connections · {neighbours.length}</div>
          <ul className="conn">
            {neighbours.map(({ edge, other }) => (
              <li key={edge.id} onClick={() => focusOn(other.id)}>
                {other.kind === "person" ? <Avatar id={other.ref_id} name={other.label} src={thumbs[other.ref_id]} size={20} /> : <EntityIcon kind={other.kind} size="sm" />}
                <span className="grow truncate" style={edge.past ? { opacity: 0.6 } : undefined}>{other.label}{edge.label ? <span className="faint"> · {edge.label}</span> : null}{edge.past ? <span className="faint"> · until {monthYear(edge.until)}</span> : null}</span>
                {edge.kind === "relationship" && <ScalePill value={edge.value} />}
              </li>
            ))}
            {!neighbours.length && <li className="faint">Not connected to anything yet.</li>}
          </ul>
        </aside>
      )}

      <div className="float ls-legend" aria-label="Legend">
        <span className="item"><span className="sw circle" style={{ "--sw": "var(--c-person)" } as React.CSSProperties} />Person</span>
        {view === "network" ? (
          <>
            <span className="item"><span className="line" style={{ "--sw": "var(--scale-p2)" } as React.CSSProperties} />Close</span>
            <span className="item"><span className="sw circle ring" style={{ "--sw": "var(--c-team)" } as React.CSSProperties} />Ring colour = team</span>
            <span className="item"><span className="line" style={{ "--sw": "var(--scale-p1)" } as React.CSSProperties} />Friendly</span>
            <span className="item"><span className="line dot" style={{ "--sw": "var(--text-faint)" } as React.CSSProperties} />Former colleagues</span>
            <span className="item"><span className="line dash" style={{ "--sw": "var(--scale-n1)" } as React.CSSProperties} />Cool</span>
            <span className="item" />
            <span className="item"><span className="line dash" style={{ "--sw": "var(--scale-n2)" } as React.CSSProperties} />Hostile</span>
          </>
        ) : (
          <>
            <span className="item"><span className="sw box" style={{ "--sw": "var(--c-team)" } as React.CSSProperties} />Unit</span>
            <span className="item"><span className="sw diamond" style={{ "--sw": "var(--c-project)" } as React.CSSProperties} />Project</span>
            <span className="item"><span className="sw circle ghost" style={{ "--sw": "var(--c-department)" } as React.CSSProperties} />External</span>
            {highlighting && <span className="item"><span className="sw circle" style={{ "--sw": "var(--scale-p2)" } as React.CSSProperties} />Knows it</span>}
          </>
        )}
      </div>
      <div className="float ls-zoom">
        <IconButton icon={Plus} label="Zoom in" onClick={() => zoom(1.25)} />
        <IconButton icon={Minus} label="Zoom out" onClick={() => zoom(0.8)} />
        <IconButton icon={Maximize} label="Fit everything" onClick={() => cyRef.current?.animate({ fit: { eles: cyRef.current.elements(":visible"), padding: 60 } }, { duration: 300 })} />
        {me && <IconButton icon={Focus} label="Find me" onClick={() => focusOn(`p${me.id}`)} />}
      </div>
    </div>
  );
}

/** "Expert at Kubernetes" → "Expert", "Works on project X (PM)" → "PM"… short enough to sit under a name. */
// Being an employee is the norm, so only External and Contractor get a tag.
function kindTag(tag: string | null | undefined): string | null {
  return tag && tag !== "employee" && tag in MEMBERSHIP_KIND_LABELS ? MEMBERSHIP_KIND_LABELS[tag as MembershipKind] : null;
}

function shortReason(r: string | undefined) {
  if (!r) return null;
  const role = r.match(/\(([^)]+)\)$/);
  if (role) return role[1];
  const at = r.match(/^(Expert|Good|Weak|Very weak) (at|in) /);
  if (at) return at[1];
  return r;
}

function personCaption(name: string, role: string | null | undefined) {
  return role ? `${clip(name, 20)}\n${clip(role, 20)}` : clip(name, 22);
}

interface Outline {
  /** The unit box the outline sits in. */
  parent: string | null;
  /** Unit node ids drawn inside it. */
  teams: string[];
  /** People on the project who aren't in its teams: the person node itself
   * when their home is the outline's unit, otherwise a copy (`copy`). */
  leads: { node: string; ref: number; role: string | null; copy: boolean }[];
}

/**
 * Projects drawn as an outline around their teams: only when every team on
 * the project sits in the same unit, and a team goes in one outline at most
 * (projects with more teams claim first). Other links stay as lines.
 */
function projectOutlines(data: Landscape | null): Map<string, Outline> {
  const out = new Map<string, Outline>();
  if (!data) return out;
  const parentOf = new Map(data.nodes.map((n) => [n.id, n.parent ?? null]));
  const teams = new Map<string, string[]>();
  for (const e of data.edges) if (e.kind === "works_on") teams.set(e.target, [...(teams.get(e.target) ?? []), e.source]);
  const taken = new Set<string>();
  const order = [...teams.entries()].sort((a, b) => b[1].length - a[1].length || a[0].localeCompare(b[0]));
  for (const [project, ts] of order) {
    const parents = new Set(ts.map((t) => parentOf.get(t) ?? null));
    if (parents.size !== 1 || ts.some((t) => taken.has(t))) continue;
    ts.forEach((t) => taken.add(t));
    out.set(project, { parent: [...parents][0], teams: ts, leads: [] });
  }
  if (!out.size) return out;

  // Units each person is in (home and ghost copies), to tell team members from leads.
  const unitsOf = new Map<number, string[]>();
  for (const n of data.nodes) if (n.kind === "person" && n.parent) unitsOf.set(n.ref_id, [...(unitsOf.get(n.ref_id) ?? []), n.parent]);
  const within = (unit: string, roots: Set<string>) => {
    for (let u: string | null = unit, i = 0; u && i < 50; u = parentOf.get(u) ?? null, i++) if (roots.has(u)) return true;
    return false;
  };
  const moved = new Set<string>();
  for (const e of data.edges) {
    const o = e.kind === "project" && !e.past ? out.get(e.target) : undefined;
    if (!o) continue;
    const ref = Number(e.source.slice(1));
    const roots = new Set(o.teams);
    if ((unitsOf.get(ref) ?? []).some((u) => within(u, roots))) continue;
    const home = parentOf.get(e.source) ?? null;
    const inPlace = home !== null && home === o.parent && !moved.has(e.source);
    if (inPlace) moved.add(e.source);
    o.leads.push({ node: inPlace ? e.source : `g${ref}-${e.target}`, ref, role: e.label, copy: !inPlace });
  }
  return out;
}

/** Cuts a label to `n` characters with an ellipsis (wrapped person labels don't ellipsize by themselves). */
function clip(s: string, n: number) {
  return s.length > n ? `${s.slice(0, n - 1).trimEnd()}…` : s;
}
