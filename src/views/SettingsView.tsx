import { useState } from "react";
import { Check, KeyRound, Monitor, Moon, Palette, ShieldCheck, Sun, Info } from "lucide-react";
import { api } from "../api";
import type { Accent, Settings } from "../types";
import { useSettings, useToast, useVault } from "../context";
import { Button, Card, Field, Segmented, Switch } from "../components/ui";
import { Dialog } from "../components/Dialog";
import DataSection from "./DataSection";
import AiSection from "./AiSection";

const ACCENTS: { value: Accent; label: string; color: string }[] = [
  { value: "pink", label: "Pink", color: "#ff7ab6" },
  { value: "teal", label: "Teal", color: "#4fd1c5" },
  { value: "lavender", label: "Lavender", color: "#b9a6ff" },
  { value: "sky", label: "Sky", color: "#7cc4ff" },
  { value: "mint", label: "Mint", color: "#7fd8a6" },
];
const IDLE = [1, 2, 5, 10, 15, 30, 60];

function Row({ title, desc, children }: { title: string; desc: string; children: React.ReactNode }) {
  return <div className="setting"><div className="text"><b>{title}</b><span>{desc}</span></div>{children}</div>;
}

export default function SettingsView({ onSaved }: { onSaved: () => void }) {
  const { settings, update } = useSettings();
  const { run } = useVault();
  const toast = useToast();
  const [pw, setPw] = useState(false);
  const set = (patch: Partial<Settings>) => run(() => update(patch)).then((ok) => { if (ok) onSaved(); });

  return (
    <>
      <header className="page-head"><h1>Settings</h1></header>
      <div className="page-body">
        <div className="settings">
          <Card title="Appearance" icon={Palette}>
            <Row title="Theme" desc="Follow your system, or always use light or dark.">
              <Segmented label="Theme" value={settings.theme} onChange={(theme) => set({ theme })} options={[
                { value: "system", label: "System", icon: Monitor }, { value: "light", label: "Light", icon: Sun }, { value: "dark", label: "Dark", icon: Moon },
              ]} />
            </Row>
            <Row title="Accent colour" desc="Used for selection, links and the main button.">
              <div className="swatches" role="group" aria-label="Accent colour">
                {ACCENTS.map((a) => (
                  <button key={a.value} type="button" className="swatch" style={{ "--sw": a.color } as React.CSSProperties}
                    aria-pressed={settings.accent === a.value} aria-label={a.label} title={a.label} onClick={() => set({ accent: a.value })}>
                    {settings.accent === a.value && <Check size={14} color="#130f1c" />}
                  </button>
                ))}
              </div>
            </Row>
            <Row title="Density" desc="Compact fits more people on screen.">
              <Segmented label="Density" value={settings.density} onChange={(density) => set({ density })} options={[
                { value: "comfortable", label: "Comfortable" }, { value: "compact", label: "Compact" },
              ]} />
            </Row>
          </Card>

          <Card title="Security" icon={ShieldCheck}>
            <Row title="Auto-lock after" desc="Locks the vault when you haven't used Rapport for a while.">
              <select className="select" style={{ width: 150 }} value={settings.idle_minutes} onChange={(e) => set({ idle_minutes: Number(e.target.value) })} aria-label="Auto-lock after">
                {IDLE.map((m) => <option key={m} value={m}>{m} {m === 1 ? "minute" : "minutes"}</option>)}
              </select>
            </Row>
            <Row title="Lock when the window is hidden" desc="Minimising or hiding Rapport locks the vault right away.">
              <Switch label="Lock when the window is hidden" checked={settings.lock_on_hide} onChange={(lock_on_hide) => set({ lock_on_hide })} />
            </Row>
            <Row title="Master password" desc="Re-encrypts the whole vault with a new password.">
              <Button icon={KeyRound} onClick={() => setPw(true)}>Change…</Button>
            </Row>
          </Card>

          <AiSection onSaved={set} />

          <DataSection />

          <Card title="About" icon={Info}>
            <p className="small muted">Rapport {__APP_VERSION__}. Works fully offline: your vault is one AES-256 encrypted file on this computer, and the app never sends it anywhere. AI assistants you connect send what they read to their own service.</p>
          </Card>
        </div>
      </div>
      {pw && <PasswordDialog onClose={() => setPw(false)} onDone={() => { setPw(false); toast("Master password changed"); }} />}
    </>
  );
}

function PasswordDialog({ onClose, onDone }: { onClose: () => void; onDone: () => void }) {
  const { run } = useVault();
  const [a, setA] = useState("");
  const [b, setB] = useState("");
  const err = a && a.length < 8 ? "Use at least 8 characters." : b && a !== b ? "The passwords don't match." : "";
  return (
    <Dialog title="Change master password" onClose={onClose}
      footer={<><Button onClick={onClose}>Cancel</Button><Button variant="primary" type="submit" form="pw" disabled={!a || a !== b || a.length < 8}>Change password</Button></>}>
      <p>The vault is re-encrypted with the new password. There is no way to recover it if you forget it.</p>
      <form id="pw" className="col" style={{ gap: 12 }} onSubmit={async (e) => { e.preventDefault(); if (await run(() => api.changePassword(a))) onDone(); }}>
        <Field label="New password"><input className="input" type="password" autoFocus value={a} onChange={(e) => setA(e.target.value)} autoComplete="new-password" /></Field>
        <Field label="Confirm new password" error={err}><input className="input" type="password" value={b} onChange={(e) => setB(e.target.value)} autoComplete="new-password" /></Field>
      </form>
    </Dialog>
  );
}
