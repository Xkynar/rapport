import { useState } from "react";
import { AlertCircle, ShieldAlert } from "lucide-react";
import { api, errorText } from "../api";
import type { VaultStatus } from "../types";
import logo from "../assets/logo.svg";
import { Button, Field } from "../components/ui";

export default function UnlockView({ status, onUnlocked }: { status: VaultStatus; onUnlocked: () => void }) {
  const creating = !status.exists;
  const [password, setPassword] = useState("");
  const [confirm, setConfirm] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError("");
    if (creating && password.length < 8) return setError("Use at least 8 characters.");
    if (creating && password !== confirm) return setError("The passwords don't match.");
    setBusy(true);
    try {
      await (creating ? api.createVault(password) : api.unlockVault(password));
      setPassword("");
      setConfirm("");
      onUnlocked();
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="unlock">
      <form className="unlock-card" onSubmit={submit}>
        <img className="logo" src={logo} alt="" />
        <h1>{creating ? "Welcome to Rapport" : "Rapport"}</h1>
        <p className="lead">{creating ? "Create a master password for your encrypted vault." : "Enter your master password to unlock."}</p>
        <Field label="Master password">
          <input className={`input ${error ? "invalid" : ""}`} type="password" autoFocus value={password}
            onChange={(e) => setPassword(e.target.value)} autoComplete={creating ? "new-password" : "current-password"} />
        </Field>
        {creating && (
          <Field label="Confirm password">
            <input className="input" type="password" value={confirm} onChange={(e) => setConfirm(e.target.value)} autoComplete="new-password" />
          </Field>
        )}
        {creating && (
          <div className="callout"><ShieldAlert size={16} aria-hidden />
            <span>There is no recovery. If you forget this password, nobody can open the vault, including you.</span>
          </div>
        )}
        {error && <div className="callout error" role="alert"><AlertCircle size={16} aria-hidden /><span>{error}</span></div>}
        <Button type="submit" variant="primary" block loading={busy} disabled={!password}>
          {creating ? "Create vault" : "Unlock"}
        </Button>
        <div className="vault-path" title="Vault file">{status.path}</div>
      </form>
    </div>
  );
}
