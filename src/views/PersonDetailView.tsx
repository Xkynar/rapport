import { useCallback, useEffect, useRef, useState } from "react";
import {
  Camera, ClipboardPaste, History as HistoryIcon, Mail, MapPin, MoreHorizontal, NotebookPen, Pencil, Phone, Route as RouteIcon, Sparkles, Trash2,
  UserCheck, Users, FolderKanban, ImageOff, MessageSquareText,
} from "lucide-react";
import { api, errorText } from "../api";
import type { Colleague, MembershipKind, OrgUnit, PersonDetail, PersonInput, PersonRef, Project, Relationship, Topic } from "../types";
import { MEMBERSHIP_KIND_LABELS } from "../types";
import { useDialogs, useToast, useVault } from "../context";
import {
  Avatar, Button, Card, Chip, EmptyState, Field, IconButton, LevelMeter, Menu, PersonPath, ScalePill, ScaleSelect, Tabs, monthYear, today,
} from "../components/ui";
import { Dialog } from "../components/Dialog";
import { prepareClipboardPhoto, preparePhoto } from "../photo";
import { sortBy, unitOptions } from "../sorting";
import { RoleInput, forgetRoles } from "../components/RoleInput";
import PersonalTab from "./person/PersonalTab";
import HistoryTab from "./person/HistoryTab";

const PASTE_KEYS = /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent) ? "⌘V" : "Ctrl+V";

type Tab = "overview" | "personal" | "relationships" | "history" | "log";
const firstName = (n: string) => n.trim().split(/\s+/)[0];

