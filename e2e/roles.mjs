// End-to-end check for roles: rename/merge from Units & projects, filter the
// People list by role and unit, find roles with search, and role suggestions.
process.env.VITE_CONFIG_NATIVE_IGNORE_WARNING ??= "true";
import { preview } from "vite";
import { fileURLToPath } from "node:url";
import * as pw from "playwright";

const root = fileURLToPath(new URL("..", import.meta.url));
const browsers = (process.env.E2E_BROWSERS || "chromium").split(",").map((s) => s.trim()).filter(Boolean);
const shots = process.env.E2E_SHOTS;
const server = await preview({ root, configFile: `${root}vite.mock.config.ts`, preview: { port: 4179, strictPort: true }, logLevel: "warn" });
let failures = 0;
const check = (name, ok, detail = "") => { console.log(`${ok ? "ok  " : "FAIL"} ${name}${detail ? `: ${detail}` : ""}`); if (!ok) failures++; };

try {
  for (const name of browsers) {
    const browser = await pw[name].launch();
    const page = await browser.newPage({ viewport: { width: 1280, height: 860 } });
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.addInitScript(() => { Object.freeze(Object.prototype); });
    await page.goto("http://localhost:4179/?unlocked");

    // Rename "head" to "Head of Data" from the Roles card.
    await page.click('.rail-item[aria-label="Units & projects"]');
    await page.waitForSelector(".role-chip");
    await page.click('[aria-label="Rename head"]');
    await page.fill(".dialog input", "Head of Data");
    await page.click('.dialog button:has-text("Rename")');
    await page.waitForTimeout(400);
    check(`${name} role renamed`, (await page.locator('.role-chip:has-text("Head of Data")').count()) === 1);
    if (shots) await page.screenshot({ path: `${shots}/roles-card-${name}.png` });

    // Its chip opens People filtered to that role.
    await page.click('.role-chip:has-text("Head of Data") .role-name');
    await page.waitForTimeout(400);
    const rows = await page.locator(".people-list .list-row").allTextContents();
    check(`${name} people filtered by role`, rows.length === 1 && rows[0].includes("Sara Okafor") && rows[0].includes("Head of Data · Data"), rows.join(" | "));
    if (shots) await page.screenshot({ path: `${shots}/roles-filter-${name}.png` });

    // Narrow to a unit without any.
    const inUnit = page.locator('select[aria-label="In unit"]');
    const dataValue = await inUnit.locator("option", { hasText: "Acme › Engineering" }).first().getAttribute("value");
    await inUnit.selectOption(dataValue);
    await page.waitForTimeout(300);
    check(`${name} unit narrows the filter`, (await page.locator(".people-list .list-row").count()) === 0);
    await page.click('[aria-label="Clear filter"]');
    await page.waitForTimeout(300);
    check(`${name} clearing shows everyone`, (await page.locator(".people-list .list-row").count()) > 5);

    // Role suggestions in a role field.
    await page.click('text="Hugo Almeida"');
    await page.waitForSelector('.card:has-text("Units") .chip');
    const opts = await page.locator('.card:has-text("Units") datalist option').evaluateAll((os) => os.map((o) => o.value));
    check(`${name} role field suggests roles`, opts.includes("Head of Data"), opts.join(", "));

    // Search finds roles.
    await page.click('.rail-item[aria-label="Search"]');
    await page.keyboard.type("head of");
    await page.waitForTimeout(500);
    const pal = await page.locator(".palette").textContent();
    check(`${name} search lists roles`, pal.includes("Roles") && pal.includes("Head of Data"), pal.slice(0, 120));

    check(`${name} no page errors`, errors.length === 0, errors.join("; "));
    await browser.close();
  }
} finally {
  await new Promise((r) => server.httpServer.close(r));
}
if (failures) { console.error(`${failures} role check(s) failed`); process.exit(1); }
console.log("All role checks passed");
