// The History tab: unit and project moves and role changes, newest first.
import { useEffect, useState } from "react";
import { History, Trash2 } from "lucide-react";
import { api, errorText } from "../../api";
import type { TimelineEntry } from "../../types";
import { MEMBERSHIP_KIND_LABELS } from "../../types";
import { useToast, useVault } from "../../context";
import { Card, EmptyState, EntityIcon, IconButton, monthYear } from "../../components/ui";
import { dayMonth } from "../../dates";

function when(d: string | null) {
  if (!d) return "Date unknown";
  return d.length === 10 ? dayMonth(d) : monthYear(d);
}

function What({ e }: { e: TimelineEntry }) {
  const place = <b>{e.place}</b>;
  const as = e.membership && e.membership !== "employee" ? <span className="kind-tag">{MEMBERSHIP_KIND_LABELS[e.membership]}</span> : null;
  if (e.kind === "joined") return <>Joined {place}{e.role && <> as {e.role}</>} {as}</>;
  if (e.kind === "left") return <>Left {place}{e.role && <span className="muted"> (was {e.role})</span>}</>;
  return <>{e.previous ?? "No role"} → <b>{e.role ?? "no role"}</b> in {e.place}</>;
}

export default function HistoryTab({ personId, firstName, version }: { personId: number; firstName: string; version: unknown }) {
  const toast = useToast();
  const { run } = useVault();
  const [items, setItems] = useState<TimelineEntry[] | null>(null);
  const load = () => api.personTimeline(personId).then(setItems).catch((e) => toast(errorText(e), "error"));
  // eslint-disable-next-line react-hooks/exhaustive-deps
  useEffect(() => { load(); }, [personId, version]);
  if (!items) return null;
  return (
    <Card title="History" icon={History} count={items.length}>
      {!items.length && <EmptyState compact icon={History} title="">{firstName}'s moves between units and projects, and role changes, show up here as you record them.</EmptyState>}
      <ul className="timeline history">
        {items.map((e, i) => (
          <li key={i} className={`h-${e.kind}`}>
            <div className="row" style={{ alignItems: "flex-start" }}>
              <div className="grow">
                <div className="when">{when(e.date)}</div>
                <div className="what row" style={{ gap: 6 }}><EntityIcon kind={e.place_kind} size="sm" /><span><What e={e} /></span></div>
              </div>
              {e.change_id && <IconButton size="sm" danger icon={Trash2} label="Remove this change"
                onClick={async () => { if (await run(() => api.deleteRoleChange(e.change_id!))) load(); }} />}
            </div>
          </li>
        ))}
      </ul>
      <p className="xs faint" style={{ marginTop: 8 }}>Joining and leaving dates come from {firstName}'s units and projects; click a chip on Overview to change them. Role changes are recorded when you change a role.</p>
    </Card>
  );
}
