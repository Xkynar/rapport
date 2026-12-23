// End-to-end check: a person's former colleagues (derived from unit dates)
// show on the Relationships tab. Runs against the mock build.
process.env.VITE_CONFIG_NATIVE_IGNORE_WARNING ??= "true";
import { preview } from "vite";
import { fileURLToPath } from "node:url";
import * as pw from "playwright";

const root = fileURLToPath(new URL("..", import.meta.url));
const browsers = (process.env.E2E_BROWSERS || "chromium").split(",").map((s) => s.trim()).filter(Boolean);
const server = await preview({ root, configFile: `${root}vite.mock.config.ts`, preview: { port: 4183, strictPort: true }, logLevel: "warn" });
let failures = 0;
const check = (name, ok, detail = "") => { console.log(`${ok ? "ok  " : "FAIL"} ${name}${detail ? `: ${detail}` : ""}`); if (!ok) failures++; };

try {
  for (const name of browsers) {
    const browser = await pw[name].launch();
    const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.addInitScript(() => { Object.freeze(Object.prototype); });
    await page.goto("http://localhost:4183/?unlocked");
    await page.click('.rail-item[aria-label="People"]');
    // Hugo Almeida was in Platform until Mar 2026, with Leo Martins and Priya Nair.
    await page.click('text="Hugo Almeida"');
    await page.click('[role="tab"]:has-text("Relationships"), button:has-text("Relationships")');
    await page.waitForSelector('[aria-label="Former colleagues"]');
    const text = await page.locator('[aria-label="Former colleagues"]').innerText();
    check(`${name} former colleagues listed`, text.includes("Priya Nair") && text.includes("Worked together in Platform until Mar 2026"), text);
    check(`${name} no page errors`, errors.length === 0, errors.join(" | "));
    await browser.close();
  }
} finally {
  await new Promise((r) => server.httpServer.close(r));
}
process.exit(failures ? 1 : 0);
