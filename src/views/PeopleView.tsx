import { useEffect, useMemo, useState } from "react";
import { BriefcaseBusiness, Search, UserPlus, Users, X } from "lucide-react";
import { api } from "../api";
import type { MembershipKind, OrgUnit, PersonInput, RoleHolder } from "../types";
import { MEMBERSHIP_KIND_LABELS } from "../types";
import { useSettings, useVault } from "../context";
import { Avatar, Button, EmptyState, Field, IconButton } from "../components/ui";
import { Dialog } from "../components/Dialog";
import PersonDetailView from "./PersonDetailView";
import { unitOptions } from "../sorting";
import { RoleInput, useInterests, useRoles } from "../components/RoleInput";
import ComingUp from "./person/ComingUp";

export default function PeopleView() {
  const { people, thumbs, route, go, reloadPeople, run } = useVault();
  const [filter, setFilter] = useState("");
  const [adding, setAdding] = useState(false);
  const { settings } = useSettings();
  const avSize = settings.density === "compact" ? 26 : 32;
  const selected = route.personId && route.personId > 0 ? route.personId : null;

  // Role filter: "all Scrum masters", optionally within a unit and its sub-units.
  const roles = useRoles();
  const interests = useInterests();
  const [interest, setInterest] = useState(route.interest ?? "");
  const [fans, setFans] = useState<Set<number> | null>(null);
  useEffect(() => { if (route.interest) { setInterest(route.interest); setRole(""); } }, [route.interest]);
  useEffect(() => {
    if (!interest) { setFans(null); return; }
    let live = true;
    api.peopleWithInterest(interest).then((ps) => { if (live) setFans(new Set(ps.map((p) => p.id))); }).catch(() => {});
    return () => { live = false; };
  }, [interest, people]);
  const [role, setRole] = useState(route.role ?? "");
  const [roleUnit, setRoleUnit] = useState(route.roleUnit ?? 0);
  const [units, setUnits] = useState<OrgUnit[]>([]);
  const [holders, setHolders] = useState<RoleHolder[] | null>(null);
  useEffect(() => { if (route.role) { setRole(route.role); setRoleUnit(route.roleUnit ?? 0); setInterest(""); } }, [route.role, route.roleUnit]);
  useEffect(() => { if (role) api.listOrgUnits().then(setUnits).catch(() => {}); }, [role]);
  useEffect(() => {
    if (!role) { setHolders(null); return; }
    let live = true;
    api.peopleWithRole(role, roleUnit || null).then((h) => { if (live) setHolders(h); }).catch(() => {});
    return () => { live = false; };
  }, [role, roleUnit, people]);
  // Where each listed person has the role, e.g. "Scrum master · Payments".
  const roleWhere = useMemo(() => {
    const m = new Map<number, string>();
    for (const h of holders ?? []) m.set(h.person.id, m.has(h.person.id) ? `${m.get(h.person.id)}, ${h.unit.name}` : `${h.role} · ${h.unit.name}`);
    return m;
  }, [holders]);

  // The command palette's "Add a person" arrives as personId -1.
  useEffect(() => {
    if (route.personId === -1) { setAdding(true); go({ view: "people", personId: null }); }
  }, [route.personId, go]);

  const shown = useMemo(() => {
    const f = filter.trim().toLowerCase();
    const base = holders ? people.filter((p) => roleWhere.has(p.id)) : fans ? people.filter((p) => fans.has(p.id)) : people;
    return f ? base.filter((p) => `${p.name} ${p.title ?? ""}`.toLowerCase().includes(f)) : base;
  }, [people, filter, holders, roleWhere, fans]);
  const filtering = !!(holders || fans);
  const clearFilter = () => { setRole(""); setRoleUnit(0); setInterest(""); };

  const select = (id: number | null) => go({ view: "people", personId: id });

  return (
    <div className="people">
      <aside className="people-list" aria-label="People">
        <div className="tools">
          <div className="input-icon grow">
            <Search size={15} aria-hidden />
            <input className="input" placeholder="Filter people" value={filter} onChange={(e) => setFilter(e.target.value)} aria-label="Filter people" />
          </div>
          <IconButton icon={UserPlus} label="Add person" onClick={() => setAdding(true)} style={{ width: "var(--control-h)", height: "var(--control-h)" }} />
          <div className="role-filter">
            <BriefcaseBusiness size={14} aria-hidden className="faint" />
            <select className="select" value={role ? `r:${role}` : interest ? `i:${interest}` : ""} aria-label="Filter by role or interest"
              onChange={(e) => {
                const v = e.target.value;
                setRole(v.startsWith("r:") ? v.slice(2) : ""); setInterest(v.startsWith("i:") ? v.slice(2) : "");
                if (!v.startsWith("r:")) setRoleUnit(0);
              }}>
              <option value="">Any role or interest</option>
              {!!roles.length && <optgroup label="Roles">{roles.map((r) => <option key={r.name} value={`r:${r.name}`}>{r.name} · {r.people}</option>)}</optgroup>}
              {!!interests.length && <optgroup label="Interests">{interests.map((r) => <option key={r.name} value={`i:${r.name}`}>{r.name} · {r.people}</option>)}</optgroup>}
            </select>
            {interest && <IconButton size="sm" icon={X} label="Clear filter" onClick={clearFilter} />}
            {role && (
              <>
                <select className="select" value={roleUnit} onChange={(e) => setRoleUnit(Number(e.target.value))} aria-label="In unit">
                  <option value={0}>Anywhere</option>
                  {unitOptions(units).map((u) => <option key={u.id} value={u.id}>in {u.label}</option>)}
                </select>
                <IconButton size="sm" icon={X} label="Clear filter" onClick={clearFilter} />
              </>
            )}
          </div>
        </div>
        <ul className="list">
          {shown.map((p) => (
            <li key={p.id} className={`list-row ${p.id === selected ? "active" : ""}`} onClick={() => select(p.id)}
              tabIndex={0} onKeyDown={(e) => e.key === "Enter" && select(p.id)} aria-current={p.id === selected}>
              <Avatar id={p.id} name={p.name} src={thumbs[p.id]} size={avSize} me={p.is_me} />
              <div className="grow">
                <div className="title truncate">{p.name} {p.is_me && <span className="badge me">me</span>}</div>
                {(roleWhere.get(p.id) ?? p.title) && <div className="subtitle truncate">{roleWhere.get(p.id) ?? p.title}</div>}
              </div>
            </li>
          ))}
          {!people.length && (
            <EmptyState icon={Users} title="No people yet">Start with yourself, then add the people you work with.</EmptyState>
          )}
          {!!people.length && !shown.length && <li className="empty compact small" style={{ padding: 12 }}>{filtering && !filter ? (interest ? `Nobody is into ${interest} yet.` : `Nobody is ${role} there right now.`) : `Nobody matches “${filter}”.`}</li>}
        </ul>
        <div className="foot">{filtering ? `${shown.length} of ${people.length}` : people.length} {people.length === 1 ? "person" : "people"}</div>
      </aside>
      <section className="people-detail">
        {selected ? (
          <PersonDetailView key={selected} id={selected} onDeleted={() => { select(null); reloadPeople(); }} />
        ) : (
          <div className="people-home">
            <EmptyState icon={Users} title={people.length ? "Pick someone" : "Map the people you work with"}
              action={<Button variant="primary" icon={UserPlus} onClick={() => setAdding(true)}>Add person</Button>}>
              {people.length
                ? "Choose a person on the left to see their units, skills and relationships."
                : "Tip: add yourself first and mark “This is me”, so Rapport can find friendly intro paths."}
            </EmptyState>
            {!!people.length && <ComingUp onOpen={(id) => select(id)} />}
          </div>
        )}
      </section>
      {adding && (
        <NewPersonDialog
          first={!people.length}
          onClose={() => setAdding(false)}
          onCreate={async (input, isMe, unit) => {
            let id = 0;
            const ok = await run(async () => {
              id = (await api.createPerson(input)).id;
              if (isMe) await api.setMe(id);
              if (unit) await api.addMembership(id, unit.id, unit.role.trim() || null, unit.kind);
            }, `Added ${input.name.trim()}`);
            if (ok) { setAdding(false); await reloadPeople(); select(id); }
          }}
        />
      )}
    </div>
  );
}

