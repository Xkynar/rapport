import { useCallback, useEffect, useMemo, useState } from "react";
import { BriefcaseBusiness, ChevronDown, Heart, ChevronRight, FolderKanban, GripVertical, Network, Pencil, Plus, Sparkles, Trash2, X } from "lucide-react";
import { api, errorText } from "../api";
import type { Member, OrgKind, OrgUnit, OrgUnitInput, Project, ProjectInput, Topic } from "../types";
import { MEMBERSHIP_KIND_LABELS } from "../types";
import { useDialogs, useToast, useVault } from "../context";
import { Avatar, Button, Card, EmptyState, EntityIcon, Field, IconButton, monthYear } from "../components/ui";
import { Dialog } from "../components/Dialog";
import { unitOptions, unitPath } from "../sorting";
import { forgetInterests, forgetRoles, useInterests, useRoles } from "../components/RoleInput";

type Sel = { type: "org_unit"; item: OrgUnit } | { type: "project"; item: Project } | { type: "topic"; item: Topic };

export default function OrgView() {
  const { thumbs, openPerson, go, run, people } = useVault();
  const { confirm, prompt } = useDialogs();
  const toast = useToast();
  const [units, setUnits] = useState<OrgUnit[]>([]);
  const [projects, setProjects] = useState<Project[]>([]);
  const [topics, setTopics] = useState<Topic[]>([]);
  const [sel, setSel] = useState<Sel | null>(null);
  const [members, setMembers] = useState<Member[]>([]);
  const [collapsed, setCollapsed] = useState<Set<number>>(new Set());
  const [creating, setCreating] = useState<"unit" | "project" | null>(null);

  const reload = useCallback(async () => {
    const [u, p, t] = await Promise.all([api.listOrgUnits(), api.listProjects(), api.listTopics()]);
    setUnits(u); setProjects(p); setTopics(t);
    // Keep the side panel in step (e.g. its teams after an edit).
    setSel((s) => (s?.type === "project" ? (p.find((x) => x.id === s.item.id) ? { type: "project", item: p.find((x) => x.id === s.item.id)! } : null) : s));
  }, []);
  useEffect(() => { reload().catch((e) => toast(errorText(e), "error")); }, [reload, toast]);

  useEffect(() => {
    if (!sel) return;
    const f = sel.type === "org_unit" ? api.orgUnitMembers(sel.item.id) : sel.type === "project" ? api.projectMembers(sel.item.id) : Promise.resolve([] as Member[]);
    f.then(setMembers).catch((e) => toast(errorText(e), "error"));
  }, [sel, toast]);

  const children = useMemo(() => {
    const m = new Map<number | null, OrgUnit[]>();
    for (const u of units) m.set(u.parent_id, [...(m.get(u.parent_id) ?? []), u]);
    return m;
  }, [units]);

  const act = async (f: () => Promise<unknown>, ok?: string) => { if (await run(f, ok)) await reload(); };
  const roles = useRoles();
  const interests = useInterests();
  const renameInterest = async (name: string) => {
    const to = await prompt({ title: `Rename “${name}”`, label: "New name", initial: name, confirm: "Rename",
      body: "Changes it for everyone who has it. Use the name of another interest to merge the two." });
    if (!to || to.trim() === name) return;
    let final = "";
    if (await run(async () => { final = await api.renameInterest(name, to); }, "Interest renamed")) {
      forgetInterests();
      if (final !== to.trim()) toast(`Merged into “${final}”`);
    }
  };
  const renameRole = async (name: string) => {
    const to = await prompt({ title: `Rename “${name}”`, label: "New name", initial: name, confirm: "Rename",
      body: "Changes it for everyone who has it. Use the name of another role to merge the two." });
    if (!to || to.trim() === name) return;
    let final = "";
    if (await run(async () => { final = await api.renameRole(name, to); }, "Role renamed")) {
      forgetRoles();
      if (final !== to.trim()) toast(`Merged into “${final}”`);
    }
  };

  // Drag a unit onto another to nest it, or onto "top level" to un-nest it.
  const [dragId, setDragId] = useState<number | null>(null);
  const [dropOn, setDropOn] = useState<number | "root" | null>(null);
  const descendants = useCallback((id: number) => {
    const out = new Set<number>([id]);
    const walk = (p: number) => { for (const c of children.get(p) ?? []) { out.add(c.id); walk(c.id); } };
    walk(id);
    return out;
  }, [children]);
  const blocked = useMemo(() => (dragId == null ? new Set<number>() : descendants(dragId)), [dragId, descendants]);
  const canDrop = (target: number | "root") => {
    if (dragId == null) return false;
    const u = units.find((x) => x.id === dragId);
    if (!u) return false;
    return target === "root" ? u.parent_id != null : !blocked.has(target) && u.parent_id !== target;
  };
  const moveUnit = async (id: number, parent: number | null) => {
    const u = units.find((x) => x.id === id);
    if (!u) return;
    const where = parent == null ? "the top level" : units.find((x) => x.id === parent)?.name;
    await act(() => api.updateOrgUnit(id, { ...u, parent_id: parent }), `Moved ${u.name} to ${where}`);
    if (parent != null) setCollapsed((s) => { const n = new Set(s); n.delete(parent); return n; });
  };
  const endDrag = () => { setDragId(null); setDropOn(null); };
  const dropProps = (target: number | "root") => ({
    onDragOver: (e: React.DragEvent) => { if (canDrop(target)) { e.preventDefault(); e.dataTransfer.dropEffect = "move"; if (dropOn !== target) setDropOn(target); } },
    onDragLeave: (e: React.DragEvent) => { if (!e.currentTarget.contains(e.relatedTarget as Node)) setDropOn((d) => (d === target ? null : d)); },
    onDrop: (e: React.DragEvent) => { e.preventDefault(); const id = dragId; endDrag(); if (id != null && target !== id) moveUnit(id, target === "root" ? null : target); },
  });

  const [editing, setEditing] = useState<{ type: "unit"; item: OrgUnit } | { type: "project"; item: Project } | null>(null);

  // A plain function (not a component) so rows aren't remounted mid-drag.
  const tree = (parent: number | null, depth: number): React.ReactNode =>
    (children.get(parent) ?? []).map((u) => {
      const kids = children.get(u.id)?.length ?? 0;
      const open = !collapsed.has(u.id);
      const cls = ["tree-row", sel?.type === "org_unit" && sel.item.id === u.id ? "active" : "", dragId === u.id ? "dragging" : "", dropOn === u.id ? "drop-target" : "", dragId != null && blocked.has(u.id) && dragId !== u.id ? "no-drop" : ""].filter(Boolean).join(" ");
      return (
        <div key={u.id}>
          <div className={cls} style={{ paddingLeft: 8 + depth * 18 }} draggable
            title="Drag onto another unit to nest it"
            onDragStart={(e) => { e.dataTransfer.effectAllowed = "move"; e.dataTransfer.setData("text/plain", u.name); setDragId(u.id); }}
            onDragEnd={endDrag}
            {...dropProps(u.id)}
            onClick={() => setSel({ type: "org_unit", item: u })}>
            <GripVertical size={14} className="grip" aria-hidden />
            <button type="button" className="caret" aria-label={open ? "Collapse" : "Expand"} style={{ visibility: kids ? "visible" : "hidden" }}
              onClick={(e) => { e.stopPropagation(); setCollapsed((s) => { const n = new Set(s); if (n.has(u.id)) n.delete(u.id); else n.add(u.id); return n; }); }}>
              {open ? <ChevronDown size={14} /> : <ChevronRight size={14} />}
            </button>
            <EntityIcon kind={u.kind} size="sm" />
            <span className="name">{u.name}{u.alias && <span className="faint" style={{ fontWeight: 400 }}> · {u.alias}</span>}</span>
            {u.color && <span className="color-dot" style={{ background: u.color }} aria-hidden />}
            <span className="row-actions">
              <IconButton icon={Pencil} label={`Edit ${u.name}`} size="sm" onClick={(e) => { e.stopPropagation(); setEditing({ type: "unit", item: u }); }} />
            </span>
          </div>
          {open && tree(u.id, depth + 1)}
        </div>
      );
    });

  const selName = sel ? sel.item.name : "";
  const rename = async () => {
    if (!sel) return;
    const name = await prompt({ title: `Rename ${selName}`, label: "Name", initial: selName, confirm: "Rename" });
    if (!name) return;
    if (sel.type === "org_unit") await act(() => api.updateOrgUnit(sel.item.id, { ...sel.item, name }), "Renamed");
    else if (sel.type === "project") await act(() => api.updateProject(sel.item.id, { ...sel.item, name }), "Renamed");
    else await act(() => api.renameTopic(sel.item.id, name), "Renamed");
    setSel({ ...sel, item: { ...sel.item, name } } as Sel);
  };
  const remove = async () => {
    if (!sel) return;
    const body = sel.type === "org_unit" ? "Its sub-units move to the top level. People stay, only their membership is removed." : sel.type === "project" ? "People stay, only their membership is removed." : "This removes the topic from everyone who has it.";
    if (!(await confirm({ title: `Delete ${selName}?`, body, confirm: "Delete", danger: true }))) return;
    if (sel.type === "org_unit") await act(() => api.deleteOrgUnit(sel.item.id), `Deleted ${selName}`);
    else if (sel.type === "project") await act(() => api.deleteProject(sel.item.id), `Deleted ${selName}`);
    else await act(() => api.deleteTopic(sel.item.id), `Deleted ${selName}`);
    setSel(null);
  };

  return (
    <>
      <header className="page-head"><h1>Units & projects</h1><span className="sub">Companies, departments and teams, plus projects, roles, interests and topics</span></header>
      <div className="org" style={{ flex: 1, minHeight: 0 }}>
        <div className="org-main">
          <div className="org-cards">
            <Card title="Units" icon={Network} count={units.length} actions={<Button size="sm" variant="ghost" icon={Plus} onClick={() => setCreating("unit")}>Add</Button>}>
              {tree(null, 0)}
              {!units.length && <EmptyState compact icon={Network} title="">Add your company, its departments and teams. Each is a unit.</EmptyState>}
              {units.length > 1 && (
                // Always mounted (adding a drop target mid-drag is unreliable in
                // WebKit); it reads as a hint until a drag starts.
                <div className={`drop-root ${dragId != null ? "active" : ""} ${dropOn === "root" ? "drop-target" : ""} ${dragId != null && !canDrop("root") ? "disabled" : ""}`} {...dropProps("root")}>
                  {dragId != null ? "Drop here to make it top level" : "Drag a unit onto another to put it inside, or here to make it top level."}
                </div>
              )}
            </Card>
            <Card title="Projects" icon={FolderKanban} count={projects.length} actions={<Button size="sm" variant="ghost" icon={Plus} onClick={() => setCreating("project")}>Add</Button>}>
              {projects.map((p) => (
                <div key={p.id} className={`tree-row ${sel?.type === "project" && sel.item.id === p.id ? "active" : ""}`} onClick={() => setSel({ type: "project", item: p })}>
                  <EntityIcon kind="project" size="sm" /><span className="name">{p.name}</span>
                  {p.ongoing && <span className="kind-tag">ongoing</span>}
                  {p.unit_ids.length > 0
                    ? <span className="xs faint truncate" style={{ maxWidth: 160 }}>{p.unit_ids.map((u) => units.find((x) => x.id === u)?.name).filter(Boolean).join(", ")}</span>
                    : p.description && <span className="xs faint truncate" style={{ maxWidth: 140 }}>{p.description}</span>}
                  <span className="row-actions">
                    <IconButton icon={Pencil} label={`Edit ${p.name}`} size="sm" onClick={(e) => { e.stopPropagation(); setEditing({ type: "project", item: p }); }} />
                  </span>
                </div>
              ))}
              {!projects.length && <EmptyState compact icon={FolderKanban} title="">Add the projects people and teams work on, including ongoing ones like a product.</EmptyState>}
            </Card>
            <Card title="Roles" icon={BriefcaseBusiness} count={roles.length}>
              <div className="row wrap" style={{ gap: 6 }}>
                {roles.map((r) => (
                  <span key={r.name} className="chip role-chip">
                    <button type="button" className="role-name" title={`Everyone who is ${r.name}`} onClick={() => go({ view: "people", role: r.name })}>
                      <BriefcaseBusiness size={12} className="faint" aria-hidden /><span>{r.name}</span><span className="sub">{r.people}</span>
                    </button>
                    <button type="button" className="x" aria-label={`Rename ${r.name}`} title="Rename or merge" onClick={() => renameRole(r.name)}><Pencil size={11} /></button>
                  </span>
                ))}
              </div>
              {!roles.length && <EmptyState compact icon={BriefcaseBusiness} title="">Roles appear when you give someone a role in a unit or project.</EmptyState>}
            </Card>
            <Card title="Interests" icon={Heart} count={interests.length}>
              <div className="row wrap" style={{ gap: 6 }}>
                {interests.map((r) => (
                  <span key={r.name} className="chip role-chip">
                    <button type="button" className="role-name" title={`Everyone into ${r.name}`} onClick={() => go({ view: "people", interest: r.name })}>
                      <Heart size={12} className="faint" aria-hidden /><span>{r.name}</span><span className="sub">{r.people}</span>
                    </button>
                    <button type="button" className="x" aria-label={`Rename ${r.name}`} title="Rename or merge" onClick={() => renameInterest(r.name)}><Pencil size={11} /></button>
                  </span>
                ))}
              </div>
              {!interests.length && <EmptyState compact icon={Heart} title="">Hobbies and interests appear when you add them on someone's Personal tab.</EmptyState>}
            </Card>
            <Card title="Topics" icon={Sparkles} count={topics.length}>
              <div className="row wrap" style={{ gap: 6 }}>
                {topics.map((t) => (
                  <button key={t.id} type="button" className="chip" onClick={() => setSel({ type: "topic", item: t })}
                    style={sel?.type === "topic" && sel.item.id === t.id ? { background: "var(--accent-soft)", borderColor: "var(--accent)" } : undefined}>
                    <Sparkles size={12} style={{ color: "var(--c-topic)" }} /><span>{t.name}</span>
                  </button>
                ))}
              </div>
              {!topics.length && <EmptyState compact icon={Sparkles} title="">Topics appear when you add a skill to someone.</EmptyState>}
            </Card>
          </div>
        </div>
        {sel && (
          <aside className="org-side" aria-label={selName}>
            <div className="row" style={{ marginBottom: 16 }}>
              <EntityIcon kind={sel.type === "org_unit" ? sel.item.kind : sel.type === "project" ? "project" : "topic"} />
              <div className="grow"><h2 className="truncate">{selName}</h2>
                <div className="xs muted">{sel.type === "org_unit" ? [sel.item.kind, sel.item.alias].filter(Boolean).join(" · ") : sel.type === "project" ? (sel.item.ongoing ? "project · ongoing" : "project") : "topic"}</div></div>
              <IconButton icon={X} label="Close" onClick={() => setSel(null)} />
            </div>
            {sel.type === "project" && sel.item.description && <p className="small muted" style={{ marginBottom: 12 }}>{sel.item.description}</p>}
            {(() => {
              // Teams on a project, or projects of a unit: click to jump.
              const links = sel.type === "project"
                ? sel.item.unit_ids.flatMap((u) => { const x = units.find((y) => y.id === u); return x ? [{ key: `o${u}`, kind: x.kind, label: unitPath(units, x), go: () => setSel({ type: "org_unit", item: x }) }] : []; })
                : sel.type === "org_unit"
                  ? projects.filter((p) => p.unit_ids.includes(sel.item.id)).map((p) => ({ key: `j${p.id}`, kind: "project" as const, label: p.name, go: () => setSel({ type: "project", item: p }) }))
                  : [];
              if (sel.type === "topic") return null;
              return (
                <div style={{ marginBottom: 12 }} aria-label={sel.type === "project" ? "Teams on this project" : "Projects"}>
                  <div className="overline" style={{ marginBottom: 6 }}>{sel.type === "project" ? "Teams" : "Works on"}</div>
                  {links.length
                    ? <div className="row wrap" style={{ gap: 6 }}>{links.map((l) => (
                        <button key={l.key} type="button" className="chip" onClick={l.go}><EntityIcon kind={l.kind} size="sm" /><span>{l.label}</span></button>
                      ))}</div>
                    : <p className="small muted">{sel.type === "project" ? "No teams yet. Edit the project to add the teams that work on it." : "No projects yet. Edit a project to add this unit as one of its teams."}</p>}
                </div>
              );
            })()}
            {sel.type === "org_unit" && (sel.item.description || sel.item.location || sel.item.link || sel.item.notes) && (
              <dl className="facts" style={{ marginBottom: 12 }}>
                {sel.item.description && <><dt>What it does</dt><dd>{sel.item.description}</dd></>}
                {sel.item.location && <><dt>Location</dt><dd>{sel.item.location}</dd></>}
                {sel.item.link && <><dt>Link</dt><dd className="select-all">{sel.item.link}</dd></>}
                {sel.item.notes && <><dt>Notes</dt><dd style={{ whiteSpace: "pre-wrap" }}>{sel.item.notes}</dd></>}
              </dl>
            )}
            <div className="row wrap" style={{ marginBottom: 16 }}>
              <Button size="sm" variant="primary" icon={Sparkles} onClick={() => go({ view: "who", target: { type: sel.type, id: sel.item.id } })}>Who to ask</Button>
              {sel.type === "topic"
                ? <Button size="sm" icon={Pencil} onClick={rename}>Rename</Button>
                : <Button size="sm" icon={Pencil} onClick={() => setEditing(sel.type === "org_unit" ? { type: "unit", item: sel.item } : { type: "project", item: sel.item })}>Edit</Button>}
              <Button size="sm" variant="danger" icon={Trash2} onClick={remove}>Delete</Button>
            </div>
            {sel.type !== "topic" && (
              <>
                {([["Members", members.filter((m) => !m.until)], ["Former members", members.filter((m) => m.until)]] as const).map(([title, list]) => !!list.length && (
                  <div key={title} style={{ marginBottom: 12, opacity: title === "Members" ? 1 : 0.75 }}>
                    <div className="overline" style={{ marginBottom: 6 }}>{title}</div>
                    <ul className="list">
                      {list.map((m) => {
                        const p = people.find((x) => x.id === m.person.id);
                        const sub = m.until ? [m.role, `until ${monthYear(m.until)}`].filter(Boolean).join(" · ") : m.role ?? p?.title ?? "";
                        const tag = m.kind !== "employee" ? MEMBERSHIP_KIND_LABELS[m.kind] : null;
                        return (
                          <li key={m.person.id} className="list-row" onClick={() => openPerson(m.person.id)}>
                            <Avatar id={m.person.id} name={m.person.name} src={thumbs[m.person.id]} size={30} me={p?.is_me} />
                            <div className="grow"><div className="title truncate">{m.person.name}{tag && <span className="kind-tag" style={{ marginLeft: 6 }}>{tag}</span>}</div><div className="subtitle truncate">{sub}</div></div>
                          </li>
                        );
                      })}
                    </ul>
                  </div>
                ))}
                {!members.length && <p className="small muted">No members yet. Add people from their profile.</p>}
              </>
            )}
            {sel.type === "topic" && <p className="small muted">Use “Who to ask” to see who knows {selName}, ranked by level.</p>}
          </aside>
        )}
      </div>
      {creating === "unit" && <UnitDialog units={units} onClose={() => setCreating(null)} onSave={async (input) => { await act(() => api.createOrgUnit(input), `Added ${input.name}`); setCreating(null); }} />}
      {creating === "project" && <ProjectDialog units={units} onClose={() => setCreating(null)} onSave={async (input) => { await act(() => api.createProject(input), `Added ${input.name}`); setCreating(null); }} />}
      {editing?.type === "unit" && <UnitDialog units={units} initial={editing.item} exclude={descendants(editing.item.id)} onClose={() => setEditing(null)}
        onSave={async (input) => {
          const id = editing.item.id;
          if (await run(() => api.updateOrgUnit(id, input), "Saved")) {
            await reload(); setEditing(null);
            if (sel?.type === "org_unit" && sel.item.id === id) setSel({ type: "org_unit", item: { ...sel.item, ...input, parent_id: input.parent_id ?? null, notes: input.notes ?? "" } });
          }
        }} />}
      {editing?.type === "project" && <ProjectDialog units={units} initial={editing.item} onClose={() => setEditing(null)}
        onSave={async (input) => {
          const id = editing.item.id;
          if (await run(() => api.updateProject(id, input), "Saved")) { await reload(); setEditing(null); }
        }} />}
    </>
  );
}

export const UNIT_COLORS = ["#8e86a8", "#5fb4e8", "#4fd1c5", "#3ddc97", "#ffc46b", "#ff9f5a", "#ff7ab6", "#b9a6ff"];

function UnitDialog({ units, initial, exclude, onClose, onSave }: { units: OrgUnit[]; initial?: OrgUnit; exclude?: Set<number>; onClose: () => void; onSave: (input: OrgUnitInput) => void }) {
  const [f, setF] = useState<OrgUnitInput & { parent: number }>({
    name: initial?.name ?? "", kind: initial?.kind ?? (units.length ? "team" : "company"), parent: initial?.parent_id ?? 0,
    notes: initial?.notes ?? "", alias: initial?.alias ?? "", description: initial?.description ?? "",
    location: initial?.location ?? "", link: initial?.link ?? "", color: initial?.color ?? "",
  });
  const set = <K extends keyof typeof f>(k: K, v: (typeof f)[K]) => setF((x) => ({ ...x, [k]: v }));
  const options = unitOptions(units, (u) => !exclude?.has(u.id));
  const submit = () => {
    if (!f.name.trim()) return;
    const { parent, ...rest } = f;
    onSave({ ...rest, name: f.name.trim(), parent_id: parent || null });
  };
  return (
    <Dialog title={initial ? `Edit ${initial.name}` : "Add unit"} onClose={onClose} wide
      footer={<><Button onClick={onClose}>Cancel</Button><Button variant="primary" type="submit" form="unit-form" disabled={!f.name.trim()}>{initial ? "Save" : "Add"}</Button></>}>
      <form id="unit-form" className="col" style={{ gap: 12 }} onSubmit={(e) => { e.preventDefault(); submit(); }}>
        <div className="grid-2" style={{ gap: 12, gridTemplateColumns: "2fr 1fr" }}>
          <Field label="Name"><input className="input" autoFocus value={f.name} onChange={(e) => set("name", e.target.value)} /></Field>
          <Field label="Short name" hint="Alias or acronym"><input className="input" placeholder="e.g. NWC" value={f.alias} onChange={(e) => set("alias", e.target.value)} /></Field>
        </div>
        <div className="grid-2" style={{ gap: 12, gridTemplateColumns: "1fr 1fr" }}>
          <Field label="Kind">
            <select className="select" value={f.kind} onChange={(e) => set("kind", e.target.value as OrgKind)}>
              <option value="company">Company</option><option value="department">Department</option><option value="team">Team</option>
            </select>
          </Field>
          <Field label="Part of" hint={initial ? "Or drag it in the org chart" : undefined}>
            <select className="select" value={f.parent} onChange={(e) => set("parent", Number(e.target.value))}>
              <option value={0}>Nothing (top level)</option>
              {options.map((u) => <option key={u.id} value={u.id}>{u.label}</option>)}
            </select>
          </Field>
        </div>
        <Field label="What it does" hint="Optional"><input className="input" placeholder="e.g. Owns checkout and payments" value={f.description} onChange={(e) => set("description", e.target.value)} /></Field>
        <div className="grid-2" style={{ gap: 12, gridTemplateColumns: "1fr 1fr" }}>
          <Field label="Location" hint="Optional"><input className="input" placeholder="e.g. Lisbon, remote" value={f.location} onChange={(e) => set("location", e.target.value)} /></Field>
          <Field label="Link" hint="Wiki, channel… (not opened)"><input className="input" placeholder="e.g. #team-payments" value={f.link} onChange={(e) => set("link", e.target.value)} /></Field>
        </div>
        <Field label="Colour" hint="Used for its box in the Landscape">
          <div className="row" style={{ gap: 6 }} role="radiogroup" aria-label="Colour">
            <button type="button" role="radio" aria-checked={!f.color} className={`swatch auto ${!f.color ? "on" : ""}`} title="Default for its kind" onClick={() => set("color", "")}>Auto</button>
            {UNIT_COLORS.map((c) => (
              <button key={c} type="button" role="radio" aria-checked={f.color === c} aria-label={c} className={`swatch ${f.color === c ? "on" : ""}`} style={{ background: c }} onClick={() => set("color", c)} />
            ))}
          </div>
        </Field>
        <Field label="Notes" hint="Optional"><textarea className="textarea" rows={3} value={f.notes} onChange={(e) => set("notes", e.target.value)} /></Field>
      </form>
    </Dialog>
  );
}

function ProjectDialog({ units, initial, onClose, onSave }: { units: OrgUnit[]; initial?: Project; onClose: () => void; onSave: (input: ProjectInput) => void }) {
  const [name, setName] = useState(initial?.name ?? "");
  const [ongoing, setOngoing] = useState(initial?.ongoing ?? false);
  const [teams, setTeams] = useState<number[]>(initial?.unit_ids ?? []);
  const [desc, setDesc] = useState(initial?.description ?? "");
  const options = unitOptions(units, (u) => !teams.includes(u.id));
  return (
    <Dialog title={initial ? `Edit ${initial.name}` : "Add project"} onClose={onClose}
      footer={<><Button onClick={onClose}>Cancel</Button><Button variant="primary" type="submit" form="proj-form" disabled={!name.trim()}>{initial ? "Save" : "Add"}</Button></>}>
      <form id="proj-form" className="col" style={{ gap: 12 }} onSubmit={(e) => { e.preventDefault(); if (name.trim()) onSave({ name: name.trim(), ongoing, unit_ids: teams, description: desc }); }}>
        <Field label="Name"><input className="input" autoFocus value={name} onChange={(e) => setName(e.target.value)} /></Field>
        <label className="row small" style={{ gap: 8, cursor: "pointer" }}>
          <input type="checkbox" checked={ongoing} onChange={(e) => setOngoing(e.target.checked)} />
          <span>Ongoing <span className="faint">· no planned end, like a product people keep using</span></span>
        </label>
        <Field label="Teams working on it" hint="Optional">
          <div className="col" style={{ gap: 6 }}>
            {teams.length > 0 && (
              <div className="row wrap" style={{ gap: 6 }}>
                {teams.map((t) => { const u = units.find((x) => x.id === t); return u && (
                  <span key={t} className="chip"><EntityIcon kind={u.kind} size="sm" /><span>{unitPath(units, u)}</span>
                    <button type="button" className="x" aria-label={`Remove ${u.name}`} onClick={() => setTeams(teams.filter((x) => x !== t))}><X size={11} /></button></span>
                ); })}
              </div>
            )}
            {options.length > 0 && (
              <select className="select" aria-label="Add a team" value="" onChange={(e) => { const v = Number(e.target.value); if (v) setTeams([...teams, v]); }}>
                <option value="">Add a team…</option>
                {options.map((o) => <option key={o.id} value={o.id}>{o.label}</option>)}
              </select>
            )}
          </div>
        </Field>
        <Field label="Description" hint="Optional"><textarea className="textarea" rows={3} value={desc} onChange={(e) => setDesc(e.target.value)} /></Field>
      </form>
    </Dialog>
  );
}
