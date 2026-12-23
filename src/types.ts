// Mirrors the serde types in crates/rapport-core/src/models.rs.

export type OrgKind = "company" | "department" | "team";

export interface PersonRef { id: number; name: string }

export interface Person {
  id: number; name: string; title: string | null; email: string | null; phone: string | null;
  location: string | null; notes: string; is_me: boolean; created_at: string; updated_at: string;
  has_photo: boolean;
}

export interface PersonInput {
  name: string; title?: string | null; email?: string | null; phone?: string | null;
  location?: string | null; notes?: string;
}

export interface OrgUnitFields { alias: string; description: string; location: string; link: string; color: string }
export interface OrgUnit extends OrgUnitFields { id: number; name: string; kind: OrgKind; parent_id: number | null; notes: string }
export interface OrgUnitInput extends Partial<OrgUnitFields> { name: string; kind: OrgKind; parent_id?: number | null; notes?: string }
/** How someone belongs to a unit: employed there (home), or working there from elsewhere. */
export type MembershipKind = "employee" | "external" | "contractor";
export const MEMBERSHIP_KIND_LABELS: Record<MembershipKind, string> = { employee: "Employee", external: "External", contractor: "Contractor" };
export interface Period { since?: string | null; until?: string | null }
export interface Membership extends Period { org_unit: OrgUnit; role: string | null; kind: MembershipKind }
export interface Member extends Period { person: PersonRef; role: string | null; kind: MembershipKind }

/** `ongoing`: no planned end (a product people keep using). `unit_ids`: the teams that work on it. */
export interface Project { id: number; name: string; description: string; ongoing: boolean; unit_ids: number[] }
/** Leave `unit_ids` out to keep the current teams. */
export interface ProjectInput { name: string; description?: string; ongoing?: boolean; unit_ids?: number[] | null }
export interface ProjectRole extends Period { project: Project; role: string | null }

export interface Topic { id: number; name: string }
export interface PersonTopic { topic: Topic; level: number; note: string }

/** How two people get along: one per pair. In a person's detail, `a` is that person. */
export interface Relationship {
  id: number; a: PersonRef; b: PersonRef; kind: string; sentiment: number; notes: string;
}
export interface RelationshipInput { a_id: number; b_id: number; kind: string; sentiment: number; notes?: string }

export interface Interaction { id: number; person_id: number; date: string; kind: string; summary: string }
export interface InteractionInput { person_id: number; date: string; kind?: string; summary?: string }

export interface PersonDetail {
  person: Person; memberships: Membership[]; projects: ProjectRole[]; topics: PersonTopic[];
  relationships: Relationship[]; interactions: Interaction[]; personal: Personal;
}

export interface PersonHit { person: PersonRef; title: string | null; snippet: string }
export interface SearchResults { people: PersonHit[]; org_units: OrgUnit[]; projects: Project[]; topics: Topic[]; roles: RoleCount[]; interests: RoleCount[] }

export type Target = { type: "topic"; id: number } | { type: "project"; id: number } | { type: "org_unit"; id: number };
/** Someone a person shares or shared a team with (derived from unit dates). */
export interface Colleague { person: PersonRef; unit_id: number; unit: string; current: boolean; until: string | null }
export interface Candidate { person: PersonRef; score: number; reasons: string[]; intro_path: PersonRef[] | null }

export interface VaultStatus { unlocked: boolean; path: string; exists: boolean; idle_minutes: number }

export const SENTIMENT_LABELS: Record<number, string> = { [-2]: "hostile", [-1]: "cool", 0: "acquainted", 1: "friendly", 2: "close" };
export const LEVEL_LABELS: Record<number, string> = { [-2]: "very weak", [-1]: "weak", 0: "neutral", 1: "good", 2: "expert" };

export type LandscapeKind = "person" | "company" | "department" | "team" | "project" | "topic";
export interface LandscapeNode {
  id: string; kind: LandscapeKind; ref_id: number; label: string; subtitle: string | null;
  is_me: boolean; has_photo: boolean; degree: number;
  /** The org unit box this node sits in. */
  parent: string | null;
  /** A person's stand-in inside a unit that isn't their home (e.g. as an external). */
  ghost: boolean;
  /** Org units: short name. Ghosts: membership kind. */
  tag: string | null;
  color: string | null;
}
export type LandscapeEdgeKind = "member" | "ghost" | "project" | "works_on" | "skill" | "relationship";
export interface LandscapeEdge { id: string; source: string; target: string; kind: LandscapeEdgeKind; label: string | null; value: number; past: boolean; until: string | null }
export interface Landscape { nodes: LandscapeNode[]; edges: LandscapeEdge[] }
export interface NodePosition { id: string; x: number; y: number }

export type Theme = "system" | "light" | "dark";
export type Accent = "pink" | "teal" | "lavender" | "sky" | "mint";
export type Density = "comfortable" | "compact";
export interface Settings {
  theme: Theme; accent: Accent; density: Density; idle_minutes: number; lock_on_hide: boolean;
  landscape_show_topics: boolean; landscape_show_relationships: boolean; ai_access: boolean;
}
export const DEFAULT_SETTINGS: Settings = {
  theme: "dark", accent: "pink", density: "comfortable", idle_minutes: 5, lock_on_hide: false,
  landscape_show_topics: true, landscape_show_relationships: true, ai_access: false,
};

// ---------- JSON export / import ----------
export interface ImportCounts {
  units: number; projects: number; people: number; memberships: number;
  project_members: number; skills: number; relationships: number; log: number; personal: number;
}
export interface ImportConflict { subject: string; field: string; current: string; incoming: string }
export interface ImportReport {
  added: ImportCounts; updated: ImportCounts; conflicts: ImportConflict[]; warnings: string[];
  overwrite: boolean; applied: boolean;
}

// ---------- Roles ----------
/** A role in use ("Developer", "Scrum master") and how many people have it now. */
export interface RoleCount { name: string; people: number }
export interface RoleHolder { person: PersonRef; role: string; unit: OrgUnit }

// ---------- History and personal details ----------
export type TimelineKind = "joined" | "role_changed" | "left";
export interface TimelineEntry {
  date: string | null; kind: TimelineKind; place: string; place_kind: LandscapeKind;
  unit_id: number | null; project_id: number | null; role: string | null; previous: string | null;
  membership: MembershipKind | null; change_id: number | null;
}
export interface FamilyMember { name: string; relation: string; birth_year: number | null; birthday: string | null; notes: string }
export interface KeyDate { label: string; date: string; yearly: boolean }
export interface Personal { family: FamilyMember[]; dates: KeyDate[]; interests: string[] }
export interface UpcomingDate { date: string; person: PersonRef; title: string; detail: string | null; kind: "birthday" | "family" | "date" }
