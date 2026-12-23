// Settings → Data: JSON export, and import with a preview.
import { useEffect, useRef, useState } from "react";
import { AlertTriangle, Database, Download, FileUp, Upload } from "lucide-react";
import { api, errorText } from "../api";
import type { ImportCounts, ImportReport } from "../types";
import { useToast, useVault } from "../context";
import { Button, Card, Switch } from "../components/ui";
import { Dialog } from "../components/Dialog";

function Row({ title, desc, children }: { title: string; desc: React.ReactNode; children: React.ReactNode }) {
  return <div className="setting"><div className="text"><b>{title}</b><span>{desc}</span></div>{children}</div>;
}

export default function DataSection() {
  const toast = useToast();
  const { run } = useVault();
  const [importing, setImporting] = useState(false);

  return (
    <>
      <Card title="Data" icon={Database}>
        <Row title="Export" desc="Everything in your vault as a readable JSON file: people, units, roles, projects, skills, relationships and your log. It isn't encrypted.">
          <Button icon={Download} onClick={() => run(async () => {
            const path = await api.exportToDownloads();
            toast(`Saved to ${path}`);
          })}>Save to Downloads</Button>
        </Row>
        <Row title="Import" desc="Merges a JSON file into your vault. You see what would change before anything is saved.">
          <Button icon={Upload} onClick={() => setImporting(true)}>Import…</Button>
        </Row>
      </Card>
      {importing && <ImportDialog onClose={() => setImporting(false)} />}
    </>
  );
}

const COUNT_LABELS: [keyof ImportCounts, string, string][] = [
  ["people", "person", "people"], ["units", "unit", "units"], ["memberships", "unit membership", "unit memberships"],
  ["projects", "project", "projects"], ["project_members", "project role", "project roles"], ["skills", "skill", "skills"],
  ["relationships", "relationship", "relationships"], ["log", "log entry", "log entries"], ["personal", "personal detail", "personal details"],
];

function countText(c: ImportCounts) {
  const parts = COUNT_LABELS.filter(([k]) => c[k] > 0).map(([k, one, many]) => `${c[k]} ${c[k] === 1 ? one : many}`);
  return parts.length ? parts.join(", ") : "nothing";
}

const changes = (r: ImportReport) => Object.values(r.added).some((n) => n > 0) || Object.values(r.updated).some((n) => n > 0);

function ImportDialog({ onClose }: { onClose: () => void }) {
  const toast = useToast();
  const { reloadPeople } = useVault();
  const [json, setJson] = useState("");
  const [overwrite, setOverwrite] = useState(false);
  const [report, setReport] = useState<ImportReport | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const file = useRef<HTMLInputElement>(null);

  // Re-run the preview whenever the text or the overwrite choice changes.
  useEffect(() => {
    setReport(null);
    setError("");
    if (!json.trim()) return;
    let live = true;
    const t = setTimeout(() => {
      api.previewImport(json, overwrite)
        .then((r) => { if (live) setReport(r); })
        .catch((e) => { if (live) setError(errorText(e)); });
    }, 250);
    return () => { live = false; clearTimeout(t); };
  }, [json, overwrite]);

  const apply = async () => {
    setBusy(true);
    try {
      const r = await api.applyImport(json, overwrite);
      toast(`Imported: added ${countText(r.added)}`);
      await reloadPeople(); // the people list is shared; other views read the vault when they open
      onClose();
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Dialog title="Import JSON" wide onClose={onClose} footer={<>
      <Button onClick={onClose}>Cancel</Button>
      <Button variant="primary" onClick={apply} disabled={!report || busy || !changes(report)}>
        {report && changes(report) ? "Import" : "Nothing to import"}
      </Button>
    </>}>
      <div className="col" style={{ gap: 12 }}>
        <div className="row" style={{ gap: 8 }}>
          <Button icon={FileUp} onClick={() => file.current?.click()}>Choose file…</Button>
          <span className="small muted">or paste the JSON below</span>
          <input ref={file} type="file" accept=".json,application/json,text/plain" hidden onChange={(e) => {
            const f = e.target.files?.[0];
            if (f) f.text().then(setJson).catch((err) => setError(errorText(err)));
            e.target.value = "";
          }} />
        </div>
        <textarea className="textarea mono" rows={8} placeholder='{ "format": "rapport/1", … }' value={json}
          onChange={(e) => setJson(e.target.value)} aria-label="JSON to import" spellCheck={false} />
        {error && <div className="import-error" role="alert"><AlertTriangle size={14} /> {error}</div>}
        {report && <ImportPreview report={report} overwrite={overwrite} onOverwrite={setOverwrite} />}
      </div>
    </Dialog>
  );
}

function ImportPreview({ report, overwrite, onOverwrite }: { report: ImportReport; overwrite: boolean; onOverwrite: (v: boolean) => void }) {
  return (
    <div className="import-preview">
      <div className="facts">
        <div><b>Adds</b><span>{countText(report.added)}</span></div>
        <div><b>Fills in or updates</b><span>{countText(report.updated)}</span></div>
      </div>
      {!!report.conflicts.length && (
        <>
          <div className="row" style={{ justifyContent: "space-between", marginTop: 12 }}>
            <div className="overline">{report.conflicts.length} {report.conflicts.length === 1 ? "difference" : "differences"} from what you have</div>
            <label className="row small" style={{ gap: 8 }}>
              Replace mine with the file's
              <Switch label="Replace mine with the file's" checked={overwrite} onChange={onOverwrite} />
            </label>
          </div>
          <table className="conflicts">
            <thead><tr><th>What</th><th>Yours</th><th>In the file</th></tr></thead>
            <tbody>
              {report.conflicts.map((c, i) => (
                <tr key={i}>
                  <td><b>{c.subject}</b> <span className="faint">{c.field}</span></td>
                  <td className={overwrite ? "old" : "kept"}>{c.current || "—"}</td>
                  <td className={overwrite ? "kept" : "old"}>{c.incoming || "—"}</td>
                </tr>
              ))}
            </tbody>
          </table>
          <p className="xs faint">{overwrite ? "The file's values replace yours." : "Yours are kept. Turn on the switch to use the file's values instead."}</p>
        </>
      )}
      {!!report.warnings.length && (
        <>
          <div className="overline" style={{ marginTop: 12 }}>Check these</div>
          <ul className="import-warnings">{report.warnings.map((w, i) => <li key={i}><AlertTriangle size={13} /> {w}</li>)}</ul>
        </>
      )}
    </div>
  );
}