export default function PersonDetailView({ id, onDeleted }: { id: number; onDeleted: () => void }) {
  const { people, thumbs, me, reloadPeople, reloadThumbs, openPerson, run, go } = useVault();
  const { confirm } = useDialogs();
  const toast = useToast();
  const [d, setD] = useState<PersonDetail | null>(null);
  const [photo, setPhoto] = useState<string | null>(null);
  const [units, setUnits] = useState<OrgUnit[]>([]);
  const [projects, setProjects] = useState<Project[]>([]);
  const [topics, setTopics] = useState<Topic[]>([]);
  const [tab, setTab] = useState<Tab>("overview");
  const [editing, setEditing] = useState(false);
  const [path, setPath] = useState<PersonRef[] | null | undefined>(undefined);
  const [editRel, setEditRel] = useState<Relationship | null>(null);
  const [leaving, setLeaving] = useState<{ type: "team" | "project"; id: number; name: string } | null>(null);
  const [editingMembership, setEditingMembership] = useState<EditingMembership | null>(null);

  const load = useCallback(async () => {
    const [detail, u, p, t] = await Promise.all([api.personDetail(id), api.listOrgUnits(), api.listProjects(), api.listTopics()]);
    setD(detail); setUnits(u); setProjects(p); setTopics(t);
    forgetRoles(); // a role may have just been added or changed
    setPhoto(detail.person.has_photo ? await api.personPhoto(id) : null);
  }, [id]);
  useEffect(() => { load().catch((e) => toast(errorText(e), "error")); }, [load, toast]);

  useEffect(() => {
    if (tab !== "relationships" || !me || !d || d.person.is_me) return;
    api.introPath(id).then(setPath).catch(() => setPath(null));
  }, [tab, me, id, d]);
  // People they shared a team with, derived from unit dates (not stored).
  const [colleagues, setColleagues] = useState<Colleague[]>([]);
  useEffect(() => {
    if (tab !== "relationships" || !d) return;
    api.colleagues(id).then(setColleagues).catch(() => setColleagues([]));
  }, [tab, id, d]);

  // Every mutation: run, reload this profile, and the list if names/flags changed.
  const act = (f: () => Promise<unknown>, opts: { list?: boolean; ok?: string } = {}) => async () => {
    if (await run(f, opts.ok)) {
      await load();
      if (opts.list) await reloadPeople();
    }
  };

  const savePhoto = async (prepare: () => Promise<{ photo: string; thumb: string }>) => {
    try {
      const { photo, thumb } = await prepare();
      await api.setPersonPhoto(id, photo, thumb);
      await Promise.all([load(), reloadPeople(), reloadThumbs()]);
      toast("Photo updated");
    } catch (e) {
      toast(errorText(e), "error");
    }
  };
  const setPhotoFile = (file: File) => savePhoto(() => preparePhoto(file));
  // Reads the OS clipboard through the backend: WKWebView won't hand a page
  // clipboard images outside an editable field, so the DOM paste event can't.
  const pastePhoto = () => savePhoto(async () => prepareClipboardPhoto(await api.clipboardImage()));
  const pasteRef = useRef(pastePhoto);
  pasteRef.current = pastePhoto;

  // Cmd+V (Ctrl+V elsewhere) on a profile sets the photo, unless the focus
  // is in a text field or a dialog is open, where paste keeps its usual job.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key.toLowerCase() !== "v" || !(e.metaKey || e.ctrlKey) || e.shiftKey || e.altKey || e.repeat) return;
      const t = e.target as HTMLElement | null;
      if (t?.closest?.("input, textarea, select, [contenteditable='true']")) return;
      if (document.querySelector('[role="dialog"]')) return;
      e.preventDefault();
      pasteRef.current();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  if (!d) return null;
  const p = d.person;
  const fn = firstName(p.name);
  const others = people.filter((x) => x.id !== id);

  return (
    <div>
      <header className="profile-hero">
        <PhotoDrop src={photo} id={p.id} name={p.name} me={p.is_me} onFile={setPhotoFile} />
        <div className="grow" style={{ paddingTop: 6 }}>
          <h1>{p.name} {p.is_me && <span className="badge me">me</span>}</h1>
          {p.title && <div className="title">{p.title}</div>}
          {d.memberships.some((m) => !m.until) && (
            <div className="row wrap" style={{ marginTop: 10, gap: 6 }}>
              {d.memberships.filter((m) => !m.until).map((m) => <Chip key={m.org_unit.id} kind={m.org_unit.kind} label={unitLabel(m.org_unit)} sub={m.role} badge={m.kind !== "employee" ? MEMBERSHIP_KIND_LABELS[m.kind] : null} />)}
            </div>
          )}
          {(p.email || p.phone || p.location) && (
            <div className="facts">
              {p.email && <span><Mail size={14} aria-hidden />{p.email}</span>}
              {p.phone && <span><Phone size={14} aria-hidden />{p.phone}</span>}
              {p.location && <span><MapPin size={14} aria-hidden />{p.location}</span>}
            </div>
          )}
        </div>
        <div className="row">
          <Button icon={Pencil} onClick={() => setEditing(true)}>Edit</Button>
          <Menu trigger={(toggle) => <IconButton icon={MoreHorizontal} label="More actions" onClick={toggle} />}>
            {(close) => (
              <>
                {!p.is_me && <button type="button" onClick={() => { close(); act(() => api.setMe(id), { list: true, ok: `${fn} is now marked as you` })(); }}><UserCheck size={15} /> This is me</button>}
                <button type="button" onClick={() => { close(); go({ view: "landscape", focus: `p${id}` }); }}><RouteIcon size={15} /> Show in landscape</button>
                <button type="button" onClick={() => { close(); pastePhoto(); }}><ClipboardPaste size={15} /> Paste photo<kbd className="menu-kbd">{PASTE_KEYS}</kbd></button>
                {p.has_photo && <button type="button" onClick={async () => { close(); await act(() => api.removePersonPhoto(id), { list: true })(); reloadThumbs(); }}><ImageOff size={15} /> Remove photo</button>}
                <hr />
                <button type="button" className="danger" onClick={async () => {
                  close();
                  const ok = await confirm({ title: `Delete ${p.name}?`, body: "This removes them and everything about them: units, skills, relationships, the log and their photo. It can't be undone.", confirm: `Delete ${fn}`, danger: true });
                  if (ok && (await run(() => api.deletePerson(id), `Deleted ${p.name}`))) onDeleted();
                }}><Trash2 size={15} /> Delete…</button>
              </>
            )}
          </Menu>
        </div>
      </header>

      <div className="profile-tabs">
        <Tabs value={tab} onChange={setTab} tabs={[
          { value: "overview", label: "Overview" },
          { value: "personal", label: "Personal" },
          { value: "relationships", label: "Relationships", count: d.relationships.length },
          { value: "history", label: "History" },
          { value: "log", label: "Log", count: d.interactions.length },
        ]} />
      </div>

      <div className="profile-body">
        {tab === "overview" && (
          <div className="grid-2">
            <Card title="Notes" icon={NotebookPen} actions={<Button variant="ghost" size="sm" onClick={() => setEditing(true)}>Edit</Button>}>
              {p.notes.trim()
                ? <p className="notes-text">{p.notes}</p>
                : <EmptyState compact icon={NotebookPen} title="">What are they like? What are they good or bad at? Things worth bringing up, like “training for a marathon”.</EmptyState>}
            </Card>

            <Card title="Skills & topics" icon={Sparkles} count={d.topics.length}>
              <ul className="list plain-rows">
                {d.topics.map((t) => (
                  <li key={t.topic.id}>
                    <LevelMeter value={t.level} />
                    <div className="grow">
                      <div className="small" style={{ fontWeight: 550 }}>{t.topic.name}</div>
                      {t.note && <div className="xs muted">{t.note}</div>}
                    </div>
                    <ScalePill value={t.level} kind="level" />
                    <span className="actions"><IconButton size="sm" danger icon={Trash2} label={`Remove ${t.topic.name}`} onClick={act(() => api.removePersonTopic(id, t.topic.id))} /></span>
                  </li>
                ))}
              </ul>
              {!d.topics.length && <EmptyState compact icon={Sparkles} title="">No skills yet. Add what {fn} knows well, or doesn't.</EmptyState>}
              <AddTopic topics={topics} onAdd={(name, level, note) => act(async () => {
                const t = await api.topicByName(name);
                await api.setPersonTopic(id, t.id, level, note);
              })()} />
            </Card>

            <Card title="Units" icon={Users} count={d.memberships.filter((m) => !m.until).length}>
              <div className="row wrap" style={{ gap: 6 }}>
                {d.memberships.filter((m) => !m.until).map((m) => (
                  <Chip key={m.org_unit.id} kind={m.org_unit.kind} label={unitLabel(m.org_unit)} editable
                    badge={m.kind !== "employee" ? MEMBERSHIP_KIND_LABELS[m.kind] : null}
                    title={`Edit role, type and dates in ${m.org_unit.name}`}
                    sub={[m.role, m.since && `since ${monthYear(m.since)}`].filter(Boolean).join(" · ")}
                    onClick={() => setEditingMembership({ type: "team", id: m.org_unit.id, name: m.org_unit.name, role: m.role ?? "", kind: m.kind, since: m.since ?? "", until: "" })}
                    removeLabel={`${fn} left ${m.org_unit.name}…`}
                    onRemove={() => setLeaving({ type: "team", id: m.org_unit.id, name: m.org_unit.name })} />
                ))}
              </div>
              {!d.memberships.some((m) => !m.until) && <EmptyState compact icon={Users} title="">Not in any unit right now. Add one below; their role in it shows under their name.</EmptyState>}
              <History items={d.memberships.filter((m) => m.until).map((m) => ({ id: m.org_unit.id, kind: m.org_unit.kind, name: m.org_unit.name, role: m.role, until: m.until! }))}
                onEdit={(uid) => { const m = d.memberships.find((x) => x.org_unit.id === uid && x.until)!; setEditingMembership({ type: "team", id: uid, name: m.org_unit.name, role: m.role ?? "", kind: m.kind, since: m.since ?? "", until: m.until ?? "" }); }}
                onRemove={(id, name) => confirm({ title: `Remove ${name} from ${fn}'s history?`, body: `Use this only if ${fn} was never in ${name}.`, confirm: "Remove", danger: true })
                  .then((ok) => { if (ok) act(() => api.removeMembership(p.id, id))(); })} />
              <AddPair withKind
                options={unitOptions(units, (u) => !d.memberships.some((m) => m.org_unit.id === u.id && !m.until))}
                empty={<>Create units under <Button variant="link" onClick={() => go({ view: "org" })}>Units & projects</Button> first.</>}
                onAdd={(unitId, role, kind) => act(() => api.addMembership(id, unitId, role || null, kind ?? null))()}
              />
            </Card>

            <Card title="Projects" icon={FolderKanban} count={d.projects.filter((r) => !r.until).length}>
              <div className="row wrap" style={{ gap: 6 }}>
                {d.projects.filter((r) => !r.until).map((r) => (
                  <Chip key={r.project.id} kind="project" label={r.project.name} editable
                    title={`Edit role and dates on ${r.project.name}`}
                    onClick={() => setEditingMembership({ type: "project", id: r.project.id, name: r.project.name, role: r.role ?? "", since: r.since ?? "", until: "" })}
                    sub={[r.role, r.since && `since ${monthYear(r.since)}`].filter(Boolean).join(" · ")}
                    removeLabel={`${fn} left ${r.project.name}…`}
                    onRemove={() => setLeaving({ type: "project", id: r.project.id, name: r.project.name })} />
                ))}
              </div>
              {!d.projects.some((r) => !r.until) && <EmptyState compact icon={FolderKanban} title="">Not on any project right now.</EmptyState>}
              <History items={d.projects.filter((r) => r.until).map((r) => ({ id: r.project.id, kind: "project" as const, name: r.project.name, role: r.role, until: r.until! }))}
                onEdit={(pid) => { const r = d.projects.find((x) => x.project.id === pid && x.until)!; setEditingMembership({ type: "project", id: pid, name: r.project.name, role: r.role ?? "", since: r.since ?? "", until: r.until ?? "" }); }}
                onRemove={(pid, name) => confirm({ title: `Remove ${name} from ${fn}'s history?`, body: `Use this only if ${fn} never worked on ${name}.`, confirm: "Remove", danger: true })
                  .then((ok) => { if (ok) act(() => api.removeProjectMember(pid, p.id))(); })} />
              <AddPair
                options={sortBy(projects.filter((x) => !d.projects.some((r) => r.project.id === x.id && !r.until)).map((x) => ({ id: x.id, label: x.name })), (o) => o.label)}
                empty={<>Create projects under <Button variant="link" onClick={() => go({ view: "org" })}>Units & projects</Button> first.</>}
                onAdd={(pid, role) => act(() => api.addProjectMember(pid, id, role || null))()}
              />
            </Card>
          </div>
        )}

        {tab === "relationships" && (
          <div className="grid-2">
            <Card title={`Who ${fn} knows`} icon={Users} count={d.relationships.length}>
              <ul className="list plain-rows">
                {d.relationships.map((r) => (
                  <li key={r.id}>
                    <PersonCell person={r.b} thumbs={thumbs} onOpen={openPerson} sub={[r.kind, r.notes].filter(Boolean).join(" · ")} />
                    <ScalePill value={r.sentiment} />
                    <span className="actions">
                      <IconButton size="sm" icon={Pencil} label={`Edit relationship with ${r.b.name}`} onClick={() => setEditRel(r)} />
                      <IconButton size="sm" danger icon={Trash2} label="Remove relationship" onClick={act(() => api.deleteRelationship(r.id))} />
                    </span>
                  </li>
                ))}
              </ul>
              {!d.relationships.length && <EmptyState compact icon={Users} title="">Record who {fn} knows and how they get along.</EmptyState>}
              <AddRelationship key={editRel?.id ?? "new"} initial={editRel}
                others={sortBy(others.map((o) => ({ id: o.id, name: o.name })), (o) => o.name)}
                onCancel={() => setEditRel(null)}
                onAdd={(other, kind, sentiment, notes) =>
                  act(async () => { await api.upsertRelationship({ a_id: id, b_id: other, kind, sentiment, notes }); setEditRel(null); })()} />
            </Card>

            <div className="col" style={{ gap: 16 }}>
              {!p.is_me && (
                <Card title="Friendly intro path" icon={RouteIcon}>
                  {!me && <p className="small muted">Mark yourself as “me” to see how you can reach {fn}.</p>}
                  {me && path === undefined && <p className="small muted">Looking…</p>}
                  {me && path === null && <p className="small muted">No friendly path from you to {fn} yet. Paths go through people who know each other and get along (acquainted or better) and through people who share or shared a team.</p>}
                  {path && <PersonPath path={path} thumbs={thumbs} onOpen={openPerson} />}
                </Card>
              )}
              {(() => {
                // Teammates are shown by the units already; former ones are easy to forget.
                const known = new Set(d.relationships.map((r) => r.b.id));
                const former = colleagues.filter((c) => !c.current && !known.has(c.person.id));
                return (
                  <Card title="Former colleagues" icon={HistoryIcon} count={former.length}>
                    {former.length
                      ? <ul className="list plain-rows" aria-label="Former colleagues">{former.map((c) => (
                          <li key={c.person.id}><PersonCell person={c.person} thumbs={thumbs} onOpen={openPerson}
                            sub={`Worked together in ${c.unit}${c.until ? ` until ${monthYear(c.until)}` : ""}`} /></li>
                        ))}</ul>
                      : <p className="small muted">People {fn} shared a team with in the past show here, from the dates on their units. They count as knowing each other for intro paths unless you record otherwise.</p>}
                  </Card>
                );
              })()}
            </div>
          </div>
        )}

        {tab === "personal" && <PersonalTab personId={id} firstName={fn} personal={d.personal} onSaved={() => { load(); }} />}
        {tab === "history" && <HistoryTab personId={id} firstName={fn} version={d} />}
        {tab === "log" && (
          <Card title="Log" icon={MessageSquareText} count={d.interactions.length}>
            <AddInteraction onAdd={(date, kind, summary) => act(() => api.addInteraction({ person_id: id, date, kind, summary }))()} />
            {!d.interactions.length && <EmptyState compact icon={MessageSquareText} title="">Log 1:1s, meetings and anything you want to remember about {fn}.</EmptyState>}
            <ul className="timeline">
              {d.interactions.map((i) => (
                <li key={i.id} className="row" style={{ alignItems: "flex-start" }}>
                  <div className="grow">
                    <div className="row" style={{ gap: 8 }}><span className="when">{i.date}</span>{i.kind && <span className="badge accent">{i.kind}</span>}</div>
                    <div className="what">{i.summary}</div>
                  </div>
                  <IconButton size="sm" danger icon={Trash2} label="Delete entry" onClick={act(() => api.deleteInteraction(i.id))} />
                </li>
              ))}
            </ul>
          </Card>
        )}
      </div>

      {editingMembership && (
        <MembershipDialog person={fn} initial={editingMembership} onClose={() => setEditingMembership(null)}
          onSave={async (v) => {
            const ok = await run(() => editingMembership.type === "team"
              ? api.addMembership(id, editingMembership.id, v.role.trim() || null, v.kind ?? null)
                .then(() => api.setMembershipPeriod(id, editingMembership.id, v.since.trim() || null, v.until.trim() || null))
              : api.addProjectMember(editingMembership.id, id, v.role.trim() || null)
                .then(() => api.setProjectMemberPeriod(editingMembership.id, id, v.since.trim() || null, v.until.trim() || null)),
              "Saved");
            if (ok) { setEditingMembership(null); await load(); }
          }} />
      )}

      {leaving && (
        <LeaveDialog
          person={fn} what={leaving}
          teams={leaving.type === "team" ? unitOptions(units, (u) => u.id !== leaving.id && !d.memberships.some((m) => m.org_unit.id === u.id && !m.until)) : []}
          onClose={() => setLeaving(null)}
          onLeave={async (date, moveTo, role) => {
            const ok = await run(() => leaving.type === "project"
              ? api.endProjectMembership(leaving.id, id, date)
              : moveTo ? api.moveMembership(id, leaving.id, moveTo, date, role || null) : api.endMembership(id, leaving.id, date),
              `${fn}'s history is updated`);
            if (ok) { setLeaving(null); await load(); }
          }}
          onRemove={async () => {
            const ok = await run(() => leaving.type === "project" ? api.removeProjectMember(leaving.id, id) : api.removeMembership(id, leaving.id));
            if (ok) { setLeaving(null); await load(); }
          }}
        />
      )}

      {editing && (
        <EditPersonDialog initial={{ ...p, title: undefined }} onClose={() => setEditing(false)} onSave={async ({ title: _role, ...input }) => {
          // Roles live on unit memberships (Units card), not on the person.
          if (await run(() => api.updatePerson(id, input), "Saved")) {
            setEditing(false);
            await load();
            await reloadPeople();
          }
        }} />
      )}
    </div>
  );
}

function PersonCell({ person, thumbs, onOpen, sub }: { person: PersonRef; thumbs: Record<string, string>; onOpen: (id: number) => void; sub?: string }) {
  return (
    <button type="button" className="row grow" style={{ border: "none", background: "none", padding: 0, textAlign: "left", gap: 10 }} onClick={() => onOpen(person.id)}>
      <Avatar id={person.id} name={person.name} src={thumbs[person.id]} size={30} />
      <span className="grow">
        <span className="small" style={{ fontWeight: 550, display: "block" }}>{person.name}</span>
        {sub && <span className="xs muted truncate" style={{ display: "block" }}>{sub}</span>}
      </span>
    </button>
  );
}

function PhotoDrop({ src, id, name, me, onFile }: { src: string | null; id: number; name: string; me: boolean; onFile: (f: File) => void }) {
  const input = useRef<HTMLInputElement>(null);
  const [drag, setDrag] = useState(false);
  return (
    <div
      className={`photo-drop ${drag ? "drag" : ""}`}
      role="button" tabIndex={0} aria-label="Change photo" title={`Click, drop an image or press ${PASTE_KEYS} to change the photo`}
      onClick={() => input.current?.click()}
      onKeyDown={(e) => e.key === "Enter" && input.current?.click()}
      onDragOver={(e) => { e.preventDefault(); setDrag(true); }}
      onDragLeave={() => setDrag(false)}
      onDrop={(e) => { e.preventDefault(); setDrag(false); const f = e.dataTransfer.files[0]; if (f) onFile(f); }}
    >
      <Avatar id={id} name={name} src={src} size={96} me={me} />
      <span className="overlay"><Camera size={22} aria-hidden /></span>
      <input ref={input} type="file" accept="image/*" hidden onChange={(e) => { const f = e.target.files?.[0]; if (f) onFile(f); e.target.value = ""; }} />
    </div>
  );
}

function EditPersonDialog({ initial, onClose, onSave }: { initial: PersonInput; onClose: () => void; onSave: (p: PersonInput) => void }) {
  const [f, setF] = useState<PersonInput>({ ...initial });
  const field = (k: keyof PersonInput, label: string, type = "text") => (
    <Field label={label}><input className="input" type={type} value={(f[k] as string) ?? ""} onChange={(e) => setF({ ...f, [k]: e.target.value })} /></Field>
  );
  return (
    <Dialog wide title={`Edit ${initial.name}`} onClose={onClose}
      footer={<><Button onClick={onClose}>Cancel</Button><Button variant="primary" type="submit" form="edit-person" disabled={!f.name.trim()}>Save</Button></>}>
      <form id="edit-person" className="form-grid" onSubmit={(e) => { e.preventDefault(); onSave(f); }}>
        <div className="span2">{field("name", "Name")}</div>
        {field("email", "Email", "email")}
        {field("phone", "Phone", "tel")}
        <div className="span2">{field("location", "Location")}</div>
        <Field label="Notes" hint="What they're like, what they're good or bad at, things worth bringing up." className="span2">
          <textarea className="textarea" rows={7} value={f.notes ?? ""} onChange={(e) => setF({ ...f, notes: e.target.value })} />
        </Field>
      </form>
    </Dialog>
  );
}

const KIND_HINT: Record<MembershipKind, string> = {
  employee: "Employed here",
  external: "Works here, employed elsewhere",
  contractor: "Freelance or contracted",
};

/** "Payments" or, with several companies, "Payments · X Corp" so same-named teams stay distinct. */
function unitLabel(u: OrgUnit) {
  return u.alias ? `${u.name} (${u.alias})` : u.name;
}


function AddPair({ options, empty, onAdd, withKind }: {
  options: { id: number; label: string }[]; empty: React.ReactNode;
  onAdd: (id: number, role: string, kind?: MembershipKind) => void; withKind?: boolean;
}) {
  const [sel, setSel] = useState(0);
  const [role, setRole] = useState("");
  const [kind, setKind] = useState<MembershipKind>("employee");
  if (!options.length) return <p className="xs faint" style={{ marginTop: 12 }}>{empty}</p>;
  return (
    <form className="add-row" onSubmit={(e) => { e.preventDefault(); if (sel) { onAdd(sel, role, withKind ? kind : undefined); setSel(0); setRole(""); setKind("employee"); } }}>
      <select className="select" value={sel} onChange={(e) => setSel(Number(e.target.value))} aria-label="Choose">
        <option value={0}>Add to…</option>
        {options.map((o) => <option key={o.id} value={o.id}>{o.label}</option>)}
      </select>
      {withKind && (
        <select className="select" value={kind} onChange={(e) => setKind(e.target.value as MembershipKind)} aria-label="As" style={{ maxWidth: 130 }} title="Employee: employed here. External / contractor: works here while employed elsewhere.">
          {(["employee", "external", "contractor"] as MembershipKind[]).map((k) => <option key={k} value={k}>{MEMBERSHIP_KIND_LABELS[k]}</option>)}
        </select>
      )}
      <RoleInput placeholder="Role there (optional)" value={role} onChange={setRole} />
      <Button type="submit" disabled={!sel}>Add</Button>
    </form>
  );
}

function AddTopic({ topics, onAdd }: { topics: Topic[]; onAdd: (name: string, level: number, note: string) => void }) {
  const [name, setName] = useState("");
  const [level, setLevel] = useState(1);
  const [note, setNote] = useState("");
  return (
    <form className="add-row" onSubmit={(e) => { e.preventDefault(); if (name.trim()) { onAdd(name, level, note); setName(""); setNote(""); } }}>
      <input className="input" list="topic-names" placeholder="Topic (new or existing)" value={name} onChange={(e) => setName(e.target.value)} />
      <datalist id="topic-names">{topics.map((t) => <option key={t.id} value={t.name} />)}</datalist>
      <ScaleSelect kind="level" value={level} onChange={setLevel} />
      <input className="input" placeholder="Note (optional)" value={note} onChange={(e) => setNote(e.target.value)} />
      <Button type="submit" disabled={!name.trim()}>Add</Button>
    </form>
  );
}

const REL_KINDS = ["colleague", "manager", "report", "mentor", "friend", "former colleague", "knows"];

function AddRelationship({ others, onAdd, initial, onCancel }: {
  others: PersonRef[]; onAdd: (to: number, kind: string, sentiment: number, notes: string) => void;
  initial?: Relationship | null; onCancel?: () => void;
}) {
  const [to, setTo] = useState(initial?.b.id ?? 0);
  const [kind, setKind] = useState(initial?.kind ?? "colleague");
  const [sentiment, setSentiment] = useState(initial?.sentiment ?? 1);
  const [notes, setNotes] = useState(initial?.notes ?? "");
  if (!others.length) return <p className="xs faint" style={{ marginTop: 12 }}>Add more people to record relationships.</p>;
  return (
    <form className="add-row" onSubmit={(e) => { e.preventDefault(); if (to && kind.trim()) { onAdd(to, kind, sentiment, notes); setNotes(""); setTo(0); } }}>
      <select className="select" value={to} onChange={(e) => setTo(Number(e.target.value))} aria-label="Person" disabled={!!initial}>
        <option value={0}>Person…</option>
        {others.map((o) => <option key={o.id} value={o.id}>{o.name}</option>)}
      </select>
      <input className="input" list="rel-kinds" placeholder="Kind" value={kind} onChange={(e) => setKind(e.target.value)} style={{ maxWidth: 150 }} />
      <datalist id="rel-kinds">{REL_KINDS.map((k) => <option key={k} value={k} />)}</datalist>
      <ScaleSelect kind="sentiment" value={sentiment} onChange={setSentiment} />
      <input className="input" placeholder="Note (optional)" value={notes} onChange={(e) => setNotes(e.target.value)} />
      <Button type="submit" variant={initial ? "primary" : "secondary"} disabled={!to || !kind.trim()}>Save</Button>
      {initial && <Button type="button" variant="ghost" onClick={onCancel}>Cancel</Button>}
    </form>
  );
}

function AddInteraction({ onAdd }: { onAdd: (date: string, kind: string, summary: string) => void }) {
  const [date, setDate] = useState(today());
  const [kind, setKind] = useState("");
  const [summary, setSummary] = useState("");
  return (
    <form className="add-row" style={{ marginTop: 0 }} onSubmit={(e) => { e.preventDefault(); if (summary.trim()) { onAdd(date, kind, summary); setSummary(""); } }}>
      <input className="input" type="date" value={date} onChange={(e) => setDate(e.target.value)} style={{ maxWidth: 160 }} aria-label="Date" />
      <input className="input" list="log-kinds" placeholder="Kind (1:1, meeting…)" value={kind} onChange={(e) => setKind(e.target.value)} style={{ maxWidth: 180 }} />
      <datalist id="log-kinds">{["1:1", "meeting", "chat", "email", "lunch", "review"].map((k) => <option key={k} value={k} />)}</datalist>
      <input className="input" placeholder="What happened?" value={summary} onChange={(e) => setSummary(e.target.value)} style={{ flex: 3 }} />
      <Button type="submit" variant="primary" disabled={!summary.trim()}>Log</Button>
    </form>
  );
}

function History({ items, onRemove, onEdit }: {
  items: { id: number; kind: OrgUnit["kind"] | "project"; name: string; role: string | null; until: string }[];
  onRemove: (id: number, name: string) => void; onEdit: (id: number) => void;
}) {
  if (!items.length) return null;
  return (
    <div style={{ marginTop: 12 }}>
      <div className="overline" style={{ marginBottom: 6 }}>Before</div>
      <div className="row wrap" style={{ gap: 6 }}>
        {items.map((h) => (
          <Chip key={h.id} past editable kind={h.kind} label={h.name} sub={[h.role, `until ${monthYear(h.until)}`].filter(Boolean).join(" · ")}
            title={`Edit role and dates in ${h.name}`} onClick={() => onEdit(h.id)}
            removeLabel={`Remove ${h.name} from history`} onRemove={() => onRemove(h.id, h.name)} />
        ))}
      </div>
    </div>
  );
}

function LeaveDialog({ person, what, teams, onClose, onLeave, onRemove }: {
  person: string; what: { type: "team" | "project"; name: string }; teams: { id: number; label: string }[];
  onClose: () => void; onLeave: (date: string, moveTo: number, role: string) => void; onRemove: () => void;
}) {
  const [date, setDate] = useState(today());
  const [moveTo, setMoveTo] = useState(0);
  const [role, setRole] = useState("");
  return (
    <Dialog title={`${person} left ${what.name}`} onClose={onClose}
      footer={<>
        <Button variant="danger" onClick={onRemove} style={{ marginRight: "auto" }}>Remove completely</Button>
        <Button onClick={onClose}>Cancel</Button>
        <Button variant="primary" type="submit" form="leave" disabled={!date}>{moveTo ? "Move" : "Mark as left"}</Button>
      </>}>
      <p>{person} keeps {what.name} as history: Rapport still suggests them for it, just a little lower than current members. Use “Remove completely” only for a mistake.</p>
      <form id="leave" className="col" style={{ gap: 12 }} onSubmit={(e) => { e.preventDefault(); if (date) onLeave(date, moveTo, role); }}>
        <Field label="Left on"><input className="input" type="date" value={date} onChange={(e) => setDate(e.target.value)} /></Field>
        {what.type === "team" && !!teams.length && (
          <div className="form-grid">
            <Field label="Moved to" hint="Optional">
              <select className="select" value={moveTo} onChange={(e) => setMoveTo(Number(e.target.value))}>
                <option value={0}>No other unit</option>
                {teams.map((u) => <option key={u.id} value={u.id}>{u.label}</option>)}
              </select>
            </Field>
            <Field label="New role" hint="Optional"><RoleInput value={role} disabled={!moveTo} onChange={setRole} /></Field>
          </div>
        )}
      </form>
    </Dialog>
  );
}

type EditingMembership = {
  type: "team" | "project"; id: number; name: string; role: string; kind?: MembershipKind; since: string; until: string;
};

const MONTH_HINT = "YYYY-MM, e.g. 2024-03";

/** Edits one unit membership or project role: role, type (units only) and the period. */
function MembershipDialog({ person, initial, onClose, onSave }: {
  person: string; initial: EditingMembership; onClose: () => void; onSave: (v: EditingMembership) => void;
}) {
  const [v, setV] = useState(initial);
  const set = <K extends keyof EditingMembership>(k: K, x: EditingMembership[K]) => setV((o) => ({ ...o, [k]: x }));
  const unit = initial.type === "team";
  return (
    <Dialog title={`${person} in ${initial.name}`} onClose={onClose} footer={<>
      <Button variant="ghost" onClick={onClose}>Cancel</Button>
      <Button variant="primary" type="submit" form="membership">Save</Button>
    </>}>
      <form id="membership" className="col" style={{ gap: 12 }} onSubmit={(e) => { e.preventDefault(); onSave(v); }}>
        <Field label="Role there" hint={unit ? "Their role in their home unit shows under their name" : "Optional"}>
          <RoleInput autoFocus value={v.role} placeholder={unit ? "e.g. Tech lead" : "e.g. Reviewer"} onChange={(x) => set("role", x)} />
        </Field>
        {unit && (
          <Field label="Belongs as">
            <div className="kind-choice" role="radiogroup" aria-label="Belongs as">
              {(["employee", "external", "contractor"] as MembershipKind[]).map((k) => (
                <button key={k} type="button" role="radio" aria-checked={v.kind === k} className="kind-option" onClick={() => set("kind", k)}>
                  <span className="label">{MEMBERSHIP_KIND_LABELS[k]}</span>
                  <span className="hint">{KIND_HINT[k]}</span>
                </button>
              ))}
            </div>
          </Field>
        )}
        <div className="form-grid">
          <Field label="Joined" hint="Optional">
            <input className="input" value={v.since} placeholder={MONTH_HINT} onChange={(e) => set("since", e.target.value)} />
          </Field>
          <Field label="Left" hint={initial.until ? "Clear it if they're back" : "Leave empty while they're still there"}>
            <input className="input" value={v.until} placeholder={MONTH_HINT} onChange={(e) => set("until", e.target.value)} />
          </Field>
        </div>
      </form>
    </Dialog>
  );
}
