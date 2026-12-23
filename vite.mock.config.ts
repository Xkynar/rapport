// `npm run mock`: the UI in a plain browser with an in-memory fake backend
// (dev/mock), for design work, screenshots and the e2e checks in e2e/.
// Never used for the app build.
//
// The production build of the mock enforces the same Content Security Policy
// as the desktop app (from tauri.conf.json), so anything the CSP would block
// in Rapport (blob: images, remote fonts, ...) also breaks here.
import { defineConfig, mergeConfig, type Plugin } from "vite";
import base from "./vite.config";
import tauriConf from "./src-tauri/tauri.conf.json";

function appCsp(): Plugin {
  const csp = Object.entries(tauriConf.app.security.csp as Record<string, string>)
    // The mock has no IPC; the preview server is the only origin.
    .map(([k, v]) => (k === "connect-src" ? `${k} 'self'` : `${k} ${v}`))
    // frame-ancestors / form-action etc. are fine in a meta tag; keep all.
    .join("; ");
  return {
    name: "rapport-app-csp",
    apply: "build",
    transformIndexHtml: () => [
      { tag: "meta", attrs: { "http-equiv": "Content-Security-Policy", content: csp }, injectTo: "head-prepend" },
    ],
  };
}

export default mergeConfig(base, defineConfig({
  plugins: [appCsp()],
  resolve: {
    alias: {
      "@tauri-apps/api/core": new URL("./dev/mock/core.ts", import.meta.url).pathname,
      "@tauri-apps/api/event": new URL("./dev/mock/event.ts", import.meta.url).pathname,
    },
  },
  build: { outDir: "dist-mock" },
}));
