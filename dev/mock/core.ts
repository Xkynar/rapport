// In-memory stand-in for the Tauri backend so the UI can run in a plain
// browser (npm run mock) for design work and screenshots. Sample data only.
/* eslint-disable @typescript-eslint/no-explicit-any */
let unlocked = new URLSearchParams(location.search).has("unlocked");
let exists = true;
let settings: any = { theme: "dark", accent: "pink", density: "comfortable", idle_minutes: 5, lock_on_hide: false, landscape_show_topics: true, landscape_show_relationships: true, ai_access: false };
try { const s = localStorage.getItem("mock-settings"); if (s) settings = JSON.parse(s); } catch { /* ignore */ }
const q = new URLSearchParams(location.search);
if (q.get("theme")) settings.theme = q.get("theme");
if (q.get("accent")) settings.accent = q.get("accent");

const now = "2026-12-11T10:00:00Z";
const P = (id: number, name: string, title: string | null, extra: any = {}) => ({ id, name, title, email: null, phone: null, location: null, notes: "", is_me: false, created_at: now, updated_at: now, has_photo: false, ...extra });
const people: any[] = [
  P(1, "Tomás Silva", "Engineering manager", { is_me: true, email: "tomas@acme.example", location: "Lisbon" }),
  P(2, "Ana Ribeiro", "Staff engineer, Payments", { email: "ana@acme.example", location: "Lisbon", notes: "Knows the payments stack better than anyone. Prefers written proposals over meetings.\nAsk her before touching the refunds service.\n\n- Training for the Porto marathon" }),
  P(3, "Mei Chen", "Product lead, Checkout"),
  P(4, "Jonas Berg", "Data scientist"),
  P(5, "Priya Nair", "Security architect"),
  P(6, "Leo Martins", "Designer, Platform"),
  P(7, "Sara Okafor", "Head of Data"),
  P(8, "Hugo Almeida", "Backend engineer"),
  P(9, "Rui Costa", "Cloud consultant"),
];
const U = (id: number, name: string, kind: string, parent_id: number | null, extra: any = {}) => ({ id, name, kind, parent_id, notes: "", alias: "", description: "", location: "", link: "", color: "", ...extra });
const units: any[] = [
  U(1, "Acme", "company", null, { location: "Lisbon" }),
  U(2, "Engineering", "department", 1),
  U(3, "Payments", "team", 2, { alias: "PAY", description: "Owns checkout, refunds and payouts", link: "#team-payments" }),
  U(4, "Platform", "team", 2),
  U(5, "Data", "department", 1),
  U(6, "Northwind Consulting", "company", null, { alias: "NWC", color: "#b9a6ff" }),
  U(7, "Cloud practice", "team", 6),
];
// [person, unit, role, since, until, kind]
const memberships: any[] = [[1, 2, "manager"], [2, 3, "lead"], [8, 3, null], [6, 4, null], [5, 4, null], [4, 5, null], [7, 5, "head"], [8, 4, null, "2023-02", "2026-03"],
  [9, 7, "consultant"], [9, 3, "cloud architect", "2026-06", null, "external"]];
