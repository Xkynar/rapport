// App-wide state: settings/theme, people + photo thumbnails, navigation,
// toasts and promise-based dialogs (replacing window.confirm / prompt).
import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { AlertCircle, CheckCircle2, Info } from "lucide-react";
import { api, errorText } from "./api";
import type { Person, Settings, Target } from "./types";
import { DEFAULT_SETTINGS } from "./types";
import { Dialog } from "./components/Dialog";
import { Button } from "./components/ui";

// ---------- Settings & theme ----------

export function applySettings(s: Settings) {
  const root = document.documentElement;
  const dark = s.theme === "dark" || (s.theme === "system" && window.matchMedia("(prefers-color-scheme: dark)").matches);
  root.dataset.theme = dark ? "dark" : "light";
  root.dataset.accent = s.accent;
  root.dataset.density = s.density;
}

interface SettingsCtx { settings: Settings; update: (patch: Partial<Settings>) => Promise<void> }
const SettingsContext = createContext<SettingsCtx>({ settings: DEFAULT_SETTINGS, update: async () => {} });
export const useSettings = () => useContext(SettingsContext);

export function SettingsProvider({ children }: { children: ReactNode }) {
  const [settings, setSettings] = useState<Settings>(DEFAULT_SETTINGS);
  const [ready, setReady] = useState(false);
  useEffect(() => {
    api.getSettings().then(setSettings).catch(() => {}).finally(() => setReady(true));
  }, []);
  useEffect(() => {
    applySettings(settings);
    if (settings.theme !== "system") return;
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const on = () => applySettings(settings);
    mq.addEventListener("change", on);
    return () => mq.removeEventListener("change", on);
  }, [settings]);
  const update = useCallback(async (patch: Partial<Settings>) => {
    const next = { ...settings, ...patch };
    setSettings(next);
    await api.saveSettings(next);
  }, [settings]);
  const value = useMemo(() => ({ settings, update }), [settings, update]);
  if (!ready) return null;
  return <SettingsContext.Provider value={value}>{children}</SettingsContext.Provider>;
}

// ---------- Toasts ----------

type ToastKind = "success" | "error" | "info";
interface ToastItem { id: number; kind: ToastKind; text: string }
const ToastContext = createContext<(text: string, kind?: ToastKind) => void>(() => {});
export const useToast = () => useContext(ToastContext);

export function ToastProvider({ children }: { children: ReactNode }) {
  const [items, setItems] = useState<ToastItem[]>([]);
  const next = useRef(1);
  const push = useCallback((text: string, kind: ToastKind = "success") => {
    const id = next.current++;
    setItems((xs) => [...xs.slice(-3), { id, kind, text }]);
    setTimeout(() => setItems((xs) => xs.filter((x) => x.id !== id)), kind === "error" ? 6000 : 3500);
  }, []);
  const Icon = { success: CheckCircle2, error: AlertCircle, info: Info };
  return (
    <ToastContext.Provider value={push}>
      {children}
      <div className="toasts" role="status" aria-live="polite">
        {items.map((t) => {
          const I = Icon[t.kind];
          return <div key={t.id} className={`toast ${t.kind}`}><I size={18} aria-hidden /><span>{t.text}</span></div>;
        })}
      </div>
    </ToastContext.Provider>
  );
}

// ---------- Dialogs ----------

interface ConfirmOpts { title: string; body?: ReactNode; confirm: string; danger?: boolean }
interface PromptOpts { title: string; label: string; initial?: string; confirm: string; body?: string }
interface DialogsCtx {
  confirm: (o: ConfirmOpts) => Promise<boolean>;
  prompt: (o: PromptOpts) => Promise<string | null>;
}
const DialogsContext = createContext<DialogsCtx>({ confirm: async () => false, prompt: async () => null });
export const useDialogs = () => useContext(DialogsContext);

type Pending =
  | { type: "confirm"; o: ConfirmOpts; resolve: (v: boolean) => void }
  | { type: "prompt"; o: PromptOpts; resolve: (v: string | null) => void };

