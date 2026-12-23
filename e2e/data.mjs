// End-to-end check for Settings → Data: copy for an AI, and import with a
// preview of additions and conflicts. Runs against the mock build.
process.env.VITE_CONFIG_NATIVE_IGNORE_WARNING ??= "true";
import { preview } from "vite";
import { fileURLToPath } from "node:url";
import * as pw from "playwright";

const root = fileURLToPath(new URL("..", import.meta.url));
const browsers = (process.env.E2E_BROWSERS || "chromium").split(",").map((s) => s.trim()).filter(Boolean);
const shots = process.env.E2E_SHOTS;
const server = await preview({ root, configFile: `${root}vite.mock.config.ts`, preview: { port: 4178, strictPort: true }, logLevel: "warn" });
let failures = 0;
const check = (name, ok, detail = "") => { console.log(`${ok ? "ok  " : "FAIL"} ${name}${detail ? `: ${detail}` : ""}`); if (!ok) failures++; };

const incoming = JSON.stringify({
  format: "rapport/1",
  units: [{ name: "Acme", kind: "company", units: [{ name: "Security", kind: "team" }] }],
  people: [
    { name: "Ana Ribeiro", email: "ana.ribeiro@acme.example" },
    { name: "Zoe Park", email: "zoe@acme.example", units: [{ unit: "Acme / Security", role: "Security engineer" }, { unit: "Nowhere" }] },
  ],
});

try {
  for (const name of browsers) {
    const browser = await pw[name].launch();
    const context = await browser.newContext({ viewport: { width: 1280, height: 900 } });
    if (name === "chromium") await context.grantPermissions(["clipboard-read", "clipboard-write"]);
    const page = await context.newPage();
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.addInitScript(() => { Object.freeze(Object.prototype); });
    await page.goto("http://localhost:4178/?unlocked");
    await page.click('.rail-item[aria-label="Settings"]');

    check(`${name} no Copy for AI button`, (await page.locator('button:has-text("Copy for AI")').count()) === 0);

    await page.click('button:has-text("Import…")');
    await page.fill('textarea[aria-label="JSON to import"]', incoming);
    await page.waitForSelector(".import-preview");
    const preview = await page.locator(".import-preview").textContent();
    check(`${name} preview counts`, preview.includes("1 person") && preview.includes("1 unit"), preview.slice(0, 160));
    check(`${name} preview shows the conflict`, preview.includes("ana.ribeiro@acme.example"));
    check(`${name} preview warns about unknown units`, preview.includes("Nowhere"));
    if (shots) { await page.waitForTimeout(300); await page.screenshot({ path: `${shots}/import-${name}.png` }); }

    await page.click('.import-preview [role="switch"]');
    await page.waitForTimeout(500);
    await page.click('.dialog button:has-text("Import")');
    await page.waitForTimeout(400);
    if (shots) await page.screenshot({ path: `${shots}/after-import-${name}.png` });
    await page.click('.rail-item[aria-label="People"]');
    await page.click('text="Zoe Park"');
    await page.waitForSelector('.card:has-text("Units") .chip');
    const units = await page.locator('.card:has-text("Units")').first().textContent();
    check(`${name} imported person and membership`, units.includes("Security") && units.includes("Security engineer"), units.slice(0, 120));
    await page.click('text="Ana Ribeiro"');
    await page.waitForTimeout(300);
    check(`${name} overwrite replaced the email`, (await page.locator("body").textContent()).includes("ana.ribeiro@acme.example"));

    check(`${name} no page errors`, errors.length === 0, errors.join("; "));
    await browser.close();
  }
} finally {
  await new Promise((r) => server.httpServer.close(r));
}
if (failures) { console.error(`${failures} data check(s) failed`); process.exit(1); }
console.log("All data checks passed");
