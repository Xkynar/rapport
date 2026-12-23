// The Personal tab: interests, family and dates worth remembering.
// Everything here is searchable with ⌘K.
import { useEffect, useState } from "react";
import { CalendarHeart, Heart, Pencil, Plus, Tag, Trash2, Users, X } from "lucide-react";
import { api } from "../../api";
import type { FamilyMember, KeyDate, Personal, UpcomingDate } from "../../types";
import { useVault } from "../../context";
import { Button, Card, EmptyState, Field, IconButton, Switch, today } from "../../components/ui";
import { Dialog } from "../../components/Dialog";
import { InterestInput, forgetInterests } from "../../components/RoleInput";
import { addDays, age, dayMonth, whenText } from "../../dates";

export default function PersonalTab({ personId, firstName, personal, onSaved }: {
  personId: number; firstName: string; personal: Personal; onSaved: () => void;
}) {
  const { run, go } = useVault();
  const [editing, setEditing] = useState<"family" | "dates" | null>(null);
  const [interest, setInterest] = useState("");
  const [upcoming, setUpcoming] = useState<UpcomingDate[]>([]);

  useEffect(() => {
    api.upcomingDates(today(), addDays(366)).then((u) => setUpcoming(u.filter((x) => x.person.id === personId))).catch(() => {});
  }, [personId, personal]);

  const save = async (next: Personal, ok?: string) => {
    if (await run(() => api.setPersonal(personId, next), ok)) { forgetInterests(); onSaved(); return true; }
    return false;
  };
  const p = personal;
  const nextOf = (title: string) => upcoming.find((u) => u.title === title);

  return (
    <div className="grid-2">
      <Card title="Interests" icon={Tag} count={p.interests.length}>
        <div className="row wrap" style={{ gap: 6 }}>
          {p.interests.map((i) => (
            <span key={i} className="chip role-chip">
              <button type="button" className="role-name" title={`Everyone into ${i}`} onClick={() => go({ view: "people", interest: i })}>
                <Heart size={12} className="faint" aria-hidden /><span>{i}</span>
              </button>
              <button type="button" className="x" aria-label={`Remove ${i}`} onClick={() => save({ ...p, interests: p.interests.filter((x) => x !== i) })}><X size={12} /></button>
            </span>
          ))}
        </div>
        {!p.interests.length && <EmptyState compact icon={Tag} title="">Hobbies and interests, like cycling or jazz. Shared with others who have them, so you can find everyone into cycling.</EmptyState>}
        <form className="add-row" onSubmit={async (e) => { e.preventDefault(); if (interest.trim() && (await save({ ...p, interests: [...p.interests, interest] }))) setInterest(""); }}>
          <InterestInput placeholder="Add an interest" value={interest} onChange={setInterest} aria-label="Add an interest" />
          <Button type="submit" disabled={!interest.trim()}>Add</Button>
        </form>
      </Card>

      <Card title="Family" icon={Users} count={p.family.length} actions={<Button variant="ghost" size="sm" icon={Pencil} onClick={() => setEditing("family")}>Edit</Button>}>
        <ul className="list plain-rows">
          {p.family.map((f, i) => {
            const a = age(f.birth_year, f.birthday);
            const next = f.birthday ? nextOf(`${f.name}'s birthday${f.relation ? ` (${f.relation})` : ""}`) : undefined;
            return (
              <li key={i} style={{ display: "block" }}>
                <div className="small"><b>{f.name}</b>{f.relation && <span className="muted"> · {f.relation}</span>}{a && <span className="muted"> · {a}</span>}</div>
                <div className="xs faint">
                  {[f.birthday && `Birthday ${dayMonth(f.birthday)}${next ? ` (${whenText(next.date)})` : ""}`, f.notes].filter(Boolean).join(" · ")}
                </div>
              </li>
            );
          })}
        </ul>
        {!p.family.length && <EmptyState compact icon={Users} title="">Partner and children, with birth years so their ages stay right.</EmptyState>}
      </Card>

      <Card title="Dates" icon={CalendarHeart} count={p.dates.length} actions={<Button variant="ghost" size="sm" icon={Pencil} onClick={() => setEditing("dates")}>Edit</Button>}>
        <ul className="list plain-rows">
          {p.dates.map((d, i) => {
            const next = nextOf(d.label);
            return (
              <li key={i} className="row">
                <span className="grow small"><b>{d.label}</b> <span className="muted">· {dayMonth(d.date)}{d.yearly ? "" : " (once)"}</span></span>
                {next && <span className="xs faint">{whenText(next.date)}{next.detail ? ` · ${next.detail}` : ""}</span>}
              </li>
            );
          })}
        </ul>
        {!p.dates.length && <EmptyState compact icon={CalendarHeart} title="">{firstName}'s birthday, work anniversaries, or events like a wedding or a move. Upcoming ones show under Coming up.</EmptyState>}
      </Card>

      {editing === "family" && (
        <FamilyDialog name={firstName} initial={p.family} onClose={() => setEditing(null)}
          onSave={async (family) => { if (await save({ ...p, family }, "Saved")) setEditing(null); }} />
      )}
      {editing === "dates" && (
        <DatesDialog name={firstName} initial={p.dates} onClose={() => setEditing(null)}
          onSave={async (dates) => { if (await save({ ...p, dates }, "Saved")) setEditing(null); }} />
      )}
    </div>
  );
}

const blankMember = (): FamilyMember => ({ name: "", relation: "", birth_year: null, birthday: null, notes: "" });

function FamilyDialog({ name, initial, onClose, onSave }: { name: string; initial: FamilyMember[]; onClose: () => void; onSave: (f: FamilyMember[]) => void }) {
  const [rows, setRows] = useState<FamilyMember[]>(initial.length ? initial : [blankMember()]);
  const set = (i: number, patch: Partial<FamilyMember>) => setRows((r) => r.map((x, j) => (j === i ? { ...x, ...patch } : x)));
  return (
    <Dialog title={`${name}'s family`} wide onClose={onClose} footer={<>
      <Button onClick={onClose}>Cancel</Button>
      <Button variant="primary" type="submit" form="family">Save</Button>
    </>}>
      <form id="family" className="col" style={{ gap: 10 }} onSubmit={(e) => { e.preventDefault(); onSave(rows.filter((r) => r.name.trim())); }}>
        {rows.map((r, i) => (
          <div key={i} className="family-row">
            <Field label="Name"><input className="input" value={r.name} autoFocus={i === rows.length - 1} onChange={(e) => set(i, { name: e.target.value })} /></Field>
            <Field label="Relation"><input className="input" list="relations" placeholder="daughter" value={r.relation} onChange={(e) => set(i, { relation: e.target.value })} /></Field>
            <Field label="Born"><input className="input" inputMode="numeric" placeholder="2019" value={r.birth_year ?? ""}
              onChange={(e) => set(i, { birth_year: e.target.value.trim() ? Number(e.target.value) || null : null })} /></Field>
            <Field label="Birthday"><input className="input" placeholder="MM-DD" value={r.birthday ?? ""} onChange={(e) => set(i, { birthday: e.target.value.trim() || null })} /></Field>
            <Field label="Notes"><input className="input" placeholder="loves dinosaurs" value={r.notes} onChange={(e) => set(i, { notes: e.target.value })} /></Field>
            <IconButton size="sm" danger icon={Trash2} label="Remove" onClick={() => setRows((x) => x.filter((_, j) => j !== i))} />
          </div>
        ))}
        <datalist id="relations">{["partner", "wife", "husband", "daughter", "son", "child", "mother", "father", "sister", "brother", "dog", "cat"].map((x) => <option key={x} value={x} />)}</datalist>
        <div><Button variant="ghost" size="sm" icon={Plus} onClick={() => setRows((r) => [...r, blankMember()])}>Add someone</Button></div>
        <p className="xs faint">Birth years keep ages right as time passes. Birthdays as month-day (06-14) show under Coming up.</p>
      </form>
    </Dialog>
  );
}

function DatesDialog({ name, initial, onClose, onSave }: { name: string; initial: KeyDate[]; onClose: () => void; onSave: (d: KeyDate[]) => void }) {
  const [rows, setRows] = useState<KeyDate[]>(initial.length ? initial : [{ label: "Birthday", date: "", yearly: true }]);
  const set = (i: number, patch: Partial<KeyDate>) => setRows((r) => r.map((x, j) => (j === i ? { ...x, ...patch } : x)));
  return (
    <Dialog title={`Dates for ${name}`} wide onClose={onClose} footer={<>
      <Button onClick={onClose}>Cancel</Button>
      <Button variant="primary" type="submit" form="dates">Save</Button>
    </>}>
      <form id="dates" className="col" style={{ gap: 10 }} onSubmit={(e) => { e.preventDefault(); onSave(rows.filter((r) => r.label.trim() || r.date.trim())); }}>
        {rows.map((r, i) => (
          <div key={i} className="dates-row">
            <Field label="What"><input className="input" list="date-labels" value={r.label} autoFocus={i === rows.length - 1} onChange={(e) => set(i, { label: e.target.value })} /></Field>
            <Field label="Date"><input className="input" placeholder="1988-03-02 or 03-02" value={r.date} onChange={(e) => set(i, { date: e.target.value })} /></Field>
            <label className="row small" style={{ gap: 8, alignSelf: "end", height: "var(--control-h)" }}>
              <Switch label="Every year" checked={r.yearly} onChange={(yearly) => set(i, { yearly })} /> Every year
            </label>
            <IconButton size="sm" danger icon={Trash2} label="Remove" onClick={() => setRows((x) => x.filter((_, j) => j !== i))} />
          </div>
        ))}
        <datalist id="date-labels">{["Birthday", "Work anniversary", "Wedding anniversary", "Moving house", "Parental leave", "Back from leave"].map((x) => <option key={x} value={x} />)}</datalist>
        <div><Button variant="ghost" size="sm" icon={Plus} onClick={() => setRows((r) => [...r, { label: "", date: "", yearly: true }])}>Add a date</Button></div>
        <p className="xs faint">Leave out the year if you don't know it (03-02). With a year, birthdays show the age they turn.</p>
      </form>
    </Dialog>
  );
}
