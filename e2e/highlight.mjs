// End-to-end check: hovering and clicking in the Structure (org) view. Hover
// lights only what's on screen (no hidden relationship or former team), a
// click keeps the highlight, and Esc or empty space lets go. The inspector
// tags only External and Contractor. Runs against the mock build.
process.env.VITE_CONFIG_NATIVE_IGNORE_WARNING ??= "true";
import { preview } from "vite";
import { fileURLToPath } from "node:url";
import * as pw from "playwright";

const root = fileURLToPath(new URL("..", import.meta.url));
const browsers = (process.env.E2E_BROWSERS || "chromium").split(",").map((s) => s.trim()).filter(Boolean);
const server = await preview({ root, configFile: `${root}vite.mock.config.ts`, preview: { port: 4187, strictPort: true }, logLevel: "warn" });
let failures = 0;
const check = (name, ok, detail = "") => { console.log(`${ok ? "ok  " : "FAIL"} ${name}${detail ? `: ${detail}` : ""}`); if (!ok) failures++; };
const ready = (page) => page.waitForFunction(() => document.querySelector(".cy")?._cyreg?.cy?.nodes().length > 0);

try {
  for (const name of browsers) {
    const browser = await pw[name].launch();
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.addInitScript(() => { Object.freeze(Object.prototype); });
    await page.goto("http://localhost:4187/?unlocked");
    await page.click('.rail-item[aria-label="Landscape"]');
    await ready(page);
    await page.waitForTimeout(800);

    // Someone in two teams (a ghost copy) who also has a relationship with
    // a person in a box none of their copies is in.
    const pick = await page.evaluate(() => {
      const cy = document.querySelector(".cy")._cyreg.cy;
      // Prefer an employee of two teams, like the case that prompted this.
      const people = cy.nodes("[kind = 'person']").filter((n) => !n.data("ghost") && n.visible())
        .sort((a, b) => cy.nodes(`[?ghost][tag = 'employee'][ref_id = ${b.data("ref_id")}]`).length - cy.nodes(`[?ghost][tag = 'employee'][ref_id = ${a.data("ref_id")}]`).length);
      for (const p of people) {
        const copies = cy.nodes(`[kind = 'person'][ref_id = ${p.data("ref_id")}]`);
        const mine = copies.ancestors();
        const other = copies.connectedEdges("[kind = 'relationship']").connectedNodes().not(copies)
          .filter((o) => o.visible() && o.parent().nonempty() && !mine.contains(o.parent()));
        if (other.nonempty()) return { id: p.id(), ghosts: copies.length - 1, other: other[0].id(), otherBox: other[0].parent().id() };
      }
      return null;
    });
    check(`${name} found someone with a hidden link to another box`, !!pick, JSON.stringify(pick));
    if (!pick) { await browser.close(); continue; }

    const state = (pick) => page.evaluate((pick) => {
      const cy = document.querySelector(".cy")._cyreg.cy;
      const me = cy.getElementById(pick.id);
      return {
        faded: cy.elements(".faded").length,
        meFaded: me.hasClass("faded"),
        otherFaded: cy.getElementById(pick.other).hasClass("faded"),
        otherBoxDim: cy.getElementById(pick.otherBox).hasClass("dim"),
        homeDim: me.parent().hasClass("dim"),
      };
    }, pick);

    await page.evaluate((id) => document.querySelector(".cy")._cyreg.cy.getElementById(id).emit("mouseover"), pick.id);
    let s = await state(pick);
    check(`${name} hover: the person and their team stay lit`, !s.meFaded && !s.homeDim && s.faded > 0, JSON.stringify(s));
    check(`${name} hover: a hidden relationship doesn't light another box`, s.otherFaded && s.otherBoxDim, JSON.stringify(s));
    await page.evaluate((id) => document.querySelector(".cy")._cyreg.cy.getElementById(id).emit("mouseout"), pick.id);
    s = await state(pick);
    check(`${name} mouse out with nothing selected clears`, s.faded === 0, JSON.stringify(s));

    // A real click selects; the highlight stays after the mouse leaves.
    await page.evaluate((id) => { const cy = document.querySelector(".cy")._cyreg.cy; cy.animate({ center: { eles: cy.getElementById(id) } }, { duration: 0 }); }, pick.id);
    await page.waitForTimeout(200);
    const pos = await page.evaluate((id) => {
      const cy = document.querySelector(".cy")._cyreg.cy; const r = cy.container().getBoundingClientRect(); const p = cy.getElementById(id).renderedPosition();
      return { x: r.left + p.x, y: r.top + p.y };
    }, pick.id);
    await page.mouse.click(pos.x, pos.y);
    await page.mouse.move(5, 5);
    await page.waitForTimeout(200);
    s = await state(pick);
    check(`${name} click: highlight stays after the mouse leaves`, !s.meFaded && s.faded > 0 && s.otherFaded, JSON.stringify(s));
    const tags = await page.$$eval(".ls-inspector .kind-tag", (t) => t.map((x) => x.textContent));
    check(`${name} inspector: no "employee" tag`, !tags.some((t) => /employee/.test(t)), tags.join(", "));
    check(`${name} inspector: lists every team`, (await page.$$eval(".ls-inspector .overline", (o) => o.map((x) => x.textContent))).some((t) => t.includes(`Works in · ${pick.ghosts + 1}`)));

    // Hovering something else previews it, leaving goes back to the selection.
    await page.evaluate((id) => document.querySelector(".cy")._cyreg.cy.getElementById(id).emit("mouseover"), pick.other);
    s = await state(pick);
    check(`${name} hovering another previews it`, !s.otherFaded, JSON.stringify(s));
    await page.evaluate((id) => document.querySelector(".cy")._cyreg.cy.getElementById(id).emit("mouseout"), pick.other);
    s = await state(pick);
    check(`${name} leaving returns to the selection`, !s.meFaded && s.otherFaded, JSON.stringify(s));

    await page.keyboard.press("Escape");
    await page.waitForTimeout(200);
    s = await state(pick);
    check(`${name} Esc lets go`, s.faded === 0 && (await page.$$(".ls-inspector")).length === 0, JSON.stringify(s));

    // Someone who is external in one team: only that one gets a tag, capitalised.
    await page.evaluate(() => document.querySelector(".cy")._cyreg.cy.getElementById("p9").emit("tap"));
    await page.waitForTimeout(200);
    const tags9 = await page.$$eval(".ls-inspector .kind-tag", (t) => t.map((x) => x.textContent));
    check(`${name} inspector: external tagged, employee not`, tags9.length >= 1 && tags9.every((t) => t === "External" || t === "Contractor"), tags9.join(", "));
    await page.keyboard.press("Escape");

    check(`${name} no page errors`, errors.length === 0, errors.join(" | "));
    await browser.close();
  }
} finally {
  await server.close();
}
if (failures) { console.error(`${failures} check(s) failed`); process.exit(1); }
console.log("all highlight checks passed");
