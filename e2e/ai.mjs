// End-to-end check for Settings → AI assistants: the switch reveals setup
// text with the app's real path for each assistant. Runs against the mock build.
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
const BIN = "/Applications/Rapport.app/Contents/MacOS/rapport";

try {
  for (const name of browsers) {
    const browser = await pw[name].launch();
    const context = await browser.newContext({ viewport: { width: 1280, height: 900 }, deviceScaleFactor: shots ? 2 : 1 });
    const page = await context.newPage();
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    await page.addInitScript(() => { Object.freeze(Object.prototype); localStorage.removeItem("mock-settings"); });
    await page.goto("http://localhost:4179/?unlocked");
    await page.click('.rail-item[aria-label="Settings"]');

    const toggle = page.locator('[role="switch"][aria-label="Allow AI assistants"]');
    check(`${name} AI access is off by default`, (await toggle.getAttribute("aria-checked")) === "false");
    check(`${name} no setup text while off`, (await page.locator(".ai-snippet").count()) === 0);
    await toggle.click();
    await page.waitForSelector(".ai-snippet");

    const snippet = async (label) => {
      await page.click(`.ai-setup .segmented button:has-text("${label}")`);
      return JSON.parse(JSON.stringify(await page.locator(".ai-snippet").textContent()));
    };
    const claude = JSON.parse(await snippet("Claude & Cursor"));
    check(`${name} Claude config`, claude.mcpServers.rapport.command === BIN && claude.mcpServers.rapport.args[0] === "--mcp");
    const vscode = JSON.parse(await snippet("VS Code"));
    check(`${name} VS Code config`, vscode.servers.rapport.type === "stdio" && vscode.servers.rapport.command === BIN);
    if (shots) {
      await page.locator('.card:has-text("AI assistants")').scrollIntoViewIfNeeded();
      await page.locator('.card:has-text("AI assistants")').screenshot({ path: `${shots}/ai-settings-${name}.png` });
    }
    const toml = await snippet("ChatGPT & Codex");
    check(`${name} ChatGPT / Codex config`, toml.includes("[mcp_servers.rapport]") && toml.includes(`'${BIN}'`));

    check(`${name} no page errors`, errors.length === 0, errors.join("; "));
    await browser.close();
  }
} finally {
  await new Promise((r) => server.httpServer.close(r));
}
if (failures) { console.error(`${failures} AI settings check(s) failed`); process.exit(1); }
console.log("All AI settings checks passed");
