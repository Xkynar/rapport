// End-to-end check for projects: one kind with an "ongoing" flag, teams
// linked to projects, and a project drawn as an outline around its teams on
// the Landscape. Runs against the mock build.
process.env.VITE_CONFIG_NATIVE_IGNORE_WARNING ??= "true";
import { preview } from "vite";
import { fileURLToPath } from "node:url";
import * as pw from "playwright";

const root = fileURLToPath(new URL("..", import.meta.url));
const browsers = (process.env.E2E_BROWSERS || "chromium").split(",").map((s) => s.trim()).filter(Boolean);
const server = await preview({ root, configFile: `${root}vite.mock.config.ts`, preview: { port: 4182, strictPort: true }, logLevel: "warn" });
let failures = 0;
const check = (name, ok, detail = "") => { console.log(`${ok ? "ok  " : "FAIL"} ${name}${detail ? `: ${detail}` : ""}`); if (!ok) failures++; };

try {
  for (const name of browsers) {
    const browser = await pw[name].launch();
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.addInitScript(() => { Object.freeze(Object.prototype); });
    await page.goto("http://localhost:4182/?unlocked");
    await page.click('.rail-item[aria-label="Units & projects"]');
    await page.waitForSelector(".tree-row");

    // Add a project with a team.
    await page.click('.card:has(h2:text-is("Projects")) button:has-text("Add"), section:has-text("Projects") button:has-text("Add") >> nth=0');
    await page.fill("#proj-form input.input", "Revamp");
    const team = await page.locator('#proj-form select[aria-label="Add a team"] option', { hasText: "Platform" }).first().getAttribute("value");
    await page.selectOption('#proj-form select[aria-label="Add a team"]', team);
    await page.click('.dialog button:has-text("Add"), #proj-form ~ * button:has-text("Add")');
    await page.waitForTimeout(400);
    await page.click('.tree-row:has(.name:text-is("Revamp"))');
    await page.waitForTimeout(300);
    const teams = await page.locator('[aria-label="Teams on this project"]').innerText();
    check(`${name} project shows its team`, teams.includes("Platform"), teams);
    check(`${name} ongoing tag on Checkout`, (await page.locator('.tree-row:has(.name:text-is("Checkout")) .kind-tag').innerText()) === "ongoing");

    await page.click('.tree-row:has(.name:text-is("Platform"))');
    await page.waitForTimeout(300);
    const works = await page.locator('[aria-label="Projects"]').innerText();
    check(`${name} unit lists the projects it works on`, works.includes("Revamp") && works.includes("Atlas migration"), works);

    // Landscape: Checkout (only Payments) is an outline around Payments inside
    // Engineering; Atlas (Platform + Data, different parents) stays a diamond.
    await page.click('.rail-item[aria-label="Landscape"]');
    await page.waitForFunction(() => document.querySelector(".cy")?._cyreg?.cy?.nodes().length > 0);
    await page.waitForTimeout(600);
    const g = await page.evaluate(() => {
      const cy = document.querySelector(".cy")._cyreg.cy;
      const by = (label) => cy.nodes("[kind = 'project']").filter((n) => n.data("label").split(" · ")[0] === label)[0];
      const info = (n) => ({ parent: n.parent().id() ?? null, isParent: n.isParent(), kids: n.children().map((c) => c.id()) });
      return { checkout: info(by("Checkout")), atlas: info(by("Atlas migration")), lines: cy.edges("[kind = 'works_on']:visible").length, links: cy.edges("[kind = 'works_on']").length };
    });
    check(`${name} Checkout outlines Payments`, g.checkout.isParent && g.checkout.kids.includes("o3") && g.checkout.parent === "o2", JSON.stringify(g.checkout));
    // The Structure view draws no lines; the links stay in the graph so hovering
    // Atlas lights its teams.
    check(`${name} Atlas stays a diamond, no lines drawn`, !g.atlas.isParent && g.lines === 0 && g.links >= 2, JSON.stringify(g));
    const lit = await page.evaluate(() => {
      const cy = document.querySelector(".cy")._cyreg.cy;
      const atlas = cy.nodes("[kind = 'project']").filter((n) => n.data("label").startsWith("Atlas"))[0];
      atlas.emit("mouseover");
      const teams = atlas.connectedEdges("[kind = 'works_on']").connectedNodes().not(atlas);
      const ok = teams.every((t) => !t.hasClass("dim") && !t.hasClass("faded")) && cy.$(".faded, .dim").length > 0;
      atlas.emit("mouseout");
      return ok;
    });
    check(`${name} hovering Atlas lights its teams`, lit);

    // The PO (home: Engineering) sits inside the outline captioned with the
    // project role; Mei Chen (no unit) appears as a copy there.
    const lead = await page.evaluate(() => {
      const cy = document.querySelector(".cy")._cyreg.cy;
      const p = cy.getElementById("p1");
      return { parent: p.parent().id(), caption: p.data("caption"), copy: cy.getElementById("g3-j1").parent().id() };
    });
    check(`${name} project lead sits inside the project box`, lead.parent === "j1" && lead.caption.endsWith("Product Owner") && lead.copy === "j1", JSON.stringify(lead));

    await page.click('button:has-text("Projects")');
    await page.waitForTimeout(400);
    const off = await page.evaluate(() => { const cy = document.querySelector(".cy")._cyreg.cy; return [cy.getElementById("o3").parent().id(), cy.getElementById("p1").parent().id(), cy.getElementById("p1").data("caption")]; });
    check(`${name} hiding projects puts the team and the lead back`, off[0] === "o2" && off[1] === "o2" && !off[2].includes("Product Owner"), JSON.stringify(off));

    check(`${name} no page errors`, errors.length === 0, errors.join(" | "));
    await browser.close();
  }
} finally {
  await new Promise((r) => server.httpServer.close(r));
}
process.exit(failures ? 1 : 0);