const mkind = (m: any) => m[5] ?? "employee";
// ?big adds more companies, departments and teams, to see how the Landscape
// lays out a larger org (screenshots and e2e/layout.mjs).
if (q.has("big")) {
  let pid = 200;
  let uid = 200;
  const firsts = ["Alex", "Bea", "Carl", "Dina", "Eli", "Fay", "Gus", "Hana", "Ivo", "Jade", "Kai", "Lia", "Max", "Nora", "Otto", "Pia"];
  const lasts = ["Moreau", "Ito", "Novak", "Silva", "Brandt", "Okoye", "Lund", "Reyes"];
  const team = (name: string, parent: number, size: number) => {
    const id = uid++;
    units.push(U(id, name, "team", parent));
    for (let i = 0; i < size; i++) {
      const p = pid++;
      people.push(P(p, `${firsts[p % firsts.length]} ${lasts[(p * 7) % lasts.length]}`, null));
      memberships.push([p, id, i === 0 ? "lead" : null]);
    }
    return id;
  };
  const dept = (name: string, parent: number, teams: [string, number][]) => {
    const id = uid++;
    units.push(U(id, name, "department", parent));
    for (const [t, n] of teams) team(t, id, n);
    return id;
  };
  const company = (name: string) => { const id = uid++; units.push(U(id, name, "company", null)); return id; };
  team("Mobile", 2, 3);
  dept("Sales", 1, [["EMEA", 4], ["Americas", 3], ["APAC", 2]]);
  dept("People", 1, [["Recruiting", 2]]);
  const globex = company("Globex");
  dept("Research", globex, [["Vision", 3], ["Speech", 2], ["Robotics", 4]]);
  dept("Operations", globex, [["Logistics", 3], ["Facilities", 1]]);
  dept("Finance", globex, [["Controlling", 2]]);
  const initech = company("Initech");
  dept("Legal", initech, [["Contracts", 2], ["Compliance", 3]]);
  dept("IT", initech, [["Helpdesk", 2], ["Infrastructure", 3]]);
  team("Biotech", company("Umbrella Labs"), 5);
  const hooli = company("Hooli");
  team("Studio", hooli, 3);
  // Many one-person teams and long names: the boxes must still not overlap.
  dept("Platform Engineering", hooli, [["Build", 1], ["CI", 1], ["Edge", 1], ["Search", 1], ["Customer Identity and Access Management", 1]]);
  dept("Developer Experience and Internal Tooling Group", hooli, [["Docs", 1], ["SDKs", 2]]);
  units.push(U(uid++, "Strategy and Corporate Development Office", "department", hooli));
}
const projects: any[] = [{ id: 1, name: "Checkout", ongoing: true, unit_ids: [3], description: "The new one-page checkout" }, { id: 2, name: "Atlas migration", ongoing: false, unit_ids: [4, 5], description: "" }];
const pm: any[] = [[1, 2, "tech lead"], [1, 3, "PM"], [1, 1, "Product Owner"], [1, 6, null], [2, 8, null], [2, 5, null], [1, 4, null, null, "2026-01"]];
const topics: any[] = [{ id: 1, name: "Payments APIs" }, { id: 2, name: "Kubernetes" }, { id: 3, name: "Pricing" }, { id: 4, name: "GDPR" }];
const pt: any[] = [[2, 1, 2, "wrote most of it"], [2, 2, 1, ""], [2, 3, -1, ""], [8, 2, 2, ""], [3, 3, 2, ""], [4, 3, 1, ""], [5, 4, 2, ""], [7, 4, 1, ""]];
let rels: any[] = [[1, 1, 2, "manager", 2], [3, 2, 3, "colleague", 2], [4, 1, 4, "colleague", 0], [5, 2, 4, "colleague", -1], [6, 3, 7, "friend", 2], [7, 4, 7, "report", 1], [8, 6, 5, "colleague", -2], [9, 1, 6, "colleague", 1], [10, 8, 2, "colleague", 1], [11, 9, 2, "colleague", 1]];
const inter: any[] = [{ id: 1, person_id: 2, date: "2026-12-02", kind: "1:1", summary: "Talked about the refunds rewrite; she wants a design doc first." }, { id: 2, person_id: 2, date: "2026-11-18", kind: "meeting", summary: "Checkout kickoff." }];
let nextId = 100;
const positions: Record<string, Map<string, any>> = { units: new Map(), free: new Map() };
const thumbs: Record<number, string> = {};
const photos: Record<number, string> = {};

const KIND_ORDER: Record<string, number> = { team: 0, department: 1, company: 2 };
// Headline = role in the home unit, else the stored title (like the core).
const withHeadline = (p: any) => {
  const ms = memberships.filter((m) => m[0] === p.id && !m[4] && m[2])
    .sort((a, b) => (mkind(a) === "employee" ? 0 : 1) - (mkind(b) === "employee" ? 0 : 1) || KIND_ORDER[unit(a[1]).kind] - KIND_ORDER[unit(b[1]).kind]);
  return { ...p, title: ms[0]?.[2] ?? p.title };
};
const ref = (id: number) => ({ id, name: people.find((p) => p.id === id)!.name });
const unit = (id: number) => units.find((u) => u.id === id);
const rel = (r: any, me?: number) => { const [a, b] = me === r[2] ? [r[2], r[1]] : [r[1], r[2]]; return { id: r[0], a: ref(a), b: ref(b), kind: r[3], sentiment: r[4], notes: r[5] ?? "" }; };

