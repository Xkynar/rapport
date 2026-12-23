import { invoke } from "@tauri-apps/api/core";
import type * as T from "./types";

// Typed wrappers over the Tauri commands in src-tauri/src/commands.rs.
export const api = {
  vaultStatus: () => invoke<T.VaultStatus>("vault_status"),
  createVault: (password: string) => invoke<void>("create_vault", { password }),
  unlockVault: (password: string) => invoke<void>("unlock_vault", { password }),
  lockVault: () => invoke<void>("lock_vault"),
  changePassword: (newPassword: string) => invoke<void>("change_password", { newPassword }),
  touch: () => invoke<void>("touch"),
  setIdleMinutes: (minutes: number) => invoke<void>("set_idle_minutes", { minutes }),

  listPeople: () => invoke<T.Person[]>("list_people"),
  personDetail: (id: number) => invoke<T.PersonDetail>("person_detail", { id }),
  createPerson: (input: T.PersonInput) => invoke<T.Person>("create_person", { input }),
  updatePerson: (id: number, input: T.PersonInput) => invoke<T.Person>("update_person", { id, input }),
  deletePerson: (id: number) => invoke<void>("delete_person", { id }),
  setMe: (id: number) => invoke<void>("set_me", { id }),
  getMe: () => invoke<T.Person | null>("get_me"),

  listOrgUnits: () => invoke<T.OrgUnit[]>("list_org_units"),
  createOrgUnit: (input: T.OrgUnitInput) => invoke<T.OrgUnit>("create_org_unit", { input }),
  updateOrgUnit: (id: number, input: T.OrgUnitInput) => invoke<T.OrgUnit>("update_org_unit", { id, input }),
  deleteOrgUnit: (id: number) => invoke<void>("delete_org_unit", { id }),
  orgUnitMembers: (id: number) => invoke<T.Member[]>("org_unit_members", { id }),
  addMembership: (personId: number, orgUnitId: number, role: string | null, kind: T.MembershipKind | null = null) =>
    invoke<void>("add_membership", { personId, orgUnitId, role, kind }),
  setMembershipKind: (personId: number, orgUnitId: number, kind: T.MembershipKind) =>
    invoke<void>("set_membership_kind", { personId, orgUnitId, kind }),
  removeMembership: (personId: number, orgUnitId: number) => invoke<void>("remove_membership", { personId, orgUnitId }),
  setMembershipPeriod: (personId: number, orgUnitId: number, since: string | null, until: string | null) =>
    invoke<void>("set_membership_period", { personId, orgUnitId, since, until }),
  endMembership: (personId: number, orgUnitId: number, until: string) => invoke<void>("end_membership", { personId, orgUnitId, until }),
  moveMembership: (personId: number, fromUnit: number, toUnit: number, date: string, role: string | null) =>
    invoke<void>("move_membership", { personId, fromUnit, toUnit, date, role }),

  listProjects: () => invoke<T.Project[]>("list_projects"),
  createProject: (input: T.ProjectInput) => invoke<T.Project>("create_project", { input }),
  updateProject: (id: number, input: T.ProjectInput) => invoke<T.Project>("update_project", { id, input }),
  deleteProject: (id: number) => invoke<void>("delete_project", { id }),
  projectMembers: (id: number) => invoke<T.Member[]>("project_members", { id }),
  addProjectMember: (projectId: number, personId: number, role: string | null) =>
    invoke<void>("add_project_member", { projectId, personId, role }),
  removeProjectMember: (projectId: number, personId: number) =>
    invoke<void>("remove_project_member", { projectId, personId }),
  setProjectMemberPeriod: (projectId: number, personId: number, since: string | null, until: string | null) =>
    invoke<void>("set_project_member_period", { projectId, personId, since, until }),
  endProjectMembership: (projectId: number, personId: number, until: string) =>
    invoke<void>("end_project_membership", { projectId, personId, until }),

  listTopics: () => invoke<T.Topic[]>("list_topics"),
  topicByName: (name: string) => invoke<T.Topic>("topic_by_name", { name }),
  renameTopic: (id: number, name: string) => invoke<T.Topic>("rename_topic", { id, name }),
  deleteTopic: (id: number) => invoke<void>("delete_topic", { id }),
  setPersonTopic: (personId: number, topicId: number, level: number, note: string) =>
    invoke<void>("set_person_topic", { personId, topicId, level, note }),
  removePersonTopic: (personId: number, topicId: number) => invoke<void>("remove_person_topic", { personId, topicId }),

  upsertRelationship: (input: T.RelationshipInput) => invoke<T.Relationship>("upsert_relationship", { input }),
  deleteRelationship: (id: number) => invoke<void>("delete_relationship", { id }),

  addInteraction: (input: T.InteractionInput) => invoke<T.Interaction>("add_interaction", { input }),
  deleteInteraction: (id: number) => invoke<void>("delete_interaction", { id }),

  search: (query: string, limit = 25) => invoke<T.SearchResults>("search", { query, limit }),
  whoToAsk: (target: T.Target, limit = 20) => invoke<T.Candidate[]>("who_to_ask", { target, limit }),
  introPath: (to: number) => invoke<T.PersonRef[] | null>("intro_path", { to }),
  colleagues: (personId: number) => invoke<T.Colleague[]>("colleagues", { personId }),
  landscape: () => invoke<T.Landscape>("landscape"),
  landscapePositions: (mode: "units" | "free") => invoke<T.NodePosition[]>("landscape_positions", { mode }),
  saveLandscapePositions: (mode: "units" | "free", positions: T.NodePosition[]) => invoke<void>("save_landscape_positions", { mode, positions }),
  resetLandscapePositions: (mode: "units" | "free") => invoke<void>("reset_landscape_positions", { mode }),

  personPhoto: (id: number) => invoke<string | null>("person_photo", { id }),
  personThumbs: () => invoke<Record<string, string>>("person_thumbs"),
  setPersonPhoto: (id: number, photo: string, thumb: string) => invoke<void>("set_person_photo", { id, photo, thumb }),
  removePersonPhoto: (id: number) => invoke<void>("remove_person_photo", { id }),
  /** Image on the system clipboard, in the binary layout prepareClipboardPhoto reads. */
  clipboardImage: () => invoke<ArrayBuffer>("clipboard_image"),

  getSettings: () => invoke<T.Settings>("get_settings"),
  saveSettings: (settings: T.Settings) => invoke<void>("save_settings", { settings }),
  aiCommand: () => invoke<string>("ai_command"),

  personTimeline: (personId: number) => invoke<T.TimelineEntry[]>("person_timeline", { personId }),
  deleteRoleChange: (id: number) => invoke<void>("delete_role_change", { id }),
  setPersonal: (personId: number, personal: T.Personal) => invoke<T.Personal>("set_personal", { personId, personal }),
  listInterests: () => invoke<T.RoleCount[]>("list_interests"),
  peopleWithInterest: (interest: string) => invoke<T.PersonRef[]>("people_with_interest", { interest }),
  renameInterest: (from: string, to: string) => invoke<string>("rename_interest", { from, to }),
  upcomingDates: (from: string, to: string) => invoke<T.UpcomingDate[]>("upcoming_dates", { from, to }),

  listRoles: () => invoke<T.RoleCount[]>("list_roles"),
  renameRole: (from: string, to: string) => invoke<string>("rename_role", { from, to }),
  peopleWithRole: (role: string, unit: number | null) => invoke<T.RoleHolder[]>("people_with_role", { role, unit }),

  exportToDownloads: () => invoke<string>("export_to_downloads"),
  previewImport: (json: string, overwrite: boolean) => invoke<T.ImportReport>("preview_import", { json, overwrite }),
  applyImport: (json: string, overwrite: boolean) => invoke<T.ImportReport>("apply_import", { json, overwrite }),
};

export function errorText(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e);
}
