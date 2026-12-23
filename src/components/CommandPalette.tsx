import { useEffect, useMemo, useRef, useState } from "react";
import { BriefcaseBusiness, Heart, Lock, Network, Plus, Search, Settings, Sparkles, Waypoints, type LucideIcon } from "lucide-react";
import { api } from "../api";
import type { SearchResults } from "../types";
import { useVault } from "../context";
import { Avatar, EntityIcon } from "./ui";

// Matched terms arrive wrapped in \u0002 … \u0003 (see rapport_core::search).
export function Highlighted({ text }: { text: string }) {
  const parts = text.split(/(\u0002[^\u0003]*\u0003)/);
  return <>{parts.map((p, i) => (p.startsWith("\u0002") ? <mark key={i}>{p.slice(1, -1)}</mark> : <span key={i}>{p}</span>))}</>;
}

interface Item { key: string; group: string; text?: string; render: React.ReactNode; run: () => void }

export default function CommandPalette({ onClose, onLock }: { onClose: () => void; onLock: () => void }) {
  const { go, openPerson, thumbs, people } = useVault();
  const [q, setQ] = useState("");
  const [res, setRes] = useState<SearchResults | null>(null);
  const [active, setActive] = useState(0);
  const listRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!q.trim()) { setRes(null); return; }
    const t = setTimeout(() => api.search(q, 12).then(setRes).catch(() => setRes(null)), 120);
    return () => clearTimeout(t);
  }, [q]);

  const items = useMemo<Item[]>(() => {
    const done = (f: () => void) => () => { f(); onClose(); };
    const action = (key: string, label: string, Icon: LucideIcon, f: () => void): Item => ({
      key, group: "Actions", text: label.toLowerCase(),
      render: <><span className="ent sm" style={{ "--ent": "var(--text-muted)" } as React.CSSProperties}><Icon size={13} /></span><span>{label}</span></>,
      run: done(f),
    });
    const actions = [
      action("a-new", "Add a person", Plus, () => go({ view: "people", personId: -1 })),
      action("a-land", "Open the landscape", Waypoints, () => go({ view: "landscape" })),
      action("a-who", "Who should I ask about…", Sparkles, () => go({ view: "who" })),
      action("a-org", "Units & projects", Network, () => go({ view: "org" })),
      action("a-set", "Settings", Settings, () => go({ view: "settings" })),
      action("a-lock", "Lock vault", Lock, onLock),
    ];
    const needle = q.trim().toLowerCase();
    const matching = needle ? actions.filter((a) => a.text?.includes(needle)) : actions;
    if (!res) return matching;
    const meta = new Map(people.map((p) => [p.id, p]));
    const out: Item[] = [];
    for (const h of res.people) {
      out.push({
        key: `p${h.person.id}`, group: "People", run: done(() => openPerson(h.person.id)),
        render: (
          <>
            <Avatar id={h.person.id} name={h.person.name} src={thumbs[h.person.id]} size={26} me={meta.get(h.person.id)?.is_me} />
            <div className="grow">
              <div className="small" style={{ fontWeight: 550 }}>{h.person.name} {h.title && <span className="muted" style={{ fontWeight: 400 }}>· {h.title}</span>}</div>
              {h.snippet && <div className="snippet"><Highlighted text={h.snippet} /></div>}
            </div>
          </>
        ),
      });
    }
    for (const u of res.org_units) out.push({ key: `o${u.id}`, group: "Units", run: done(() => go({ view: "who", target: { type: "org_unit", id: u.id } })), render: <><EntityIcon kind={u.kind} size="sm" /><span className="small">{u.name}</span><span className="faint xs">Who to ask</span></> });
    for (const p of res.projects) out.push({ key: `j${p.id}`, group: "Projects", run: done(() => go({ view: "who", target: { type: "project", id: p.id } })), render: <><EntityIcon kind="project" size="sm" /><span className="small">{p.name}</span><span className="faint xs">Who to ask</span></> });
    for (const r of res.roles ?? []) out.push({ key: `r${r.name}`, group: "Roles", run: done(() => go({ view: "people", role: r.name })), render: <><BriefcaseBusiness size={16} className="faint" aria-hidden /><span className="small">{r.name}</span><span className="faint xs">{r.people} {r.people === 1 ? "person" : "people"}</span></> });
    for (const r of res.interests ?? []) out.push({ key: `i${r.name}`, group: "Interests", run: done(() => go({ view: "people", interest: r.name })), render: <><Heart size={16} className="faint" aria-hidden /><span className="small">{r.name}</span><span className="faint xs">{r.people} {r.people === 1 ? "person" : "people"}</span></> });
    for (const t of res.topics) out.push({ key: `t${t.id}`, group: "Topics", run: done(() => go({ view: "who", target: { type: "topic", id: t.id } })), render: <><EntityIcon kind="topic" size="sm" /><span className="small">{t.name}</span><span className="faint xs">Who to ask</span></> });
    return [...out, ...matching];
  }, [res, q, go, openPerson, onClose, onLock, thumbs, people]);

  useEffect(() => setActive(0), [items]);
  useEffect(() => {
    listRef.current?.querySelector(".palette-item.active")?.scrollIntoView({ block: "nearest" });
  }, [active]);

  const onKey = (e: React.KeyboardEvent) => {
    if (e.key === "ArrowDown") { e.preventDefault(); setActive((a) => Math.min(items.length - 1, a + 1)); }
    else if (e.key === "ArrowUp") { e.preventDefault(); setActive((a) => Math.max(0, a - 1)); }
    else if (e.key === "Enter") { e.preventDefault(); items[active]?.run(); }
    else if (e.key === "Escape") { e.preventDefault(); onClose(); }
  };

  let lastGroup = "";
  return (
    <div className="backdrop palette-backdrop" onMouseDown={(e) => { if (e.target === e.currentTarget) onClose(); }}>
      <div className="palette" role="dialog" aria-modal="true" aria-label="Search">
        <div className="palette-input">
          <Search size={18} aria-hidden />
          <input autoFocus placeholder="Search people, units, projects, skills, notes…" value={q}
            onChange={(e) => setQ(e.target.value)} onKeyDown={onKey} aria-label="Search" />
        </div>
        <div className="palette-results" ref={listRef}>
          {items.map((it, i) => {
            const header = it.group !== lastGroup ? <div className="palette-group overline">{it.group}</div> : null;
            lastGroup = it.group;
            return (
              <div key={it.key}>
                {header}
                <div className={`palette-item ${i === active ? "active" : ""}`} onMouseMove={() => setActive(i)} onClick={it.run}>
                  {it.render}
                </div>
              </div>
            );
          })}
          {res && !items.length && <div className="empty compact small" style={{ padding: 16 }}>Nothing matches “{q}”.</div>}
        </div>
        <div className="palette-foot"><span><kbd>↑</kbd> <kbd>↓</kbd> to move</span><span><kbd>↵</kbd> to open</span><span><kbd>esc</kbd> to close</span></div>
      </div>
    </div>
  );
}