type NewUnit = { id: number; role: string; kind: MembershipKind };

function NewPersonDialog({ first, onClose, onCreate }: { first: boolean; onClose: () => void; onCreate: (p: PersonInput, isMe: boolean, unit: NewUnit | null) => void }) {
  const [f, setF] = useState<PersonInput>({ name: "" });
  const [isMe, setIsMe] = useState(first);
  const [units, setUnits] = useState<OrgUnit[]>([]);
  const [unit, setUnit] = useState<NewUnit>({ id: 0, role: "", kind: "employee" });
  useEffect(() => { api.listOrgUnits().then(setUnits).catch(() => {}); }, []);
  return (
    <Dialog title="Add person" onClose={onClose}
      footer={<><Button onClick={onClose}>Cancel</Button><Button variant="primary" type="submit" form="new-person" disabled={!f.name.trim()}>Add person</Button></>}>
      <form id="new-person" className="col" style={{ gap: 12 }} onSubmit={(e) => { e.preventDefault(); if (f.name.trim()) onCreate(f, isMe, unit.id ? unit : null); }}>
        <Field label="Name"><input className="input" autoFocus value={f.name} onChange={(e) => setF({ ...f, name: e.target.value })} /></Field>
        {!!units.length && (
          <>
            <Field label="Unit" hint="Optional. You can add more units later.">
              <select className="select" value={unit.id} onChange={(e) => setUnit({ ...unit, id: Number(e.target.value) })}>
                <option value={0}>None for now</option>
                {unitOptions(units).map((u) => <option key={u.id} value={u.id}>{u.label}</option>)}
              </select>
            </Field>
            {!!unit.id && (
              <div className="grid-2" style={{ gap: 12, gridTemplateColumns: "2fr 1fr" }}>
                <Field label="Role there" hint="Optional"><RoleInput placeholder="e.g. Tech lead" value={unit.role} onChange={(role) => setUnit({ ...unit, role })} /></Field>
                <Field label="As">
                  <select className="select" value={unit.kind} onChange={(e) => setUnit({ ...unit, kind: e.target.value as MembershipKind })}>
                    {(["employee", "external", "contractor"] as MembershipKind[]).map((k) => <option key={k} value={k}>{MEMBERSHIP_KIND_LABELS[k]}</option>)}
                  </select>
                </Field>
              </div>
            )}
          </>
        )}
        <label className="row small" style={{ cursor: "pointer" }}>
          <input type="checkbox" checked={isMe} onChange={(e) => setIsMe(e.target.checked)} /> This is me
        </label>
      </form>
    </Dialog>
  );
}