function bfs(from: number, to: number) {
  const adj = new Map<number, number[]>();
  for (const r of rels) { if (r[4] < 0) continue; adj.set(r[1], [...(adj.get(r[1]) ?? []), r[2]]); adj.set(r[2], [...(adj.get(r[2]) ?? []), r[1]]); }
  const parent = new Map<number, number>([[from, from]]); const qq = [from];
  while (qq.length) { const c = qq.shift()!; for (const n of adj.get(c) ?? []) if (!parent.has(n)) { parent.set(n, c); qq.push(n); } }
  if (!parent.has(to)) return null;
  const path = [to]; while (path[0] !== from) path.unshift(parent.get(path[0])!);
  return path.map(ref);
}

// ---- Roles (see crates/rapport-core/src/roles.rs) ----
const fold = (s: string) => s.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase().trim().replace(/\s+/g, " ");
const canon = (role: string | null) => {
  const r = role?.trim().replace(/\s+/g, " ");
  if (!r) return null;
  return [...memberships, ...pm].map((m) => m[2]).find((x) => x && fold(x) === fold(r)) ?? r;
};
function listRoles() {
  const byKey = new Map<string, { name: string; people: Set<number> }>();
  for (const [person, role, until] of [...memberships.map((m) => [m[0], m[2], m[4]]), ...pm.map((m) => [m[1], m[2], m[4]])]) {
    if (!role) continue;
    const e = byKey.get(fold(role)) ?? { name: role, people: new Set<number>() };
    if (!until) e.people.add(person);
    byKey.set(fold(role), e);
  }
  return [...byKey.values()].map((e) => ({ name: e.name, people: e.people.size })).sort((a, b) => fold(a.name).localeCompare(fold(b.name)));
}
const inside = (id: number, root: number): boolean => id === root || (!!unit(id)?.parent_id && inside(unit(id).parent_id, root));

// ---- Personal details and history ----
const soon = (days: number) => { const d = new Date(); d.setDate(d.getDate() + days); return `${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`; };
const personal: Record<number, any> = {
  2: { family: [{ name: "Rui", relation: "partner", birth_year: null, birthday: null, notes: "" }, { name: "Mia", relation: "daughter", birth_year: 2019, birthday: soon(5), notes: "loves dinosaurs" }],
       dates: [{ label: "Birthday", date: `1988-${soon(12)}`, yearly: true }], interests: ["Cycling", "Jazz"] },
  8: { family: [], dates: [], interests: ["cycling"] },
};
const personalOf = (id: number) => personal[id] ?? { family: [], dates: [], interests: [] };
const allInterests = () => Object.values(personal).flatMap((p: any) => p.interests as string[]);
const roleChanges: any[] = [{ id: 900, person: 2, unit: 3, date: "2025-04-01", previous: "Backend engineer", role: "lead" }];

// ---- JSON export / import (a simplified version of crates/rapport-core/src/exchange.rs) ----
const unitPathOf = (u: any): string => { const p = u.parent_id ? unit(u.parent_id) : null; return p ? `${unitPathOf(p)} / ${u.name}` : u.name; };
function mockImport(json: string, overwrite: boolean, apply: boolean) {
  let doc: any;
  try { doc = JSON.parse(json); } catch (e) { throw `this isn't a Rapport JSON file: ${(e as Error).message}`; }
  if (doc.format && doc.format !== "rapport/1") throw `unsupported format "${doc.format}" (expected "rapport/1")`;
  const zero = () => ({ units: 0, projects: 0, people: 0, memberships: 0, project_members: 0, skills: 0, relationships: 0, log: 0 });
  const r: any = { added: zero(), updated: zero(), conflicts: [], warnings: [], overwrite, applied: apply };
  const planned = new Set<string>(); // unit paths a preview would add
  const walk = (list: any[], parent: number | null, path: string) => (list ?? []).forEach((ux: any) => {
    const full = path ? `${path} / ${ux.name.trim()}` : ux.name.trim();
    let u = parent === -1 ? null : units.find((x) => x.parent_id === parent && x.name.toLowerCase() === ux.name.trim().toLowerCase());
    if (!u) {
      r.added.units++;
      if (!apply) { planned.add(full.toLowerCase()); walk(ux.units, -1, full); return; }
      u = U(nextId++, ux.name.trim(), ux.kind ?? "team", parent, { alias: ux.short_name ?? "" }); units.push(u);
    }
    walk(ux.units, u.id, full);
  });
  walk(doc.units, null, "");
  for (const px of doc.people ?? []) {
    let p = people.find((x) => x.name.toLowerCase() === px.name.trim().toLowerCase());
    if (!p) { r.added.people++; if (apply) { p = P(nextId++, px.name.trim(), null, { email: px.email ?? null }); people.push(p); } }
    else if (px.email && p.email && px.email !== p.email) {
      r.conflicts.push({ subject: p.name, field: "email", current: p.email, incoming: px.email });
      if (overwrite) { r.updated.people++; if (apply) p.email = px.email; }
    } else if (px.email && !p.email) { r.updated.people++; if (apply) p.email = px.email; }
    for (const m of px.units ?? []) {
      const u = units.find((x) => unitPathOf(x).toLowerCase() === m.unit.toLowerCase() || x.name.toLowerCase() === m.unit.toLowerCase());
      if (!u) { if (planned.has(m.unit.toLowerCase())) r.added.memberships++; else r.warnings.push(`${px.name}: skipped unknown unit "${m.unit}"`); continue; }
      if (p && memberships.some((x) => x[0] === p.id && x[1] === u.id)) continue;
      r.added.memberships++;
      if (apply && p) memberships.push([p.id, u.id, m.role ?? null, m.since ?? null, m.until ?? null, m.type ?? "employee"]);
    }
  }
  return r;
}

