// End-to-end check for the org chart: edit a unit and nest / un-nest units
// by drag and drop. Runs against the mock build like e2e/photos.mjs.
process.env.VITE_CONFIG_NATIVE_IGNORE_WARNING ??= "true";
import { preview } from "vite";
import { fileURLToPath } from "node:url";
import * as pw from "playwright";

const root = fileURLToPath(new URL("..", import.meta.url));
const browsers = (process.env.E2E_BROWSERS || "chromium").split(",").map((s) => s.trim()).filter(Boolean);
const server = await preview({ root, configFile: `${root}vite.mock.config.ts`, preview: { port: 4175, strictPort: true }, logLevel: "warn" });
let failures = 0;
const check = (name, ok, detail = "") => { console.log(`${ok ? "ok  " : "FAIL"} ${name}${detail ? `: ${detail}` : ""}`); if (!ok) failures++; };

// Indentation of a row tells its depth in the tree.
const depth = (page, name) => page.locator(`.tree-row:has(.name:text-is("${name}"))`).evaluate((el) => parseInt(el.style.paddingLeft, 10));

try {
  for (const name of browsers) {
    const browser = await pw[name].launch();
    const page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.addInitScript(() => { Object.freeze(Object.prototype); });
    await page.goto("http://localhost:4175/?unlocked");
    await page.click('.rail-item[aria-label="Units & projects"]');
    await page.waitForSelector(".tree-row");
    const row = (n) => page.locator(`.tree-row:has(.name:text-is("${n}"))`);

    const platform = await depth(page, "Platform");
    await row("Payments").dragTo(row("Platform"));
    await page.waitForTimeout(400);
    check(`${name} drag Payments into Platform`, (await depth(page, "Payments")) > platform);

    await row("Payments").dragTo(row("Payments"));
    await row("Acme").dragTo(row("Payments"));
    await page.waitForTimeout(400);
    check(`${name} can't drop a parent into its child`, (await depth(page, "Acme")) < (await depth(page, "Payments")));

    // The "top level" zone at the bottom of the org chart.
    await row("Payments").dragTo(page.locator(".drop-root"));
    await page.waitForTimeout(400);
    check(`${name} drag Payments to top level`, (await depth(page, "Payments")) === (await depth(page, "Acme")));

    await row("Data").hover();
    await page.click('[aria-label="Edit Data"]');
    await page.fill("#unit-form input", "Data Science");
    await page.selectOption("#unit-form select >> nth=0", "team");
    await page.click('#unit-form ~ * button:has-text("Save"), .dialog button:has-text("Save")');
    await page.waitForTimeout(400);
    check(`${name} edit name`, (await row("Data Science").count()) === 1);

    check(`${name} no page errors`, errors.length === 0, errors.join("; "));
    await browser.close();
  }
} finally {
  await new Promise((r) => server.httpServer.close(r));
}
if (failures) { console.error(`${failures} org check(s) failed`); process.exit(1); }
console.log("All org checks passed");
