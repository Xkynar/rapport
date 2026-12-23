// A deterministic layout for the Landscape when teams are shown: org units
// are nested boxes, their people sit inside in a grid, and sibling units sit
// side by side, like an org chart: companies in a row, each company's
// departments in a row inside it, each department's teams in a row inside
// that. A row only wraps when keeping it whole would make its box far wider
// than it is tall, and the top level wraps to roughly fit a screen. Force
// layouts (CoSE) blow compound boxes up to huge sizes, and a fixed
// arrangement is easier to read and stays put between visits.
//
// Only leaf positions are returned: Cytoscape sizes each box to fit what is
// inside it (plus the box padding set in the stylesheet), and widens it for a
// title longer than its contents. Box sizes here are estimates, so the caller
// can measure the real boxes and pass them back in (`measured`) for another
// pass, so that nothing overlaps.

export interface Size { w: number; h: number }

export interface LayoutNode {
  id: string;
  kind: string;
  /** The box this node sits in, if any. */
  parent: string | null;
  ghost?: boolean;
  label?: string;
  /** A person's photo diameter; their tops line up so sibling boxes do too. */
  size?: number;
  /** A project drawn as an outline around its teams (less padding than a unit box). */
  outline?: boolean;
}

export type Positions = Record<string, { x: number; y: number }>;

const ORG = new Set(["company", "department", "team"]);
const CELL_W = 112; // a person and their label
const CELL_H = 118; // room for the name and role under the photo
const PAD = 32; // unit box padding (30px in the stylesheet) + a little air
const OUTLINE_PAD = 28; // project outline padding (26px)
const LABEL_SPILL = 18; // a person's caption (130px) is wider than their cell
const LABEL = 20; // room for the box title above its content (keeps a box of people and a box of boxes top-aligned)
const GAP = 36; // between sibling boxes
const EMPTY_W = 150; // a unit with nothing inside is a small tile
const EMPTY_H = 46; // 26px tile + 10px padding top and bottom
/** Inside a box, siblings stay in one row until the box gets wider than this many times its height. */
const MAX_INNER_ASPECT = 6;
/** Companies stay in one row until the map gets wider than this many times its height (a wide screen, plus room to pan). */
const MAX_ROOT_ASPECT = 2.8;

/** Width and height of `boxes` laid out in `rows`, with `gap` between them. */
function rowsSize(boxes: Size[], rows: number[][], gap: number): Size {
  let w = 0;
  let h = 0;
  for (const row of rows) {
    w = Math.max(w, row.reduce((a, i, k) => a + boxes[i].w + (k ? gap : 0), 0));
    h += (h ? gap : 0) + Math.max(...row.map((i) => boxes[i].h));
  }
  return { w, h };
}

/** Every distinct way to flow `boxes` left to right in order, from one row to one per row. */
function flows(boxes: Size[], gap: number): number[][][] {
  const out: number[][][] = [];
  const seen = new Set<string>();
  for (let perRow = boxes.length; perRow >= 1; perRow--) {
    // Wrap at the widest run of `perRow` neighbours, so no row holds more.
    let limit = 0;
    for (let i = 0; i + perRow <= boxes.length; i++) {
      limit = Math.max(limit, boxes.slice(i, i + perRow).reduce((a, b, k) => a + b.w + (k ? gap : 0), 0));
    }
    const rows: number[][] = [];
    let row: number[] = [];
    let w = 0;
    boxes.forEach((b, i) => {
      if (row.length && w + gap + b.w > limit) { rows.push(row); row = []; w = 0; }
      w += (row.length ? gap : 0) + b.w;
      row.push(i);
    });
    if (row.length) rows.push(row);
    const key = rows.map((r) => r.length).join(",");
    if (!seen.has(key)) { seen.add(key); out.push(rows); }
  }
  return out;
}

