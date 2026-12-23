# How Rapport works

The technical side of Rapport: the vault, the data model, how "Who to ask"
scores people and how intro paths are found. For what the app does, see the
[README](../README.md).

## The vault

- Everything lives in one SQLCipher 4 database file (AES-256-CBC,
  HMAC-SHA512, PBKDF2 with SQLCipher's default 256k iterations), unlocked with
  your master password, like a KeePass `.kdbx`. Nothing is ever written
  unencrypted: temp storage is kept in memory and `secure_delete` is on.
  Photos are stored inside the vault too (resized to 512px). A photo can be
  picked, dropped or pasted with ⌘V / Ctrl+V; pasting reads the local system
  clipboard through the app (no network) only when you ask it to.
- Losing the master password means losing the data. There is no recovery.
- The vault locks after a configurable idle time (5 minutes by default), when
  the window closes, and optionally when it's hidden.
- The default location is the OS app-data folder
  (`~/.local/share/app.rapport.desktop/rapport.vault` on Linux).

### No network, by construction

The app makes no network requests. There is no HTTP plugin, the only
capability granted to the window is `core:default`, and the Content Security
Policy only allows the app's own assets and the Tauri IPC channel. The browser
mock build (`npm run mock`) enforces the same CSP, so the e2e checks catch
anything that would break it.

## Data model

The schema and its migrations are in
[`crates/rapport-core/src/schema.rs`](../crates/rapport-core/src/schema.rs).
In short:

| Table | What it holds |
| --- | --- |
| `people` | Name, contact details, notes, and an `is_me` flag for you |
| `org_units` | Companies, departments and teams ("units"), nested via `parent_id`, with short name, description, location, link and colour |
| `memberships` | Person ↔ unit, with type (employee / external / contractor), role, `since` and `until` |
| `projects`, `project_members`, `project_units` | Projects (with an `ongoing` flag for ones with no planned end), who works on them (role, `since`, `until`), and which units (teams) work on them, many to many |
| `topics`, `person_topics` | Skills and topics, rated −2 (very weak) … +2 (expert), with a note |
| `relationships` | One entry per pair of people: kind, sentiment −2 (hostile) … +2 (close), notes |
| `interactions` | A dated log per person |
| `role_changes` | History of role changes within a unit or project (joins and leaves are the memberships' `since`/`until`) |
| `person_interests` | Interests and hobbies, shared tags across people |
| `family_members`, `key_dates` | Family (with birth year and birthday), dates worth remembering (yearly or one-off) |
| `person_photos` | Photos and thumbnails |
| `people_fts` | FTS5 index, rebuilt per person on every change |
| `landscape_positions` | Where you dragged things on the Landscape, per mode (units shown or hidden); cleared by **Reset layout** |

A person's headline is their role in their home unit (their current employee
membership, the most specific unit first). Roles aren't a table: they're one
shared list derived from membership and project roles, canonicalised on save
(case- and accent-insensitive, the most-used spelling wins), see
[`roles.rs`](../crates/rapport-core/src/roles.rs).

Moving someone to another team closes the old membership instead of deleting
it, so their history stays.

## Who to ask: scoring

You pick a topic, a project or a unit, and Rapport adds up these
signals for everyone (the weights are constants in
[`ranking.rs`](../crates/rapport-core/src/ranking.rs)):

| Signal | Points |
| --- | --- |
| Skill level for a topic (+1 good, +2 expert) | 10 per level (≤ 0 is excluded) |
| Member of the project | 15 |
| Direct member of the team/department | 15 |
| Member of a sub-unit | 10 |
| Was on the project (left it) | 11 |
| Was a direct member of the team/department | 11 |
| Was in a sub-unit | 7 |
| In a team that works on the project, or one of its sub-teams (not on it themselves). Teams are the ones linked to the project; with none linked, the teams of people currently on it | 8 |
| Was in such a team | 6 |
| Your relationship with them (−2…+2) | ×5 |
| Friendly intro path of *n* hops | (4 − n) × 2, if positive |

Every point comes with a reason shown in the UI ("Expert in Kubernetes",
"Was in Team Payments until Mar 2026").

Externals and contractors count like employees for the units they work in
(they do the work and know the people), with a reason that says where they
come from: "External in team Payments (from NWC)". Their employer is the
top-level unit of their current *employee* membership, by short name if it has
one. On the Landscape they sit in their employer's box and appear as a dashed
"ghost" inside the client team.

You are never listed. Ties are broken alphabetically.

## Intro paths

There is one relationship per pair of people: you record how two people get
along, not "A's view of B". (Vaults from 0.2.0 and earlier stored each
direction separately; they are merged on upgrade, the lower sentiment wins and
kinds and notes are combined.)

For introductions, two people are linked when their relationship is "acquainted"
(0) or better. People who share a team or department, or shared one at overlapping
dates (from the memberships' `since`/`until`), are linked too, without any
stored relationship: they're "colleagues" or "former colleagues"
([`colleagues.rs`](../crates/rapport-core/src/colleagues.rs)). Sharing only a
company doesn't count. A relationship you record always wins over the shared
team, so a negative one blocks the link. A breadth-first search from you gives
the shortest chain to anyone, trying recorded relationships first, see
[`intro.rs`](../crates/rapport-core/src/intro.rs). Who to ask explains the
team steps ("Ana and Rui: worked together in Platform until Jan 2025").

On the Landscape's Network view, former colleagues without a recorded
relationship get a faint dotted `colleague` edge (current teammates are already
pulled together by team, so they get none). Centre on me places people in rings
by the same steps: colleague links and any relationship that isn't negative.

## Search

Full-text search uses SQLite FTS5 with prefix matching and accent folding, over
names, roles, notes, units, projects, skills and the log. ⌘K / Ctrl K also
finds units, projects, topics and roles by name.

## JSON export and import

The format (`rapport/1`) is documented for people and for AI assistants in
[`docs/llm/`](llm/): a [JSON Schema](llm/rapport.schema.json) and an
[example](llm/example.json).

- Everything is referenced by **name**, never by internal id. Units are a
  nested tree; each person lists their units (path such as
  `"Acme / Engineering / Payments"`, type, role, since, until), projects,
  skills, log, interests, family and dates.
  Relationships are one entry per pair.
- Import is a **merge**, previewed before anything is saved. People, units and
  projects are matched by name (case-insensitive); new ones are added and blank
  fields are filled in. A value that differs from yours is listed and kept as
  yours, unless you switch on "Replace mine with the file's".
- Possible duplicates ("Tomas Silva" vs "Tomás Silva"), unknown units and bad
  values are listed as warnings.
- It's all or nothing: an import either fully applies or changes nothing.
- The export is plain JSON, **not encrypted**. Treat the file accordingly.