export function DialogsProvider({ children }: { children: ReactNode }) {
  const [pending, setPending] = useState<Pending | null>(null);
  const [text, setText] = useState("");
  const value = useMemo<DialogsCtx>(() => ({
    confirm: (o) => new Promise((resolve) => setPending({ type: "confirm", o, resolve })),
    prompt: (o) => new Promise((resolve) => { setText(o.initial ?? ""); setPending({ type: "prompt", o, resolve }); }),
  }), []);
  const close = (v: boolean) => {
    if (!pending) return;
    if (pending.type === "confirm") pending.resolve(v);
    else pending.resolve(v && text.trim() ? text.trim() : null);
    setPending(null);
  };
  return (
    <DialogsContext.Provider value={value}>
      {children}
      {pending && (
        <Dialog
          title={pending.o.title}
          onClose={() => close(false)}
          footer={
            <>
              <Button onClick={() => close(false)}>Cancel</Button>
              <Button
                variant={pending.type === "confirm" && pending.o.danger ? "danger-fill" : "primary"}
                disabled={pending.type === "prompt" && !text.trim()}
                onClick={() => close(true)}
                autoFocus={pending.type === "confirm"}
              >
                {pending.o.confirm}
              </Button>
            </>
          }
        >
          {pending.type === "confirm" ? (
            pending.o.body && <p>{pending.o.body}</p>
          ) : (
            <form onSubmit={(e) => { e.preventDefault(); close(true); }} className="field">
              {pending.o.body && <p style={{ marginTop: 0 }}>{pending.o.body}</p>}
              <span className="label">{pending.o.label}</span>
              <input className="input" autoFocus value={text} onChange={(e) => setText(e.target.value)} />
            </form>
          )}
        </Dialog>
      )}
    </DialogsContext.Provider>
  );
}

// ---------- Vault data shared across views ----------

export type View = "people" | "landscape" | "who" | "org" | "settings";
export interface Route {
  view: View; personId?: number | null; target?: Target | null; focus?: string | null;
  /** People list filtered to a role, optionally within a unit (and its sub-units). */
  role?: string | null; roleUnit?: number | null;
  /** People list filtered to an interest, e.g. Cycling. */
  interest?: string | null;
}

interface VaultCtx {
  people: Person[];
  thumbs: Record<string, string>;
  me: Person | null;
  reloadPeople: () => Promise<void>;
  reloadThumbs: () => Promise<void>;
  route: Route;
  go: (r: Route) => void;
  openPerson: (id: number) => void;
  /** Runs an action, shows backend errors as a toast, returns whether it worked. */
  run: (f: () => Promise<unknown>, success?: string) => Promise<boolean>;
}
const VaultContext = createContext<VaultCtx | null>(null);
export const useVault = () => useContext(VaultContext)!;

export function VaultProvider({ children }: { children: ReactNode }) {
  const toast = useToast();
  const [people, setPeople] = useState<Person[]>([]);
  const [thumbs, setThumbs] = useState<Record<string, string>>({});
  const [route, setRoute] = useState<Route>({ view: "landscape" });

  const reloadPeople = useCallback(async () => {
    try { setPeople(await api.listPeople()); } catch (e) { toast(errorText(e), "error"); }
  }, [toast]);
  const reloadThumbs = useCallback(async () => {
    try { setThumbs(await api.personThumbs()); } catch (e) { toast(errorText(e), "error"); }
  }, [toast]);
  useEffect(() => { reloadPeople(); reloadThumbs(); }, [reloadPeople, reloadThumbs]);

  const run = useCallback(async (f: () => Promise<unknown>, success?: string) => {
    try {
      await f();
      if (success) toast(success);
      return true;
    } catch (e) {
      toast(errorText(e), "error");
      return false;
    }
  }, [toast]);

  const value = useMemo<VaultCtx>(() => ({
    people, thumbs, me: people.find((p) => p.is_me) ?? null,
    reloadPeople, reloadThumbs, route, go: setRoute,
    openPerson: (id) => setRoute({ view: "people", personId: id }),
    run,
  }), [people, thumbs, reloadPeople, reloadThumbs, route, run]);
  return <VaultContext.Provider value={value}>{children}</VaultContext.Provider>;
}