export function nestedLayout(nodes: LayoutNode[], measured: Map<string, Size> = new Map()): { pos: Positions; sizes: Map<string, Size> } {
  const children = new Map<string | null, LayoutNode[]>();
  const ids = new Set(nodes.map((n) => n.id));
  for (const n of nodes) {
    const p = n.parent && ids.has(n.parent) ? n.parent : null;
    children.set(p, [...(children.get(p) ?? []), n]);
  }
  const people = (id: string) =>
    (children.get(id) ?? []).filter((n) => !ORG.has(n.kind))
      // Home members first, then the externals working there.
      .sort((a, b) => Number(!!a.ghost) - Number(!!b.ghost) || (a.label ?? "").localeCompare(b.label ?? ""));
  const units = (id: string | null) => (children.get(id) ?? []).filter((n) => ORG.has(n.kind));

  const sizes = new Map<string, Size>();
  /** How each unit's sub-units are split into rows (indices into units(id)). */
  const rowsOf = new Map<string, number[][]>();
  // A wide-ish grid, evened out so the last row isn't a lone straggler (4 people: 2 × 2, not 3 + 1).
  const gridCols = (n: number) => {
    const cols = Math.max(1, Math.min(n, Math.ceil(Math.sqrt(n * 1.8))));
    return Math.ceil(n / Math.ceil(n / cols));
  };

  const padOf = (u: LayoutNode) => (u.outline ? OUTLINE_PAD : PAD);
  // Never smaller than the box really turned out last time (a long title, say).
  const atLeast = (u: LayoutNode, s: Size): Size => {
    const m = measured.get(u.id);
    return m ? { w: Math.max(s.w, Math.ceil(m.w)), h: Math.max(s.h, Math.ceil(m.h)) } : s;
  };

  const measure = (u: LayoutNode): Size => {
    const ps = people(u.id);
    const subs = units(u.id);
    if (!ps.length && !subs.length) {
      const s = atLeast(u, { w: EMPTY_W, h: EMPTY_H });
      sizes.set(u.id, s);
      return s;
    }
    const PAD = padOf(u);
    const cols = gridCols(ps.length);
    const gridW = ps.length ? cols * CELL_W + LABEL_SPILL : 0;
    const gridH = ps.length ? Math.ceil(ps.length / cols) * CELL_H : 0;
    const subSizes = subs.map(measure);
    const boxOf = (rows: number[][]): Size => {
      const sub = rowsSize(subSizes, rows, GAP);
      return {
        w: Math.max(gridW, sub.w) + 2 * PAD,
        h: LABEL + gridH + (gridH && sub.h ? GAP : 0) + sub.h + 2 * PAD,
      };
    };
    // Keep siblings in as few rows as possible (one, ideally) while the box
    // stays a sensible shape; failing that, the least lopsided split.
    const options = flows(subSizes, GAP);
    const fits = options.find((rows) => { const b = boxOf(rows); return b.w <= MAX_INNER_ASPECT * b.h; });
    const rows = fits ?? options[options.length - 1] ?? [];
    rowsOf.set(u.id, rows);
    const s = atLeast(u, boxOf(rows));
    sizes.set(u.id, s);
    return s;
  };

  const pos: Positions = {};

  // Place a unit's contents with its box's top-left corner at (x, y).
  const place = (u: LayoutNode, x: number, y: number) => {
    const size = sizes.get(u.id)!;
    const ps = people(u.id);
    const subs = units(u.id);
    if (!ps.length && !subs.length) {
      // Top-aligned with its neighbours.
      pos[u.id] = { x: x + size.w / 2, y: y + EMPTY_H / 2 };
      return;
    }
    const PAD = padOf(u);
    const inner = size.w - 2 * PAD;
    let cy = y + PAD + LABEL;
    if (ps.length) {
      const cols = gridCols(ps.length);
      const gridW = cols * CELL_W;
      const x0 = x + PAD + (inner - gridW) / 2;
      ps.forEach((p, i) => {
        pos[p.id] = { x: x0 + (i % cols) * CELL_W + CELL_W / 2, y: cy + Math.floor(i / cols) * CELL_H + 16 + (p.size ?? 40) / 2 };
      });
      cy += Math.ceil(ps.length / cols) * CELL_H + (subs.length ? GAP : 0);
    }
    const subSizes = subs.map((s) => sizes.get(s.id)!);
    for (const row of rowsOf.get(u.id) ?? []) {
      const rowW = row.reduce((a, i, k) => a + subSizes[i].w + (k ? GAP : 0), 0);
      let cx = x + PAD + (inner - rowW) / 2;
      for (const i of row) {
        place(subs[i], cx, cy);
        cx += subSizes[i].w + GAP;
      }
      cy += Math.max(...row.map((i) => subSizes[i].h)) + GAP;
    }
  };

  // Top-level boxes side by side, wrapped into as few rows as keep the
  // whole map about the shape of a (wide) screen.
  const roots = units(null);
  const rootSizes = roots.map(measure);
  const rootOptions = flows(rootSizes, GAP * 2);
  const rootRows = rootOptions.find((rows) => { const b = rowsSize(rootSizes, rows, GAP * 2); return b.w <= MAX_ROOT_ASPECT * b.h; })
    ?? rootOptions[rootOptions.length - 1] ?? [];
  let y = 0;
  const width = rowsSize(rootSizes, rootRows, GAP * 2).w;
  for (const row of rootRows) {
    const rowW = row.reduce((a, i, k) => a + rootSizes[i].w + (k ? GAP * 2 : 0), 0);
    let x = (width - rowW) / 2;
    for (const i of row) { place(roots[i], x, y); x += rootSizes[i].w + GAP * 2; }
    y += Math.max(...row.map((i) => rootSizes[i].h)) + GAP * 2;
  }

  // Everything outside the boxes goes in rows underneath: people without a
  // team, then projects.
  const loose = (children.get(null) ?? []).filter((n) => !ORG.has(n.kind));
  const groups = [
    loose.filter((n) => n.kind === "person"),
    loose.filter((n) => n.kind === "project"),
  ];
  const perRow = Math.max(4, Math.floor(Math.max(width, 600) / CELL_W));
  for (const g of groups) {
    if (!g.length) continue;
    for (let i = 0; i < g.length; i += perRow) {
      const row = g.slice(i, i + perRow);
      const rowW = row.length * CELL_W;
      const x0 = Math.max(0, (width - rowW) / 2);
      row.forEach((n, k) => { pos[n.id] = { x: x0 + k * CELL_W + CELL_W / 2, y: y + CELL_H / 2 }; });
      y += CELL_H;
    }
    y += GAP;
  }
  return { pos, sizes };
}
