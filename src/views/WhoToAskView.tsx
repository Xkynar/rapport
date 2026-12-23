import { useEffect, useMemo, useState } from "react";
import { Sparkles, Waypoints } from "lucide-react";
import { api, errorText } from "../api";
import type { Candidate, OrgUnit, Project, Target, Topic } from "../types";
import { useToast, useVault } from "../context";
import { Avatar, Button, Card, EmptyState, PersonPath, Segmented } from "../components/ui";
import { sortBy, unitOptions } from "../sorting";

type Kind = Target["type"];

export default function WhoToAskView() {
  const { route, thumbs, people, openPerson, go } = useVault();
  const toast = useToast();
  const [kind, setKind] = useState<Kind>(route.target?.type ?? "topic");
  const [id, setId] = useState(route.target?.id ?? 0);
  const [topics, setTopics] = useState<Topic[]>([]);
  const [projects, setProjects] = useState<Project[]>([]);
  const [units, setUnits] = useState<OrgUnit[]>([]);
  const [results, setResults] = useState<Candidate[] | null>(null);

  useEffect(() => {
    if (route.target) { setKind(route.target.type); setId(route.target.id); }
  }, [route.target]);

  useEffect(() => {
    Promise.all([api.listTopics(), api.listProjects(), api.listOrgUnits()])
      .then(([t, p, u]) => { setTopics(t); setProjects(p); setUnits(u); })
      .catch((e) => toast(errorText(e), "error"));
  }, [toast]);

  useEffect(() => {
    setResults(null);
    if (!id) return;
    api.whoToAsk({ type: kind, id }).then(setResults).catch((e) => toast(errorText(e), "error"));
  }, [kind, id, toast]);

  const options = kind === "topic" ? sortBy(topics.map((t) => ({ id: t.id, label: t.name })), (o) => o.label)
    : kind === "project" ? sortBy(projects.map((p) => ({ id: p.id, label: p.ongoing ? `${p.name} (ongoing)` : p.name })), (o) => o.label)
    : unitOptions(units);
  const best = results?.[0]?.score || 1;
  const titles = useMemo(() => new Map(people.map((p) => [p.id, p])), [people]);

  return (
    <>
      <header className="page-head"><h1>Who to ask</h1><span className="sub">Ranked by skills, roles and how well you can reach them</span></header>
      <div className="page-body">
        <div className="who-controls">
          <span className="small muted">Who should I talk to about</span>
          <Segmented label="Kind" value={kind} onChange={(k) => { setKind(k); setId(0); }} options={[
            { value: "topic", label: "Topic" }, { value: "project", label: "Project" }, { value: "org_unit", label: "Unit" },
          ]} />
          <select className="select" value={id} onChange={(e) => setId(Number(e.target.value))} aria-label="Choose">
            <option value={0}>Choose…</option>
            {options.map((o) => <option key={o.id} value={o.id}>{o.label}</option>)}
          </select>
          {!!id && <Button size="sm" variant="ghost" icon={Waypoints} onClick={() => go({ view: "landscape", target: { type: kind, id } })}>Show on map</Button>}
        </div>
        {!id && (
          <EmptyState icon={Sparkles} title="Find the right person">
            Pick a topic, project or unit. Rapport ranks people by their skill level, role and membership, and shows the friendliest way to reach them.
          </EmptyState>
        )}
        {results && !results.length && (
          <EmptyState icon={Sparkles} title="Nobody yet">Add skills, project members or unit members to people, and they'll show up here.</EmptyState>
        )}
        <div className="candidates">
          {results?.map((c, i) => {
            const p = titles.get(c.person.id);
            return (
              <Card key={c.person.id} className={`candidate ${i === 0 ? "top" : ""}`}>
                <span className="rank num">{i + 1}</span>
                <Avatar id={c.person.id} name={c.person.name} src={thumbs[c.person.id]} size={40} me={p?.is_me} />
                <div style={{ minWidth: 0 }} onClick={() => openPerson(c.person.id)} role="button" tabIndex={0} onKeyDown={(e) => e.key === "Enter" && openPerson(c.person.id)}>
                  <div style={{ fontWeight: 600 }}>{c.person.name}</div>
                  {p?.title && <div className="small muted">{p.title}</div>}
                  <div className="reasons">{c.reasons.map((r, k) => <span key={k} className="reason">{r}</span>)}</div>
                </div>
                <div className="col" style={{ alignItems: "flex-end" }}>
                  <span className="xs muted num">score {c.score}</span>
                  <span className="scorebar"><i style={{ width: `${Math.max(6, (c.score / best) * 100)}%` }} /></span>
                  {c.intro_path && c.intro_path.length > 2 && <PersonPath path={c.intro_path} thumbs={thumbs} onOpen={openPerson} />}
                </div>
              </Card>
            );
          })}
        </div>
      </div>
    </>
  );
}