const handlers: Record<string, (a: any) => any> = {
  list_roles: () => listRoles(),
  rename_role: ({ from, to }) => {
    const target = [...memberships, ...pm].map((m) => m[2]).find((x) => x && fold(x) === fold(to) && fold(x) !== fold(from)) ?? to.trim();
    for (const m of [...memberships, ...pm]) if (m[2] && fold(m[2]) === fold(from)) m[2] = target;
    return target;
  },
  people_with_role: ({ role, unit: root }) => memberships
    .filter((m) => !m[4] && m[2] && fold(m[2]) === fold(role) && (!root || inside(m[1], root)))
    .map((m) => ({ person: ref(m[0]), role: m[2], unit: unit(m[1]) }))
    .sort((a, b) => a.person.name.localeCompare(b.person.name)),
  export_to_downloads: () => "~/Downloads/rapport-2026-12-11.json",
  preview_import: ({ json, overwrite }) => mockImport(json, overwrite, false),
  apply_import: ({ json, overwrite }) => mockImport(json, overwrite, true),
  vault_status: () => ({ unlocked, exists, path: "~/Library/Application Support/app.rapport.desktop/rapport.vault", idle_minutes: settings.idle_minutes }),
  create_vault: () => { unlocked = true; exists = true; },
  unlock_vault: ({ password }) => { if (password === "wrong") throw "wrong master password, or the file is not a Rapport vault"; unlocked = true; },
  lock_vault: () => { unlocked = false; },
  touch: () => {}, change_password: () => {},
  get_settings: () => settings,
  ai_command: () => "/Applications/Rapport.app/Contents/MacOS/rapport",
  save_settings: ({ settings: s }) => { settings = s; try { localStorage.setItem("mock-settings", JSON.stringify(s)); } catch { /* ignore */ } },
  list_people: () => [...people].sort((a, b) => a.name.localeCompare(b.name)).map(withHeadline),
  get_me: () => { const me = people.find((p) => p.is_me); return me ? withHeadline(me) : null; },
  person_detail: ({ id }) => ({
    person: withHeadline(people.find((p) => p.id === id)),
    memberships: memberships.filter((m) => m[0] === id).map((m) => ({ org_unit: unit(m[1]), role: m[2], since: m[3] ?? null, until: m[4] ?? null, kind: mkind(m) })),
    projects: pm.filter((m) => m[1] === id).map((m) => ({ project: projects.find((p) => p.id === m[0]), role: m[2], since: m[3] ?? null, until: m[4] ?? null })),
    topics: pt.filter((t) => t[0] === id).map((t) => ({ topic: topics.find((x) => x.id === t[1]), level: t[2], note: t[3] })),
    relationships: rels.filter((r) => r[1] === id || r[2] === id).map((r) => rel(r, id)),
    interactions: inter.filter((i) => i.person_id === id),
    personal: personalOf(id),
  }),
  set_personal: ({ personId, personal: p }) => {
    const interests = [...new Set((p.interests as string[]).map((i) => i.trim()).filter(Boolean).map((i) => allInterests().find((x) => fold(x) === fold(i)) ?? i))];
    personal[personId] = { family: p.family.filter((f: any) => f.name.trim()), dates: p.dates, interests };
    return personalOf(personId);
  },
  list_interests: () => {
    const m = new Map<string, { name: string; people: number }>();
    for (const [, p] of Object.entries(personal)) for (const i of p.interests) { const e = m.get(fold(i)) ?? { name: i, people: 0 }; e.people++; m.set(fold(i), e); }
    return [...m.values()].sort((a, b) => fold(a.name).localeCompare(fold(b.name)));
  },
  people_with_interest: ({ interest }) => Object.entries(personal).filter(([, p]) => p.interests.some((i: string) => fold(i) === fold(interest))).map(([id]) => ref(Number(id))),
  rename_interest: ({ from, to }) => { for (const p of Object.values(personal)) p.interests = p.interests.map((i: string) => (fold(i) === fold(from) ? to.trim() : i)); return to.trim(); },
  upcoming_dates: ({ from, to }) => {
    const out: any[] = [];
    const y0 = Number(from.slice(0, 4));
    for (const [id, p] of Object.entries(personal)) {
      const push = (md: string, born: number | null, title: string, kind: string, bday: boolean) => {
        for (const y of [y0, y0 + 1]) {
          const d = `${y}-${md}`;
          if (d >= from && d <= to) out.push({ date: d, person: ref(Number(id)), title, kind, detail: born ? (bday ? `turns ${y - born}` : `${y - born} years`) : null });
        }
      };
      for (const k of p.dates) {
        const bday = /birthday/i.test(k.label);
        if (k.yearly) push(k.date.length === 5 ? k.date : k.date.slice(5), k.date.length === 10 ? Number(k.date.slice(0, 4)) : null, k.label, bday ? "birthday" : "date", bday);
        else if (k.date >= from && k.date <= to) out.push({ date: k.date, person: ref(Number(id)), title: k.label, kind: "date", detail: null });
      }
      for (const f of p.family) if (f.birthday) push(f.birthday, f.birth_year, `${f.name}'s birthday${f.relation ? ` (${f.relation})` : ""}`, "family", true);
    }
    return out.sort((a, b) => a.date.localeCompare(b.date));
  },
  person_timeline: ({ personId }) => {
    const out: any[] = [];
    for (const m of memberships.filter((m) => m[0] === personId)) {
      const u = unit(m[1]);
      out.push({ date: m[3] ?? null, kind: "joined", place: u.name, place_kind: u.kind, unit_id: u.id, project_id: null, role: m[2], previous: null, membership: mkind(m), change_id: null });
      if (m[4]) out.push({ date: m[4], kind: "left", place: u.name, place_kind: u.kind, unit_id: u.id, project_id: null, role: m[2], previous: null, membership: mkind(m), change_id: null });
    }
    for (const c of roleChanges.filter((c) => c.person === personId)) {
      const u = unit(c.unit);
      out.push({ date: c.date, kind: "role_changed", place: u.name, place_kind: u.kind, unit_id: u.id, project_id: null, role: c.role, previous: c.previous, membership: null, change_id: c.id });
    }
    return out.sort((a, b) => (a.date && b.date ? b.date.localeCompare(a.date) : a.date ? -1 : b.date ? 1 : 0));
  },
  delete_role_change: ({ id }) => { roleChanges.splice(roleChanges.findIndex((c) => c.id === id), 1); },
  create_person: ({ input }) => { const p = P(nextId++, input.name.trim(), input.title || null); people.push(p); return p; },
  update_person: ({ id, input }) => { const p = people.find((x) => x.id === id); Object.assign(p, input); return withHeadline(p); },
  delete_person: ({ id }) => { people.splice(people.findIndex((p) => p.id === id), 1); rels = rels.filter((r) => r[1] !== id && r[2] !== id); },
  set_me: ({ id }) => people.forEach((p) => (p.is_me = p.id === id)),
  list_org_units: () => units, org_unit_members: ({ id }) => memberships.filter((m) => m[1] === id).map((m) => ({ person: ref(m[0]), role: m[2], since: m[3] ?? null, until: m[4] ?? null, kind: mkind(m) })),
  create_org_unit: ({ input }) => { const u = U(nextId++, input.name, input.kind, input.parent_id ?? null, input); units.push(u); return u; },
  update_org_unit: ({ id, input }) => Object.assign(unit(id), input),
  delete_org_unit: ({ id }) => { units.splice(units.findIndex((u) => u.id === id), 1); for (const p of projects) p.unit_ids = p.unit_ids.filter((u: number) => u !== id); },
  add_membership: ({ personId, orgUnitId, role, kind }) => {
    const m = memberships.find((m) => m[0] === personId && m[1] === orgUnitId);
    role = canon(role);
    if (m && !m[4] && (m[2] ?? null) !== role) roleChanges.push({ id: nextId++, person: personId, unit: orgUnitId, date: new Date().toISOString().slice(0, 10), previous: m[2] ?? null, role });
    if (m) { m[2] = role; m[4] = null; if (kind) m[5] = kind; } else memberships.push([personId, orgUnitId, role, null, null, kind ?? "employee"]);
  },
  set_membership_kind: ({ personId, orgUnitId, kind }) => { memberships.find((m) => m[0] === personId && m[1] === orgUnitId)[5] = kind; },
  end_membership: ({ personId, orgUnitId, until }) => { memberships.find((m) => m[0] === personId && m[1] === orgUnitId)[4] = until; },
  move_membership: ({ personId, fromUnit, toUnit, date, role }) => { memberships.find((m) => m[0] === personId && m[1] === fromUnit)[4] = date; memberships.push([personId, toUnit, role, date, null]); },
  set_membership_period: ({ personId, orgUnitId, since, until }) => { const m = memberships.find((m) => m[0] === personId && m[1] === orgUnitId); m[3] = since; m[4] = until; },
  end_project_membership: ({ projectId, personId, until }) => { pm.find((m) => m[0] === projectId && m[1] === personId)[4] = until; },
  remove_membership: ({ personId, orgUnitId }) => { memberships.splice(memberships.findIndex((m) => m[0] === personId && m[1] === orgUnitId), 1); },
  list_projects: () => projects, project_members: ({ id }) => pm.filter((m) => m[0] === id).map((m) => ({ person: ref(m[1]), role: m[2], since: m[3] ?? null, until: m[4] ?? null, kind: "employee" })),
  create_project: ({ input }) => { const p = { id: nextId++, description: "", ongoing: false, ...input, unit_ids: input.unit_ids ?? [] }; projects.push(p); return p; },
  update_project: ({ id, input }) => { const p = projects.find((p) => p.id === id); const { unit_ids, ...rest } = input; Object.assign(p, rest); if (unit_ids) p.unit_ids = unit_ids; return p; },
  delete_project: ({ id }) => { projects.splice(projects.findIndex((p) => p.id === id), 1); },
  add_project_member: ({ projectId, personId, role }) => { const m = pm.find((m) => m[0] === projectId && m[1] === personId); if (m) { m[2] = role; m[4] = null; } else pm.push([projectId, personId, role]); },
  remove_project_member: ({ projectId, personId }) => { pm.splice(pm.findIndex((m) => m[0] === projectId && m[1] === personId), 1); },
  list_topics: () => topics,
  topic_by_name: ({ name }) => topics.find((t) => t.name.toLowerCase() === name.trim().toLowerCase()) ?? (topics.push({ id: nextId++, name: name.trim() }), topics[topics.length - 1]),
  rename_topic: ({ id, name }) => Object.assign(topics.find((t) => t.id === id), { name }),
  delete_topic: ({ id }) => { topics.splice(topics.findIndex((t) => t.id === id), 1); },
  set_person_topic: ({ personId, topicId, level, note }) => { const i = pt.findIndex((t) => t[0] === personId && t[1] === topicId); if (i >= 0) pt.splice(i, 1); pt.push([personId, topicId, level, note]); },
  remove_person_topic: ({ personId, topicId }) => { pt.splice(pt.findIndex((t) => t[0] === personId && t[1] === topicId), 1); },
  upsert_relationship: ({ input }) => {
    const [a, b] = [Math.min(input.a_id, input.b_id), Math.max(input.a_id, input.b_id)];
    let r = rels.find((x) => Math.min(x[1], x[2]) === a && Math.max(x[1], x[2]) === b);
    if (r) Object.assign(r, { 3: input.kind, 4: input.sentiment, 5: input.notes ?? "" });
    else { r = [nextId++, a, b, input.kind, input.sentiment, input.notes ?? ""]; rels.push(r); }
    return rel(r);
  },
  delete_relationship: ({ id }) => { rels = rels.filter((r) => r[0] !== id); },
  add_interaction: ({ input }) => { const i = { id: nextId++, kind: "", summary: "", ...input }; inter.unshift(i); return i; },
  delete_interaction: ({ id }) => { inter.splice(inter.findIndex((i) => i.id === id), 1); },
  search: ({ query }) => {
    const ql = query.toLowerCase();
    return {
      people: people.filter((p) => `${p.name} ${p.title} ${p.notes}`.toLowerCase().includes(ql)).map((p) => ({ person: ref(p.id), title: p.title, snippet: p.notes ? p.notes.slice(0, 80).replace(new RegExp(`(${query})`, "i"), "\u0002$1\u0003") : "" })),
      roles: listRoles().filter((r) => fold(r.name).includes(fold(query))),
      interests: handlers.list_interests({}).filter((r: any) => fold(r.name).includes(fold(query))),
      org_units: units.filter((u) => `${u.name} ${u.alias}`.toLowerCase().includes(ql)), projects: projects.filter((p) => p.name.toLowerCase().includes(ql)), topics: topics.filter((t) => t.name.toLowerCase().includes(ql)),
    };
  },
  who_to_ask: ({ target }) => {
    const me = people.find((p) => p.is_me)!.id;
    let rows: any[] = [];
    if (target.type === "topic") rows = pt.filter((t) => t[1] === target.id && t[2] > 0).map((t) => [t[0], 40 + t[2] * 25, [`${t[2] === 2 ? "Expert" : "Good"} in ${topics.find((x) => x.id === t[1]).name}`]]);
    if (target.type === "project") rows = pm.filter((m) => m[0] === target.id).map((m) => [m[1], m[4] ? 40 : m[2] ? 70 : 50, [m[4] ? `Worked on ${projects.find((p) => p.id === m[0]).name} until ${m[4]}` : `Works on ${projects.find((p) => p.id === m[0]).name}${m[2] ? ` (${m[2]})` : ""}`]]);
    if (target.type === "org_unit") rows = memberships.filter((m) => m[1] === target.id).map((m) => [m[0], m[4] ? 40 : m[2] ? 70 : 50, [m[4] ? `Was in ${unit(m[1]).name} until ${m[4]}` : mkind(m) !== "employee" ? `External in team ${unit(m[1]).name} (from NWC)${m[2] ? ` (${m[2]})` : ""}` : `Member of ${unit(m[1]).name}${m[2] ? ` (${m[2]})` : ""}`]]);
    return rows.sort((a, b) => b[1] - a[1]).map(([id, score, reasons]) => ({ person: ref(id), score, reasons, intro_path: bfs(me, id) }));
  },
  landscape_positions: ({ mode }) => [...positions[mode].values()],
  save_landscape_positions: ({ mode, positions: ps }) => { for (const p of ps) positions[mode].set(p.id, p); },
  reset_landscape_positions: ({ mode }) => { positions[mode].clear(); },
  colleagues: ({ personId }) => {
    const out: any[] = [];
    for (const m of memberships.filter((m) => m[0] === personId)) {
      const u = unit(m[1]);
      if (u.kind === "company") continue;
      for (const o of memberships.filter((o) => o[1] === m[1] && o[0] !== personId)) {
        if ((m[3] && o[4] && m[3] > o[4]) || (o[3] && m[4] && o[3] > m[4])) continue;
        const until = [m[4], o[4]].filter(Boolean).sort()[0] ?? null;
        out.push({ person: ref(o[0]), unit_id: u.id, unit: u.name, current: !until, until });
      }
    }
    return out;
  },
  intro_path: ({ to }) => bfs(people.find((p) => p.is_me)!.id, to),
  landscape: () => {
    const N = (x: any) => ({ subtitle: null, is_me: false, has_photo: false, degree: 0, parent: null, ghost: false, tag: null, color: null, ...x });
    const depth = (id: number): number => { const u = unit(id); return u?.parent_id ? 1 + depth(u.parent_id) : 0; };
    const nodes: any[] = [
      ...people.map((p) => N({ id: `p${p.id}`, kind: "person", ref_id: p.id, label: p.name, subtitle: p.title, is_me: p.is_me, has_photo: p.has_photo })),
      ...units.map((u) => N({ id: `o${u.id}`, kind: u.kind, ref_id: u.id, label: u.name, subtitle: u.description || null, parent: u.parent_id ? `o${u.parent_id}` : null, tag: u.alias || null, color: u.color || null })),
      ...projects.map((p) => N({ id: `j${p.id}`, kind: "project", ref_id: p.id, label: p.name, subtitle: p.description || null, tag: p.ongoing ? "ongoing" : null })),
    ];
    const edges: any[] = [
      ...memberships.filter((m) => m[4]).map((m) => ({ id: `member-p${m[0]}-o${m[1]}`, source: `p${m[0]}`, target: `o${m[1]}`, kind: "member", label: m[2], value: 0, past: true, until: m[4] })),
      ...projects.flatMap((p) => p.unit_ids.map((u: number) => ({ id: `works-o${u}-j${p.id}`, source: `o${u}`, target: `j${p.id}`, kind: "works_on", label: null, value: 0, past: false, until: null }))),
      // Former colleagues (shared a team in the past), no relationship of their own.
      ...(() => {
        const out: any[] = [];
        const related = new Set(rels.flatMap((r) => [`${r[1]}-${r[2]}`, `${r[2]}-${r[1]}`]));
        for (const m of memberships) for (const o of memberships) {
          if (m[0] >= o[0] || m[1] !== o[1] || unit(m[1]).kind === "company" || (!m[4] && !o[4]) || related.has(`${m[0]}-${o[0]}`)) continue;
          if ((m[3] && o[4] && m[3] > o[4]) || (o[3] && m[4] && o[3] > m[4])) continue;
          out.push({ id: `colleague-p${m[0]}-p${o[0]}`, source: `p${m[0]}`, target: `p${o[0]}`, kind: "colleague", label: unit(m[1]).name, value: 0, past: true, until: [m[4], o[4]].filter(Boolean).sort()[0] });
        }
        return out;
      })(),
      ...pm.map((m) => ({ id: `project-p${m[1]}-j${m[0]}`, source: `p${m[1]}`, target: `j${m[0]}`, kind: "project", label: m[2], value: 0, past: !!m[4], until: m[4] ?? null })),
      ...rels.map((r) => ({ id: `rel-${r[0]}`, source: `p${Math.min(r[1], r[2])}`, target: `p${Math.max(r[1], r[2])}`, kind: "relationship", label: r[3], value: r[4], past: false, until: null })),
    ];
    for (const n of nodes.filter((x) => x.kind === "person")) {
      const cur = memberships.filter((m) => m[0] === n.ref_id && !m[4]).sort((a, b) => (mkind(a) === "employee" ? 0 : 1) - (mkind(b) === "employee" ? 0 : 1) || depth(b[1]) - depth(a[1]));
      if (!cur.length) continue;
      n.parent = `o${cur[0][1]}`;
      for (const m of cur.slice(1)) {
        const gid = `g${n.ref_id}-${m[1]}`;
        nodes.push(N({ id: gid, kind: "person", ref_id: n.ref_id, label: n.label, subtitle: m[2] ?? n.subtitle, has_photo: n.has_photo, parent: `o${m[1]}`, ghost: true, tag: mkind(m) }));
        edges.push({ id: `ghost-${gid}`, source: gid, target: n.id, kind: "ghost", label: mkind(m), value: 0, past: false, until: null });
      }
    }
    for (const n of nodes) n.degree = edges.filter((e) => e.source === n.id || e.target === n.id).length;
    return { nodes, edges };
  },
  person_photo: ({ id }) => photos[id] ?? null,
  person_thumbs: () => thumbs,
  set_person_photo: ({ id, photo, thumb }) => { photos[id] = photo; thumbs[id] = thumb; people.find((p) => p.id === id).has_photo = true; },
  // e2e/photos.mjs puts the backend's binary reply in window.__mockClipboard.
  clipboard_image: () => {
    const c = (globalThis as any).__mockClipboard;
    if (!c) throw "There's no image on the clipboard. Copy a picture first.";
    return c;
  },
  remove_person_photo: ({ id }) => { delete photos[id]; delete thumbs[id]; people.find((p) => p.id === id).has_photo = false; },
};

export async function invoke<T>(cmd: string, args: any = {}): Promise<T> {
  const h = handlers[cmd];
  if (!h) throw `mock: unknown command ${cmd}`;
  await new Promise((r) => setTimeout(r, 10));
  return structuredClone(h(args)) as T;
}
