// Screenshots and GIFs for the README, taken from the mock build with its
// sample data. Needs ffmpeg for the GIFs.
//   npm run build:mock && node scripts/readme-shots.mjs [outDir]
process.env.VITE_CONFIG_NATIVE_IGNORE_WARNING ??= "true";
import { preview } from "vite";
import { fileURLToPath } from "node:url";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { chromium } from "playwright";

const root = fileURLToPath(new URL("..", import.meta.url));
const out = process.argv[2] || `${root}docs/images`;
const URL_ = "http://localhost:4179/";
const viewport = { width: 1360, height: 820 };
// What a company AI assistant might hand back for Settings → Data → Import.
const sampleImport = {
  format: "rapport/1",
  units: [{ name: "Acme", kind: "company", units: [{ name: "Engineering", kind: "department", units: [{ name: "Security", kind: "team", description: "AppSec, threat modelling, audits" }] }] }],
  projects: [{ name: "Passkeys", kind: "project", description: "Passwordless sign-in" }],
  people: [
    { name: "Ana Ribeiro", email: "ana.ribeiro@acme.example" },
    { name: "Zoe Park", email: "zoe@acme.example", units: [{ unit: "Acme / Engineering / Security", role: "Security engineer" }], projects: [{ project: "Passkeys", role: "lead" }], skills: [{ topic: "WebAuthn", level: 2 }] },
    { name: "Omar Haddad", units: [{ unit: "Acme / Engineering / Security", role: "AppSec engineer" }], skills: [{ topic: "GDPR", level: 1 }] },
  ],
  relationships: [{ a: "Zoe Park", b: "Priya Nair", kind: "colleague", sentiment: 2 }],
};
const server = await preview({ root, configFile: `${root}vite.mock.config.ts`, preview: { port: 4179, strictPort: true }, logLevel: "warn" });
const browser = await chromium.launch();

// A visible pointer for the recordings (videos don't show the real one).
const cursor = () => addEventListener("DOMContentLoaded", () => {
  const c = document.createElement("div");
  Object.assign(c.style, { position: "fixed", left: "-40px", top: "-40px", width: "18px", height: "18px", borderRadius: "50%", background: "rgba(255,255,255,.85)", border: "2px solid #ff6fae", boxShadow: "0 0 0 6px rgba(255,111,174,.18)", pointerEvents: "none", zIndex: 99999, transform: "translate(-50%,-50%)", transition: "width .12s, height .12s" });
  document.body.appendChild(c);
  addEventListener("mousemove", (e) => { c.style.left = e.clientX + "px"; c.style.top = e.clientY + "px"; }, true);
  addEventListener("mousedown", () => { c.style.width = c.style.height = "12px"; }, true);
  addEventListener("mouseup", () => { c.style.width = c.style.height = "18px"; }, true);
});

async function session(fn, { video = null } = {}) {
  const dir = video ? mkdtempSync(join(tmpdir(), "rapport-rec-")) : null;
  const ctx = await browser.newContext({ viewport, deviceScaleFactor: video ? 1 : 2, ...(video ? { recordVideo: { dir, size: viewport } } : {}) });
  const page = await ctx.newPage();
  if (video) await page.addInitScript(cursor);
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  const t0 = Date.now();
  let start = 0;
  let pos = { x: viewport.width / 2, y: viewport.height / 2 };
  const h = {
    page,
    // Recordings start here (drops the page load).
    mark: () => { start = (Date.now() - t0) / 1000; },
    wait: (ms) => page.waitForTimeout(ms),
    shot: async (name, clip) => { await page.mouse.move(viewport.width - 2, viewport.height - 2); await page.waitForTimeout(600); await page.screenshot({ path: `${out}/${name}.png`, clip }); console.log("wrote", `${name}.png`); },
    moveTo: async (sel) => {
      const b = await page.locator(sel).first().boundingBox();
      const to = { x: b.x + b.width / 2, y: b.y + b.height / 2 };
      await page.mouse.move(to.x, to.y, { steps: Math.max(8, Math.round(Math.hypot(to.x - pos.x, to.y - pos.y) / 25)) });
      pos = to;
    },
    click: async (sel) => { await h.moveTo(sel); await page.waitForTimeout(150); await page.mouse.down(); await page.mouse.up(); await page.waitForTimeout(250); },
    nav: (label) => h.click(`.rail-item[aria-label="${label}"]`),
  };
  try { await fn(h); } finally {
    await ctx.close();
    if (errors.length) console.warn("page errors:", errors);
  }
  if (video) {
    const webm = join(dir, readdirSync(dir).find((f) => f.endsWith(".webm")));
    const name = video.name;
    const filters = `fps=10,scale=1000:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=128:stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle`;
    execFileSync("ffmpeg", ["-y", "-loglevel", "error", "-ss", String(start), "-i", webm, "-vf", filters, "-loop", "0", `${out}/${name}.gif`]);
    rmSync(dir, { recursive: true, force: true });
    console.log("wrote", `${name}.gif`);
  }
}

