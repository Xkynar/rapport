// End-to-end check for the Personal and History tabs, interests as tags,
// and the "Coming up" list. Runs against the mock build.
process.env.VITE_CONFIG_NATIVE_IGNORE_WARNING ??= "true";
import { preview } from "vite";
import { fileURLToPath } from "node:url";
import * as pw from "playwright";

const root = fileURLToPath(new URL("..", import.meta.url));
const browsers = (process.env.E2E_BROWSERS || "chromium").split(",").map((s) => s.trim()).filter(Boolean);
const shots = process.env.E2E_SHOTS;
const server = await preview({ root, configFile: `${root}vite.mock.config.ts`, preview: { port: 4180, strictPort: true }, logLevel: "warn" });
let failures = 0;
const check = (name, ok, detail = "") => { console.log(`${ok ? "ok  " : "FAIL"} ${name}${detail ? `: ${detail}` : ""}`); if (!ok) failures++; };

try {
  for (const name of browsers) {
    const browser = await pw[name].launch();
    const page = await browser.newPage({ viewport: { width: 1280, height: 900 } });
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.addInitScript(() => { Object.freeze(Object.prototype); });
    await page.goto("http://localhost:4180/?unlocked");
    await page.click('.rail-item[aria-label="People"]');

    await page.waitForSelector(".coming-up");
    const coming = await page.locator(".coming-up").textContent();
    check(`${name} coming up lists a family birthday`, coming.includes("Mia's birthday (daughter)") && coming.includes("turns"), coming.slice(0, 160));
    if (shots) await page.screenshot({ path: `${shots}/coming-up-${name}.png` });

    // Personal tab
    await page.click('.coming-row:has-text("Mia")');
    await page.click('[role="tab"]:has-text("Personal")');
    await page.waitForSelector('.card:has-text("Interests")');
    await page.fill('[aria-label="Add an interest"]', "Chess");
    await page.press('[aria-label="Add an interest"]', "Enter");
    await page.waitForTimeout(300);
    const body = await page.locator(".profile-body").textContent();
    check(`${name} interest added`, body.includes("Chess"));
    check(`${name} no separate things-to-remember list (they're in Notes)`, !body.includes("Things to remember"));
    check(`${name} family with age`, /Mia · daughter · \d+/.test(body), body.match(/Mia[^B]{0,40}/)?.[0]);

    await page.click('.card:has-text("Dates") button:has-text("Edit")');
    await page.click('.dialog button:has-text("Add a date")');
    await page.locator(".dates-row").last().locator("input").nth(0).fill("Work anniversary");
    await page.locator(".dates-row").last().locator("input").nth(1).fill("2019-05-01");
    await page.click('.dialog button:has-text("Save")');
    await page.waitForTimeout(400);
    check(`${name} date added`, (await page.locator('.card:has-text("Dates")').textContent()).includes("Work anniversary"));
    if (shots) await page.screenshot({ path: `${shots}/personal-${name}.png` });

    // History tab
    await page.click('[role="tab"]:has-text("History")');
    await page.waitForSelector(".timeline.history li");
    const hist = await page.locator(".timeline.history").textContent();
    check(`${name} history shows a role change`, hist.includes("Backend engineer → lead"), hist.slice(0, 160));
    if (shots) await page.screenshot({ path: `${shots}/history-${name}.png` });

    // Interest chip filters people
    await page.click('[role="tab"]:has-text("Personal")');
    await page.click('.card:has-text("Interests") .role-name:has-text("Cycling")');
    await page.waitForTimeout(400);
    const rows = await page.locator(".people-list .list-row .title").allTextContents();
    check(`${name} filter by interest`, rows.length === 2 && rows.some((r) => r.includes("Hugo")), rows.join(" | "));

    // Search finds interests
    await page.click('.rail-item[aria-label="Search"]');
    await page.keyboard.type("cycl");
    await page.waitForTimeout(500);
    const pal = await page.locator(".palette").textContent();
    check(`${name} search lists interests`, pal.includes("Interests") && pal.includes("Cycling"), pal.slice(0, 120));

    check(`${name} no page errors`, errors.length === 0, errors.join("; "));
    await browser.close();
  }
} finally {
  await new Promise((r) => server.httpServer.close(r));
}
if (failures) { console.error(`${failures} personal check(s) failed`); process.exit(1); }
console.log("All personal checks passed");
