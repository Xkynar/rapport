// End-to-end check: the Landscape's focused views (Org with its highlight, Network) and
// "Show on map" from Who to ask. Runs against the mock build.
process.env.VITE_CONFIG_NATIVE_IGNORE_WARNING ??= "true";
import { preview } from "vite";
import { fileURLToPath } from "node:url";
import * as pw from "playwright";

const root = fileURLToPath(new URL("..", import.meta.url));
const browsers = (process.env.E2E_BROWSERS || "chromium").split(",").map((s) => s.trim()).filter(Boolean);
const server = await preview({ root, configFile: `${root}vite.mock.config.ts`, preview: { port: 4184, strictPort: true }, logLevel: "warn" });
let failures = 0;
const check = (name, ok, detail = "") => { console.log(`${ok ? "ok  " : "FAIL"} ${name}${detail ? `: ${detail}` : ""}`); if (!ok) failures++; };

// How many visible elements match a cytoscape selector.
const count = (page, sel) => page.evaluate((sel) => document.querySelector(".cy")._cyreg.cy.$(sel).filter((e) => e.visible()).length, sel);
const ready = (page) => page.waitForFunction(() => document.querySelector(".cy")?._cyreg?.cy?.nodes().length > 0);

try {
  for (const name of browsers) {
    const browser = await pw[name].launch();
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.addInitScript(() => { Object.freeze(Object.prototype); });
    await page.goto("http://localhost:4184/?unlocked");
    await page.click('.rail-item[aria-label="Landscape"]');
    await ready(page);
    await page.waitForTimeout(600);

    // Org opens by default: boxes, no lines between people.
    check(`${name} org: units shown`, (await count(page, "node[kind = 'team']")) > 0);
    check(`${name} org: no relationship lines`, (await count(page, "edge")) === 0);

    // Path from me draws its steps even though Org has no lines.
    await page.evaluate(() => { const cy = document.querySelector(".cy")._cyreg.cy; cy.nodes("[kind = 'person']").filter((n) => n.data("label") === "Rui Costa" && !n.data("ghost"))[0].emit("tap"); });
    await page.click('button:has-text("Path from me")');
    await page.waitForTimeout(600);
    check(`${name} org: path from me is drawn`, (await count(page, "edge[kind = 'pathstep']")) >= 1);
    await page.click('[aria-label="Close"]');

    // Network: people and their lines, no boxes.
    await page.click('[aria-label="View"] button:has-text("Network")');
    await page.waitForTimeout(800);
    check(`${name} network: no unit boxes`, (await count(page, "node[kind = 'team'], node[kind = 'department'], node[kind = 'company']")) === 0);
    check(`${name} network: relationship lines`, (await count(page, "edge[kind = 'relationship']")) > 0);
    check(`${name} network: former colleagues dotted`, (await count(page, "edge[kind = 'colleague']")) > 0);
    const all = await count(page, "node[kind = 'person']");
    const data = await page.$eval('select[aria-label="Team"]', (s) => [...s.options].find((o) => /Data$/.test(o.text.trim()))?.value);
    await page.selectOption('select[aria-label="Team"]', data);
    await page.waitForTimeout(600);
    const some = await count(page, "node[kind = 'person']");
    check(`${name} network: team filter narrows`, some > 0 && some < all, `${some} of ${all}`);
    await page.selectOption('select[aria-label="Team"]', "");
    await page.click('button:has-text("Centre on me")');
    await page.waitForTimeout(800);
    check(`${name} network: centre on me keeps everyone`, (await count(page, "node[kind = 'person']")) === all);
    const rings = await page.$$eval(".ls-rings circle", (c) => c.length);
    const labels = await page.$$eval(".ls-rings text", (t) => t.map((x) => x.textContent));
    check(`${name} network: closeness rings drawn`, rings >= 2 && labels.includes("Know directly"), `${rings} rings: ${labels.join(", ")}`);
    await page.click('button:has-text("Centre on me")');
    await page.waitForTimeout(800);
    check(`${name} network: rings go with centre on me`, (await page.$$eval(".ls-rings circle", (c) => c.length)) === 0);

    // Org highlight: pick a skill, the people who know it light up.
    check(`${name} no Lens tab`, (await page.locator('[aria-label="View"] button:has-text("Lens")').count()) === 0);
    await page.click('[aria-label="View"] button:has-text("Structure")');
    const k = await page.$eval('select[aria-label="Highlight"]', (s) => [...s.options].find((o) => o.text === "Kubernetes")?.value);
    await page.selectOption('select[aria-label="Highlight"]', k);
    await page.waitForSelector('[aria-label="Who knows it"] li');
    await page.waitForTimeout(400);
    const lit = await page.evaluate(() => document.querySelector(".cy")._cyreg.cy.$("node.lenslit").length);
    const listed = await page.locator('[aria-label="Who knows it"] li').count();
    check(`${name} highlight: hits light up and are listed`, lit > 0 && lit === listed, `${lit} lit, ${listed} listed`);
    check(`${name} highlight: others dimmed`, (await page.evaluate(() => document.querySelector(".cy")._cyreg.cy.$("node.lensdim").length)) > 0);

    // Who to ask → Show on map highlights the same subject.
    await page.click('.rail-item[aria-label="Who to ask"]');
    await page.waitForFunction(() => [...(document.querySelector('select[aria-label="Choose"]')?.options ?? [])].some((o) => o.text === "Kubernetes"));
    const v = await page.$eval('select[aria-label="Choose"]', (s) => [...s.options].find((o) => o.text === "Kubernetes")?.value);
    await page.selectOption('select[aria-label="Choose"]', v);
    await page.click('button:has-text("Show on map")');
    await ready(page);
    await page.waitForSelector('[aria-label="Who knows it"] li');
    check(`${name} show on map highlights on Structure`, (await page.$eval('select[aria-label="Highlight"]', (s) => s.value)) === k);

    check(`${name} show on map lands on Structure`, (await page.$eval('[aria-label="View"] [aria-pressed="true"]', (b) => b.textContent)) === "Structure");
    await page.click('button[aria-label="Clear highlight"]');
    await page.waitForTimeout(300);
    check(`${name} clearing the highlight undims`, (await page.evaluate(() => document.querySelector(".cy")._cyreg.cy.$("node.lensdim, node.lenslit").length)) === 0);

    check(`${name} no page errors`, errors.length === 0, errors.join(" | "));
    await browser.close();
  }
} finally {
  await new Promise((r) => server.httpServer.close(r));
}
process.exit(failures ? 1 : 0);
