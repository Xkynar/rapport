// End-to-end check: moving around the Landscape without picking anything up
// (middle-drag, Space-drag, trackpad scroll), while left-drag still moves boxes.
process.env.VITE_CONFIG_NATIVE_IGNORE_WARNING ??= "true";
import { preview } from "vite";
import { fileURLToPath } from "node:url";
import * as pw from "playwright";

const root = fileURLToPath(new URL("..", import.meta.url));
const browsers = (process.env.E2E_BROWSERS || "chromium").split(",").map((s) => s.trim()).filter(Boolean);
const server = await preview({ root, configFile: `${root}vite.mock.config.ts`, preview: { port: 4185, strictPort: true }, logLevel: "warn" });
let failures = 0;
const check = (name, ok, detail = "") => { console.log(`${ok ? "ok  " : "FAIL"} ${name}${detail ? `: ${detail}` : ""}`); if (!ok) failures++; };

const state = (page) => page.evaluate(() => {
  const cy = document.querySelector(".cy")._cyreg.cy;
  const t = cy.nodes("[kind = 'team']")[0];
  return { pan: cy.pan(), zoom: cy.zoom(), team: { ...t.position() } };
});
const moved = (a, b) => Math.hypot(a.x - b.x, a.y - b.y);

try {
  for (const name of browsers) {
    const browser = await pw[name].launch();
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.goto("http://localhost:4185/?unlocked");
    await page.click('.rail-item[aria-label="Landscape"]');
    await page.waitForFunction(() => document.querySelector(".cy")?._cyreg?.cy?.nodes("[kind = 'team']").length > 0);
    await page.waitForTimeout(800);

    // Zoom right into a team so the box fills the screen; find a spot on the box itself.
    const spot = await page.evaluate(() => {
      const cy = document.querySelector(".cy")._cyreg.cy;
      const t = cy.nodes("[kind = 'team']")[0];
      cy.zoom({ level: 3, position: t.position() });
      cy.center(t);
      const bb = t.renderedBoundingBox();
      const r = document.querySelector(".cy").getBoundingClientRect();
      // Just inside the box's bottom edge, away from the people in it.
      return { x: r.left + bb.x1 + 12, y: r.top + bb.y2 - 8 };
    });
    await page.waitForTimeout(200);
    check(`${name} the spot is on the team box`, await page.evaluate(({ x, y }) => {
      const cy = document.querySelector(".cy")._cyreg.cy; const r = document.querySelector(".cy").getBoundingClientRect();
      const t = cy.nodes("[kind = 'team']")[0]; const bb = t.renderedBoundingBox();
      return x - r.left > bb.x1 && x - r.left < bb.x2 && y - r.top > bb.y1 && y - r.top < bb.y2;
    }, spot));

    // Middle-drag on the box: the view moves, the box doesn't.
    let a = await state(page);
    await page.mouse.move(spot.x, spot.y);
    await page.mouse.down({ button: "middle" });
    await page.mouse.move(spot.x - 150, spot.y - 100, { steps: 8 });
    await page.mouse.up({ button: "middle" });
    let b = await state(page);
    check(`${name} middle-drag pans`, moved(a.pan, b.pan) > 100, JSON.stringify(b.pan));
    check(`${name} middle-drag leaves the box`, moved(a.team, b.team) < 0.5);

    // Space + left-drag: the same.
    a = b;
    await page.mouse.move(700, 450);
    await page.keyboard.down("Space");
    check(`${name} space shows the grab cursor`, await page.$eval(".cy", (e) => e.classList.contains("pan-ready")));
    await page.mouse.down();
    await page.mouse.move(850, 550, { steps: 8 });
    await page.mouse.up();
    await page.keyboard.up("Space");
    b = await state(page);
    check(`${name} space-drag pans`, moved(a.pan, b.pan) > 100);
    check(`${name} space-drag leaves the box`, moved(a.team, b.team) < 0.5);
    check(`${name} cursor back to normal`, !(await page.$eval(".cy", (e) => e.classList.contains("pan-ready") || e.classList.contains("panning"))));

    // Trackpad two-finger scroll (sideways + pixel deltas): pans, doesn't zoom.
    a = b;
    await page.evaluate(({ x, y }) => {
      const t = document.elementFromPoint(x, y);
      for (let i = 0; i < 5; i++) t.dispatchEvent(new WheelEvent("wheel", { deltaX: 10, deltaY: 20, deltaMode: 0, clientX: x, clientY: y, bubbles: true, cancelable: true }));
    }, spot);
    b = await state(page);
    check(`${name} trackpad scroll pans`, Math.abs(b.pan.x - a.pan.x + 50) < 1 && Math.abs(b.pan.y - a.pan.y + 100) < 1, JSON.stringify([a.pan, b.pan]));
    check(`${name} trackpad scroll doesn't zoom`, b.zoom === a.zoom);

    // Mouse wheel still zooms.
    await page.waitForTimeout(300);
    a = b;
    await page.mouse.wheel(0, 300);
    await page.waitForTimeout(300);
    b = await state(page);
    check(`${name} mouse wheel zooms`, b.zoom < a.zoom, `${a.zoom} -> ${b.zoom}`);

    // Left-drag on the box still moves the box.
    await page.evaluate(() => { const cy = document.querySelector(".cy")._cyreg.cy; const t = cy.nodes("[kind = 'team']")[0]; cy.zoom({ level: 3, position: t.position() }); cy.center(t); });
    await page.waitForTimeout(200);
    a = await state(page);
    await page.mouse.move(spot.x, spot.y);
    await page.mouse.down();
    await page.mouse.move(spot.x + 120, spot.y + 60, { steps: 8 });
    await page.mouse.up();
    b = await state(page);
    check(`${name} left-drag still moves the box`, moved(a.team, b.team) > 10);

    check(`${name} no page errors`, errors.length === 0, errors.join(" | "));
    await browser.close();
  }
} finally {
  await new Promise((r) => server.httpServer.close(r));
}
process.exit(failures ? 1 : 0);
