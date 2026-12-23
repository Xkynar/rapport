// End-to-end check for the Landscape layout: a node the user drags stays where
// it was dropped after leaving and reopening the Landscape, and "Reset layout"
// puts the automatic arrangement back. Runs against the mock build.
process.env.VITE_CONFIG_NATIVE_IGNORE_WARNING ??= "true";
import { preview } from "vite";
import { fileURLToPath } from "node:url";
import * as pw from "playwright";

const root = fileURLToPath(new URL("..", import.meta.url));
const browsers = (process.env.E2E_BROWSERS || "chromium").split(",").map((s) => s.trim()).filter(Boolean);
const server = await preview({ root, configFile: `${root}vite.mock.config.ts`, preview: { port: 4181, strictPort: true }, logLevel: "warn" });
let failures = 0;
const check = (name, ok, detail = "") => { console.log(`${ok ? "ok  " : "FAIL"} ${name}${detail ? `: ${detail}` : ""}`); if (!ok) failures++; };

// The graph's model position of a node, and where it is on screen.
const where = (page, id) => page.evaluate((id) => {
  const cy = document.querySelector(".cy")._cyreg.cy;
  const n = cy.getElementById(id);
  const box = cy.container().getBoundingClientRect();
  const r = n.renderedPosition();
  return { x: n.position("x"), y: n.position("y"), sx: box.left + r.x, sy: box.top + r.y };
}, id);
const near = (a, b) => Math.abs(a.x - b.x) < 2 && Math.abs(a.y - b.y) < 2;

try {
  for (const name of browsers) {
    const browser = await pw[name].launch();
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.addInitScript(() => { Object.freeze(Object.prototype); });
    await page.goto("http://localhost:4181/?unlocked");
    await page.click('.rail-item[aria-label="Landscape"]');
    await page.waitForFunction(() => document.querySelector(".cy")?._cyreg?.cy?.nodes().length > 0);
    await page.waitForTimeout(600);

    const id = await page.evaluate(() => document.querySelector(".cy")._cyreg.cy.nodes("[kind = 'person']:visible").first().id());
    const before = await where(page, id);
    await page.mouse.move(before.sx, before.sy);
    await page.mouse.down();
    for (let i = 1; i <= 10; i++) await page.mouse.move(before.sx + i * 12, before.sy + i * 9);
    await page.mouse.up();
    await page.waitForTimeout(800);
    const dropped = await where(page, id);
    check(`${name} drag moves the node`, !near(before, dropped), JSON.stringify({ before, dropped }));

    await page.click('.rail-item[aria-label="People"]');
    await page.waitForTimeout(300);
    await page.click('.rail-item[aria-label="Landscape"]');
    await page.waitForFunction(() => document.querySelector(".cy")?._cyreg?.cy?.nodes().length > 0);
    await page.waitForTimeout(600);
    const back = await where(page, id);
    check(`${name} position kept after switching tabs`, near(back, dropped), JSON.stringify({ dropped, back }));

    await page.click('[aria-label="Reset layout"]');
    await page.waitForTimeout(800);
    const reset = await where(page, id);
    check(`${name} Reset layout restores the automatic place`, near(reset, before), JSON.stringify({ before, reset }));

    check(`${name} no page errors`, errors.length === 0, errors.join(" | "));
    await browser.close();
  }
} finally {
  await new Promise((r) => server.httpServer.close(r));
}
process.exit(failures ? 1 : 0);