try {
  // Stills (2x).
  await session(async (h) => {
    await h.page.goto(URL_);
    await h.shot("unlock", { x: 430, y: 170, width: 500, height: 470 });
    await h.page.goto(`${URL_}?unlocked`);
    await h.nav("Landscape"); await h.wait(1500); await h.shot("landscape");
    await h.page.click('[aria-label="View"] button:has-text("Network")'); await h.wait(800);
    await h.page.click('button:has-text("Centre on me")'); await h.wait(1500); await h.shot("landscape-network");
    await h.page.click('button:has-text("Centre on me")');
    await h.page.click('[aria-label="View"] button:has-text("Structure")');
    await h.page.selectOption('select[aria-label="Highlight"]', { label: "Kubernetes" }); await h.wait(1200); await h.shot("landscape-lens");
    await h.page.selectOption('select[aria-label="Highlight"]', "");
    await h.nav("People"); await h.page.click('text="Ana Ribeiro"'); await h.shot("person");
    await h.page.locator('[role="tab"]:has-text("Personal"), button:has-text("Personal")').first().click(); await h.shot("personal");
    await h.nav("Who to ask");
    await h.page.selectOption('select[aria-label="Choose"]', { label: "Kubernetes" });
    await h.shot("who-to-ask");
    await h.nav("Settings");
    await h.page.click('button:has-text("Import…")');
    await h.page.fill('textarea[aria-label="JSON to import"]', JSON.stringify(sampleImport, null, 2));
    await h.page.waitForSelector(".import-preview");
    await h.shot("import");
  });

  // Who to ask, then the intro path on the map.
  await session(async (h) => {
    await h.page.goto(`${URL_}?unlocked`);
    await h.nav("Who to ask"); await h.wait(400); h.mark(); await h.wait(300);
    await h.click('select[aria-label="Choose"]');
    await h.page.selectOption('select[aria-label="Choose"]', { label: "Kubernetes" });
    await h.wait(2200);
    await h.click('.segmented button:has-text("Project")');
    await h.wait(400);
    await h.page.selectOption('select[aria-label="Choose"]', { label: "Checkout (ongoing)" });
    await h.wait(2500);
  }, { video: { name: "who-to-ask" } });

  await session(async (h) => {
    await h.page.goto(`${URL_}?unlocked`);
    await h.nav("Landscape"); await h.wait(1400); h.mark();
    await h.click('input[aria-label="Find in landscape"]');
    await h.page.keyboard.type("Rui Costa", { delay: 70 });
    await h.page.keyboard.press("Enter");
    await h.wait(1200);
    await h.click('button:has-text("Path from me")');
    await h.wait(3000);
  }, { video: { name: "intro-path" } });

  // ⌘K.
  await session(async (h) => {
    await h.page.goto(`${URL_}?unlocked`);
    await h.nav("People"); await h.page.mouse.move(700, 400); await h.wait(500); h.mark(); await h.wait(300);
    await h.page.keyboard.press("Control+k"); await h.wait(500);
    await h.page.keyboard.type("payments", { delay: 110 }); await h.wait(1400);
    await h.page.keyboard.press("ArrowDown"); await h.wait(300);
    await h.page.keyboard.press("Enter"); await h.wait(2200);
  }, { video: { name: "search" } });
} finally { await browser.close(); server.httpServer.close(); }
