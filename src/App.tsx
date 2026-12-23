import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { Lock, Network, Search, Settings as SettingsIcon, Sparkles, Users, Waypoints } from "lucide-react";
import { api } from "./api";
import type { VaultStatus } from "./types";
import logo from "./assets/logo.svg";
import { useSettings, useToast, useVault, VaultProvider, type View } from "./context";
import UnlockView from "./views/UnlockView";
import PeopleView from "./views/PeopleView";
import WhoToAskView from "./views/WhoToAskView";
import OrgView from "./views/OrgView";
import SettingsView from "./views/SettingsView";
import LandscapeView from "./views/LandscapeView";
import CommandPalette from "./components/CommandPalette";
import { today } from "./components/ui";
import { addDays, whenText } from "./dates";

export default function App() {
  const [status, setStatus] = useState<VaultStatus | null>(null);
  const toast = useToast();
  const refresh = useCallback(() => api.vaultStatus().then(setStatus), []);

  useEffect(() => {
    refresh();
    const un = listen("vault-locked", () => {
      refresh();
      toast("Vault locked after inactivity", "info");
    });
    return () => void un.then((f) => f());
  }, [refresh, toast]);

  // Report user activity (throttled) so the idle auto-lock timer resets.
  useEffect(() => {
    if (!status?.unlocked) return;
    let last = 0;
    const onActivity = () => {
      const now = Date.now();
      if (now - last > 15_000) {
        last = now;
        api.touch().catch(() => {});
      }
    };
    const events = ["mousemove", "keydown", "mousedown", "wheel"] as const;
    events.forEach((e) => window.addEventListener(e, onActivity, { passive: true }));
    return () => events.forEach((e) => window.removeEventListener(e, onActivity));
  }, [status?.unlocked]);

  if (!status) return null;
  if (!status.unlocked) return <UnlockView status={status} onUnlocked={refresh} />;
  return (
    <VaultProvider>
      <Shell status={status} onLocked={refresh} />
    </VaultProvider>
  );
}

const NAV: { view: View; label: string; icon: typeof Users }[] = [
  { view: "landscape", label: "Landscape", icon: Waypoints },
  { view: "people", label: "People", icon: Users },
  { view: "who", label: "Who to ask", icon: Sparkles },
  { view: "org", label: "Units & projects", icon: Network },
];

const isMac = navigator.platform.toLowerCase().includes("mac");

function Shell({ status, onLocked }: { status: VaultStatus; onLocked: () => void }) {
  const { route, go, reloadPeople } = useVault();
  const { settings } = useSettings();
  const [palette, setPalette] = useState(false);
  const toast = useToast();

  // A heads-up on unlock when a birthday or other date is today or tomorrow.
  useEffect(() => {
    api.upcomingDates(today(), addDays(1)).then((items) => {
      if (!items.length) return;
      const first = items[0];
      const more = items.length > 1 ? ` (+${items.length - 1} more under Coming up)` : "";
      toast(`${whenText(first.date) === "today" ? "Today" : "Tomorrow"}: ${first.person.name}, ${first.title}${first.detail ? `, ${first.detail}` : ""}${more}`, "info");
    }).catch(() => {});
  }, [toast]);

  // An AI assistant changed the vault: say what, and reload what's on screen.
  const [dataVersion, setDataVersion] = useState(0);
  useEffect(() => {
    const un = listen<string>("vault-changed", (e) => {
      toast(`AI assistant ${e.payload}`, "info");
      reloadPeople();
      setDataVersion((v) => v + 1);
    });
    return () => void un.then((f) => f());
  }, [toast, reloadPeople]);

  const lock = useCallback(async () => {
    await api.lockVault();
    onLocked();
  }, [onLocked]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setPalette((p) => !p);
      }
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "l" && e.shiftKey) {
        e.preventDefault();
        lock();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [lock]);

  // Settings → "Lock when the window is hidden".
  useEffect(() => {
    if (!settings.lock_on_hide) return;
    const on = () => { if (document.visibilityState === "hidden") lock(); };
    document.addEventListener("visibilitychange", on);
    return () => document.removeEventListener("visibilitychange", on);
  }, [settings.lock_on_hide, lock]);

  return (
    <div className="app">
      <nav className="rail" aria-label="Main">
        <img className="logo" src={logo} alt="Rapport" />
        <button type="button" className="rail-item" data-tip={`Search  ${isMac ? "⌘K" : "Ctrl K"}`} aria-label="Search" onClick={() => setPalette(true)}>
          <Search size={20} strokeWidth={1.75} aria-hidden />
        </button>
        <span className="divider" />
        {NAV.map((n) => (
          <button key={n.view} type="button" className={`rail-item ${route.view === n.view ? "active" : ""}`} data-tip={n.label} aria-label={n.label}
            aria-current={route.view === n.view ? "page" : undefined} onClick={() => go({ view: n.view })}>
            <n.icon size={20} strokeWidth={1.75} aria-hidden />
          </button>
        ))}
        <div className="spacer" />
        <button type="button" className={`rail-item ${route.view === "settings" ? "active" : ""}`} data-tip="Settings" aria-label="Settings" onClick={() => go({ view: "settings" })}>
          <SettingsIcon size={20} strokeWidth={1.75} aria-hidden />
        </button>
        <button type="button" className="rail-item" data-tip={`Lock vault · auto-locks after ${status.idle_minutes} min`} aria-label="Lock vault" onClick={lock}>
          <Lock size={20} strokeWidth={1.75} aria-hidden />
        </button>
      </nav>
      <main className="main" key={dataVersion}>
        {route.view === "people" && <PeopleView />}
        {route.view === "landscape" && <LandscapeView />}
        {route.view === "who" && <WhoToAskView />}
        {route.view === "org" && <OrgView />}
        {route.view === "settings" && <SettingsView onSaved={onLocked} />}
      </main>
      {palette && <CommandPalette onClose={() => setPalette(false)} onLock={lock} />}
    </div>
  );
}
