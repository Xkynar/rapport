// End-to-end check: the Org view's auto layout puts sibling units side by
// side (companies in rows, each company's departments in one row), with a
// larger sample org (?big). Runs against the mock build.
process.env.VITE_CONFIG_NATIVE_IGNORE_WARNING ??= "true";
import { preview } from "vite";
import { fileURLToPath } from "node:url";
import * as pw from "playwright";

const root = fileURLToPath(new URL("..", import.meta.url));
const browsers = (process.env.E2E_BROWSERS || "chromium").split(",").map((s) => s.trim()).filter(Boolean);
const server = await preview({ root, configFile: `${root}vite.mock.config.ts`, preview: { port: 4186, strictPort: true }, logLevel: "warn" });
let failures = 0;
const check = (name, ok, detail = "") => { console.log(`${ok ? "ok  " : "FAIL"} ${name}${detail ? `: ${detail}` : ""}`); if (!ok) failures++; };

try {
  for (const name of browsers) {
    const browser = await pw[name].launch();
    const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.addInitScript(() => { Object.freeze(Object.prototype); });
    await page.goto("http://localhost:4186/?unlocked&big");
    await page.click('.rail-item[aria-label="Landscape"]');
    await page.waitForFunction(() => document.querySelector(".cy")?._cyreg?.cy?.nodes().length > 0);
    await page.waitForTimeout(900);

    const boxes = await page.evaluate(() => {
      const cy = document.querySelector(".cy")._cyreg.cy;
      const box = (n) => { const b = n.boundingBox({ includeLabels: false }); return { id: n.id(), label: n.data("label"), parent: n.data("parent") ?? null, x1: b.x1, y1: b.y1, x2: b.x2, y2: b.y2 }; };
      return {
        companies: cy.nodes("[kind = 'company']").map(box),
        departments: cy.nodes("[kind = 'department']").map(box),
        teams: cy.nodes("[kind = 'team']").map(box),
      };
    });
    const sameTop = (list) => list.every((b) => Math.abs(b.y1 - list[0].y1) < 2);
    const byParent = (list) => Object.values(Object.groupBy(list, (b) => b.parent ?? ""));

    // Departments of the same company line up in one row.
    // (Hooli's long titles make its row too wide, so it may wrap.)
    const companyOf = (b) => boxes.companies.find((c) => c.id === b.parent)?.label ?? "";
    const deptRows = byParent(boxes.departments).filter((g) => g.length > 1 && /^(Acme|Globex|Initech)/.test(companyOf(g[0])));
    check(`${name} departments of a company share a row`, deptRows.length === 3 && deptRows.every(sameTop),
      deptRows.map((g) => g.map((b) => `${b.label}@${Math.round(b.y1)}`).join(" ")).join(" | "));
    // Boxes side by side line up at the top: tops are either level or clearly on different rows.
    const ragged = byParent([...boxes.departments, ...boxes.teams]).flatMap((g) => g.flatMap((a, i) => g.slice(i + 1)
      .filter((b) => { const d = Math.abs(a.y1 - b.y1); return d >= 2 && d < 60; }).map((b) => `${a.label}/${b.label}`)));
    check(`${name} neighbours are top-aligned`, ragged.length === 0, ragged.slice(0, 5).join("; "));
    // Teams of the same department too.
    const teamRows = byParent(boxes.teams).filter((g) => g.length > 1 && boxes.departments.some((d) => d.id === g[0].parent));
    check(`${name} teams of a department share a row`, teamRows.length > 0 && teamRows.every(sameTop),
      teamRows.filter((g) => !sameTop(g)).map((g) => g.map((b) => `${b.label}@${Math.round(b.y1)}`).join(" ")).join(" | "));
    // Companies sit side by side: fewer rows than companies, and the map is wider than tall.
    const rows = new Set(boxes.companies.map((b) => Math.round(b.y1 / 40)));
    check(`${name} companies side by side`, rows.size < boxes.companies.length, `${boxes.companies.length} companies in ${rows.size} rows`);
    const all = [...boxes.companies];
    const w = Math.max(...all.map((b) => b.x2)) - Math.min(...all.map((b) => b.x1));
    const h = Math.max(...all.map((b) => b.y2)) - Math.min(...all.map((b) => b.y1));
    check(`${name} map is wider than tall`, w > h, `${Math.round(w)} × ${Math.round(h)}`);
    // No two boxes overlap, titles included, unless one sits inside the other.
    const clashes = await page.evaluate(() => {
      const cy = document.querySelector(".cy")._cyreg.cy;
      const boxes = cy.nodes(":parent").filter((n) => n.visible());
      const out = [];
      boxes.forEach((a, i) => boxes.slice(i + 1).forEach((b) => {
        if (a.ancestors().contains(b) || b.ancestors().contains(a)) return;
        const p = a.boundingBox({ includeLabels: true }), q = b.boundingBox({ includeLabels: true });
        if (p.x1 < q.x2 && q.x1 < p.x2 && p.y1 < q.y2 && q.y1 < p.y2) out.push(`${a.data("label")} × ${b.data("label")}`);
      }));
      // People don't stick out of their box either.
      cy.nodes("[kind = 'person']").filter((n) => n.visible() && n.parent().nonempty()).forEach((n) => {
        const p = n.boundingBox({ includeLabels: false }), q = n.parent().boundingBox({ includeLabels: false });
        if (p.x1 < q.x1 || p.x2 > q.x2 || p.y1 < q.y1 || p.y2 > q.y2) out.push(`${n.data("label")} outside ${n.parent().data("label")}`);
      });
      return out;
    });
    check(`${name} no boxes overlap`, clashes.length === 0, clashes.slice(0, 6).join("; "));
    check(`${name} no page errors`, errors.length === 0, errors.join("; "));
    await browser.close();
  }
} finally {
  server.httpServer.close();
}
if (failures) { console.error(`${failures} check(s) failed`); process.exit(1); }
console.log("all layout checks passed");
