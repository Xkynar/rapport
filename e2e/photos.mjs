// End-to-end check for adding a person photo, run against the mock build
// (`npm run build:mock`), which enforces the desktop app's CSP.
//
//   node e2e/photos.mjs               # chromium
//   E2E_BROWSERS=chromium,webkit node e2e/photos.mjs
//
// Every file in e2e/fixtures must be accepted and end up as a JPEG avatar.
process.env.VITE_CONFIG_NATIVE_IGNORE_WARNING ??= "true";
import { preview } from "vite";
import { readdirSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import * as pw from "playwright";

const root = fileURLToPath(new URL("..", import.meta.url));
const fixtures = fileURLToPath(new URL("./fixtures/", import.meta.url));
const files = readdirSync(fixtures).sort();
const browsers = (process.env.E2E_BROWSERS || "chromium").split(",").map((s) => s.trim()).filter(Boolean);

const server = await preview({ root, configFile: `${root}vite.mock.config.ts`, preview: { port: 4174, strictPort: true }, logLevel: "warn" });
const url = "http://localhost:4174/?unlocked";
let failures = 0;

try {
  for (const name of browsers) {
    const browser = await pw[name].launch();
    const page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    page.on("console", (m) => { if (m.type() === "error") errors.push(m.text()); });
    // Tauri runs the app with a frozen Object.prototype.
    await page.addInitScript(() => { Object.freeze(Object.prototype); });
    await page.goto(url);
    await page.click('.rail-item[aria-label="People"]');
    await page.click('.list-row:has-text("Ana Ribeiro")');
    await page.waitForSelector('[aria-label="Change photo"]');

    for (const file of files) {
      // Toasts expire on their own; wait for the last one to go so the
      // next toast is this file's result.
      await page.locator(".toast").first().waitFor({ state: "detached", timeout: 15000 }).catch(() => {});
      await page.setInputFiles('[aria-label="Change photo"] input[type=file]', fixtures + file);
      const toast = page.locator(".toast").first();
      await toast.waitFor({ timeout: 15000 });
      const text = (await toast.innerText()).trim();
      const src = await page.locator('[aria-label="Change photo"] img').getAttribute("src").catch(() => null);
      const ok = text.includes("Photo updated") && src?.startsWith("data:image/jpeg;base64,");
      console.log(`${ok ? "ok  " : "FAIL"} ${name} ${file}: ${text}`);
      if (!ok) failures++;
    }
    // Pasting: Cmd+V / Ctrl+V reads the clipboard through the backend, which
    // replies with raw RGBA pixels or the bytes of a copied image file.
    const pastes = [
      ["empty clipboard", null, "no image on the clipboard"],
      ["copied pixels", { kind: 1 }, "Photo updated"],
      ["copied file", { kind: 2, file: fixtures + "photo.jpg" }, "Photo updated"],
    ];
    for (const [label, clip, want] of pastes) {
      await page.locator(".toast").first().waitFor({ state: "detached", timeout: 15000 }).catch(() => {});
      const fileBytes = clip?.file ? [...readFileSync(clip.file)] : null;
      await page.evaluate(({ clip, fileBytes }) => {
        if (!clip) { delete window.__mockClipboard; return; }
        if (clip.kind === 2) { window.__mockClipboard = new Uint8Array([2, ...fileBytes]).buffer; return; }
        const w = 300, h = 200, buf = new Uint8Array(9 + w * h * 4);
        buf[0] = 1; new DataView(buf.buffer).setUint32(1, w, true); new DataView(buf.buffer).setUint32(5, h, true);
        for (let i = 9; i < buf.length; i += 4) { buf[i] = 200; buf[i + 1] = 40; buf[i + 2] = 90; buf[i + 3] = 255; }
        window.__mockClipboard = buf.buffer;
      }, { clip, fileBytes });
      await page.locator(".profile-hero h1").click();
      await page.keyboard.press("ControlOrMeta+V");
      const toast = page.locator(".toast").first();
      await toast.waitFor({ timeout: 15000 });
      const text = (await toast.innerText()).trim();
      const ok = text.includes(want);
      console.log(`${ok ? "ok  " : "FAIL"} ${name} paste ${label}: ${text}`);
      if (!ok) failures++;
    }

    const cspErrors = errors.filter((e) => /Content Security Policy|Refused/i.test(e));
    if (cspErrors.length) { failures++; console.log(`FAIL ${name}: CSP violations\n  ${cspErrors.join("\n  ")}`); }
    await browser.close();
  }
} finally {
  await new Promise((r) => server.httpServer.close(r));
}

if (failures) { console.error(`${failures} photo check(s) failed`); process.exit(1); }
console.log("All photo checks passed");
