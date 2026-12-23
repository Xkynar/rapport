// End-to-end check for a person's units card: pickers are sorted by unit path
// and a membership chip opens a dialog that edits role, type and dates.
process.env.VITE_CONFIG_NATIVE_IGNORE_WARNING ??= "true";
import { preview } from "vite";
import { fileURLToPath } from "node:url";
import * as pw from "playwright";

const root = fileURLToPath(new URL("..", import.meta.url));
const browsers = (process.env.E2E_BROWSERS || "chromium").split(",").map((s) => s.trim()).filter(Boolean);
const shots = process.env.E2E_SHOTS;
const server = await preview({ root, configFile: `${root}vite.mock.config.ts`, preview: { port: 4176, strictPort: true }, logLevel: "warn" });
let failures = 0;
const check = (name, ok, detail = "") => { console.log(`${ok ? "ok  " : "FAIL"} ${name}${detail ? `: ${detail}` : ""}`); if (!ok) failures++; };
const collator = new Intl.Collator(undefined, { sensitivity: "base", numeric: true });
const isSorted = (xs) => xs.every((x, i) => i === 0 || collator.compare(xs[i - 1], x) <= 0);

try {
  for (const name of browsers) {
    const browser = await pw[name].launch();
    const page = await browser.newPage({ viewport: { width: 1280, height: 860 } });
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.addInitScript(() => { Object.freeze(Object.prototype); });
    await page.goto("http://localhost:4176/?unlocked");
    await page.click('.rail-item[aria-label="People"]');
    await page.click('text="Rui Costa"');
    await page.waitForSelector('.card:has-text("Units") .chip');

    const picker = page.locator('.card:has-text("Units") select[aria-label="Choose"]');
    const labels = (await picker.locator("option").allTextContents()).slice(1);
    check(`${name} unit picker is sorted`, labels.length > 1 && isSorted(labels), labels.join(" | "));
    check(`${name} unit picker shows paths`, labels.some((l) => l.includes(" › ")));

    const chip = page.locator('.card:has-text("Units") button.chip').first();
    const unit = (await chip.locator("span").first().textContent()).trim();
    await chip.click();
    await page.waitForSelector("#membership");
    await page.waitForTimeout(400);
    if (shots) await page.screenshot({ path: `${shots}/membership-${name}.png` });
    await page.fill('#membership input >> nth=0', "Principal consultant");
    await page.click('#membership .kind-option:has-text("Contractor")');
    await page.fill('#membership input >> nth=1', "2025-02");
    await page.click('.dialog button:has-text("Save")');
    await page.waitForTimeout(400);
    const after = page.locator(`.card:has-text("Units") button.chip:has-text("${unit}")`).first();
    const text = await after.textContent();
    check(`${name} role saved`, text.includes("Principal consultant"), text);
    check(`${name} type saved`, text.includes("Contractor"), text);
    check(`${name} joined saved`, text.includes("Feb 2025"), text);

    check(`${name} no page errors`, errors.length === 0, errors.join("; "));
    await browser.close();
  }
} finally {
  await new Promise((r) => server.httpServer.close(r));
}
if (failures) { console.error(`${failures} membership check(s) failed`); process.exit(1); }
console.log("All membership checks passed");
