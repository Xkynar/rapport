//! Thin command layer: every command forwards to `rapport_core::Vault`.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use base64::Engine;

use rapport_core::*;
use serde::Serialize;
use tauri::State;

use crate::state::{AppState, CmdError, CmdResult};

#[derive(Serialize)]
pub struct VaultStatus {
    pub unlocked: bool,
    pub path: String,
    pub exists: bool,
    pub idle_minutes: u64,
}

fn vault_path(state: &AppState, path: Option<String>) -> PathBuf {
    path.filter(|p| !p.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| state.default_path.clone())
}

#[tauri::command]
pub fn vault_status(state: State<'_, AppState>, path: Option<String>) -> VaultStatus {
    let guard = state.vault.lock().unwrap();
    let path = guard
        .as_ref()
        .map(|v| v.path().to_path_buf())
        .unwrap_or_else(|| vault_path(&state, path));
    VaultStatus {
        unlocked: guard.is_some(),
        exists: path.is_file(),
        path: path.display().to_string(),
        idle_minutes: state.idle_timeout.lock().unwrap().as_secs() / 60,
    }
}

#[tauri::command]
pub fn create_vault(
    state: State<'_, AppState>,
    password: String,
    path: Option<String>,
) -> CmdResult<()> {
    let path = vault_path(&state, path);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| CmdError(e.to_string()))?;
    }
    let vault = Vault::create(&path, &password)?;
    *state.vault.lock().unwrap() = Some(vault);
    state.touch();
    Ok(())
}

#[tauri::command]
pub fn unlock_vault(
    state: State<'_, AppState>,
    password: String,
    path: Option<String>,
) -> CmdResult<()> {
    let vault = Vault::open(vault_path(&state, path), &password)?;
    *state.vault.lock().unwrap() = Some(vault);
    state.touch();
    Ok(())
}

#[tauri::command]
pub fn lock_vault(state: State<'_, AppState>) {
    state.lock();
}

#[tauri::command]
pub fn change_password(state: State<'_, AppState>, new_password: String) -> CmdResult<()> {
    state.with_vault(|v| v.change_password(&new_password))
}

/// Called by the UI on user input so the idle timer resets.
#[tauri::command]
pub fn touch(state: State<'_, AppState>) {
    state.touch();
}

#[tauri::command]
pub fn set_idle_minutes(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    minutes: u64,
) -> CmdResult<()> {
    let mut settings = state.settings.lock().unwrap().clone();
    settings.idle_minutes = minutes;
    save_settings(app, state, settings)
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings.lock().unwrap().clone()
}

/// Validates, writes settings.json and applies what the backend owns (auto-lock).
#[tauri::command]
pub fn save_settings(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    settings: Settings,
) -> CmdResult<()> {
    settings.save(&state.settings_path)?;
    *state.idle_timeout.lock().unwrap() = Duration::from_secs(settings.idle_minutes * 60);
    *state.settings.lock().unwrap() = settings;
    crate::ai::start_if_enabled(&app);
    Ok(())
}

/// The command AI assistants run to reach Rapport (plus `--mcp`).
#[tauri::command]
pub fn ai_command() -> String {
    crate::ai::launch_command()
}

/// Decodes a `data:image/...;base64,...` URL (what a canvas produces) or bare base64.
fn decode_image(data: &str) -> CmdResult<Vec<u8>> {
    let b64 = data.split_once(";base64,").map_or(data, |(_, b)| b);
    base64::engine::general_purpose::STANDARD
        .decode(b64.trim())
        .map_err(|e| CmdError(format!("image is not valid base64: {e}")))
}

#[tauri::command]
pub fn set_person_photo(
    state: State<'_, AppState>,
    id: i64,
    photo: String,
    thumb: String,
) -> CmdResult<()> {
    let photo = decode_image(&photo)?;
    let thumb = decode_image(&thumb)?;
    state.with_vault(|v| v.set_person_photo(id, &photo, &thumb))
}

/// Largest image file accepted from a copied file in Finder/Explorer.
const MAX_CLIPBOARD_FILE: u64 = 64 * 1024 * 1024;
const IMAGE_EXTS: &[&str] = &[
    "jpg", "jpeg", "png", "gif", "webp", "heic", "heif", "bmp", "tif", "tiff", "avif",
];

/// Reads an image from the system clipboard for a profile photo. Binary reply
/// so large screenshots don't go through JSON:
/// - `[2, file bytes...]` for an image file copied in Finder/Explorer, which
///   the web view decodes like a picked file (checked first);
/// - `[1, width u32 LE, height u32 LE, rgba...]` for copied image data
///   (a screenshot, "Copy Image" in a browser, Preview, Photos).
#[tauri::command]
pub fn clipboard_image(state: State<'_, AppState>) -> CmdResult<tauri::ipc::Response> {
    if state.vault.lock().unwrap().is_none() {
        return Err(CmdError("The vault is locked.".into()));
    }
    let mut cb = arboard::Clipboard::new()
        .map_err(|e| CmdError(format!("Can't open the clipboard: {e}")))?;
    // Files first: a file copied in Finder also puts its icon on the
    // clipboard as image data, and that icon is not what the user wants.
    if let Ok(files) = cb.get().file_list() {
        let is_image = |p: &PathBuf| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| IMAGE_EXTS.contains(&e.to_ascii_lowercase().as_str()))
        };
        if let Some(path) = files.iter().find(|p| is_image(p)) {
            let len = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
            if len > MAX_CLIPBOARD_FILE {
                return Err(CmdError("That image file is too large.".into()));
            }
            let bytes = std::fs::read(path)
                .map_err(|e| CmdError(format!("Can't read the copied file: {e}")))?;
            let mut out = Vec::with_capacity(1 + bytes.len());
            out.push(2u8);
            out.extend_from_slice(&bytes);
            return Ok(tauri::ipc::Response::new(out));
        }
        if !files.is_empty() {
            return Err(CmdError("The copied file isn't an image.".into()));
        }
    }
    if let Ok(img) = cb.get_image() {
        let mut out = Vec::with_capacity(9 + img.bytes.len());
        out.push(1u8);
        out.extend_from_slice(&(img.width as u32).to_le_bytes());
        out.extend_from_slice(&(img.height as u32).to_le_bytes());
        out.extend_from_slice(&img.bytes);
        return Ok(tauri::ipc::Response::new(out));
    }
    Err(CmdError(
        "There's no image on the clipboard. Copy a picture first.".into(),
    ))
}

macro_rules! vault_cmd {
    ($( $name:ident ( $($arg:ident : $ty:ty),* ) -> $ret:ty => |$v:ident| $body:expr; )+) => {$(
        #[tauri::command]
        pub fn $name(state: State<'_, AppState>, $($arg: $ty),*) -> CmdResult<$ret> {
            state.with_vault(|$v| $body)
        }
    )+};
}

vault_cmd! {
    // People
    list_people() -> Vec<Person> => |v| v.list_people();
    person_detail(id: i64) -> PersonDetail => |v| v.person_detail(id);
    create_person(input: PersonInput) -> Person => |v| v.create_person(&input);
    update_person(id: i64, input: PersonInput) -> Person => |v| v.update_person(id, &input);
    delete_person(id: i64) -> () => |v| v.delete_person(id);
    set_me(id: i64) -> () => |v| v.set_me(id);
    get_me() -> Option<Person> => |v| v.me();

    // Org units
    list_org_units() -> Vec<OrgUnit> => |v| v.list_org_units();
    create_org_unit(input: OrgUnitInput) -> OrgUnit => |v| v.create_org_unit(&input);
    update_org_unit(id: i64, input: OrgUnitInput) -> OrgUnit => |v| v.update_org_unit(id, &input);
    delete_org_unit(id: i64) -> () => |v| v.delete_org_unit(id);
    org_unit_members(id: i64) -> Vec<Member> => |v| v.org_unit_members(id);
    add_membership(person_id: i64, org_unit_id: i64, role: Option<String>, kind: Option<MembershipKind>) -> () => |v| v.add_membership_as(person_id, org_unit_id, role, kind);
    set_membership_kind(person_id: i64, org_unit_id: i64, kind: MembershipKind) -> () => |v| v.set_membership_kind(person_id, org_unit_id, kind);
    remove_membership(person_id: i64, org_unit_id: i64) -> () => |v| v.remove_membership(person_id, org_unit_id);
    set_membership_period(person_id: i64, org_unit_id: i64, since: Option<String>, until: Option<String>) -> () => |v| v.set_membership_period(person_id, org_unit_id, since.as_deref(), until.as_deref());
    end_membership(person_id: i64, org_unit_id: i64, until: String) -> () => |v| v.end_membership(person_id, org_unit_id, &until);
    move_membership(person_id: i64, from_unit: i64, to_unit: i64, date: String, role: Option<String>) -> () => |v| v.move_membership(person_id, from_unit, to_unit, &date, role);

    // Projects
    list_projects() -> Vec<Project> => |v| v.list_projects();
    create_project(input: ProjectInput) -> Project => |v| v.create_project(&input);
    update_project(id: i64, input: ProjectInput) -> Project => |v| v.update_project(id, &input);
    delete_project(id: i64) -> () => |v| v.delete_project(id);
    project_members(id: i64) -> Vec<Member> => |v| v.project_members(id);
    add_project_member(project_id: i64, person_id: i64, role: Option<String>) -> () => |v| v.add_project_member(project_id, person_id, role);
    remove_project_member(project_id: i64, person_id: i64) -> () => |v| v.remove_project_member(project_id, person_id);
    set_project_member_period(project_id: i64, person_id: i64, since: Option<String>, until: Option<String>) -> () => |v| v.set_project_member_period(project_id, person_id, since.as_deref(), until.as_deref());
    end_project_membership(project_id: i64, person_id: i64, until: String) -> () => |v| v.end_project_membership(project_id, person_id, &until);

    // Topics
    list_topics() -> Vec<Topic> => |v| v.list_topics();
    topic_by_name(name: String) -> Topic => |v| v.topic_by_name(&name);
    rename_topic(id: i64, name: String) -> Topic => |v| v.rename_topic(id, &name);
    delete_topic(id: i64) -> () => |v| v.delete_topic(id);
    set_person_topic(person_id: i64, topic_id: i64, level: i64, note: String) -> () => |v| v.set_person_topic(person_id, topic_id, level, &note);
    remove_person_topic(person_id: i64, topic_id: i64) -> () => |v| v.remove_person_topic(person_id, topic_id);

    // Relationships
    upsert_relationship(input: RelationshipInput) -> Relationship => |v| v.upsert_relationship(&input);
    delete_relationship(id: i64) -> () => |v| v.delete_relationship(id);

    // Interactions
    add_interaction(input: InteractionInput) -> Interaction => |v| v.add_interaction(&input);
    delete_interaction(id: i64) -> () => |v| v.delete_interaction(id);

    // Search & insights
    search(query: String, limit: Option<usize>) -> SearchResults => |v| v.search(&query, limit.unwrap_or(25));
    who_to_ask(target: Target, limit: Option<usize>) -> Vec<Candidate> => |v| v.who_to_ask(target, limit.unwrap_or(20));
    intro_path(to: i64) -> Option<Vec<PersonRef>> => |v| v.intro_path(to);
    colleagues(person_id: i64) -> Vec<Colleague> => |v| v.colleagues(person_id);
    landscape() -> Landscape => |v| v.landscape();
    landscape_positions(mode: String) -> Vec<NodePosition> => |v| v.landscape_positions(&mode);
    save_landscape_positions(mode: String, positions: Vec<NodePosition>) -> () => |v| v.save_landscape_positions(&mode, &positions);
    reset_landscape_positions(mode: String) -> () => |v| v.reset_landscape_positions(&mode);

    // Photos (returned as data: URLs)
    person_photo(id: i64) -> Option<String> => |v| Ok(v.person_photo(id)?.map(|p| p.data_url()));
    person_thumbs() -> HashMap<i64, String> => |v| Ok(v.person_thumbs()?.into_iter().map(|(id, p)| (id, p.data_url())).collect());
    remove_person_photo(id: i64) -> () => |v| v.remove_person_photo(id);

    // History
    person_timeline(person_id: i64) -> Vec<TimelineEntry> => |v| v.person_timeline(person_id);
    delete_role_change(id: i64) -> () => |v| v.delete_role_change(id);

    // Personal details and interests
    set_personal(person_id: i64, personal: Personal) -> Personal => |v| v.set_personal(person_id, &personal);
    list_interests() -> Vec<RoleCount> => |v| v.list_interests();
    people_with_interest(interest: String) -> Vec<PersonRef> => |v| v.people_with_interest(&interest);
    rename_interest(from: String, to: String) -> String => |v| v.rename_interest(&from, &to);
    upcoming_dates(from: String, to: String) -> Vec<CalendarEvent> => |v| v.upcoming_dates(&from, &to);

    // Roles
    list_roles() -> Vec<RoleCount> => |v| v.list_roles();
    rename_role(from: String, to: String) -> String => |v| v.rename_role(&from, &to);
    people_with_role(role: String, unit: Option<i64>) -> Vec<RoleHolder> => |v| v.people_with_role(&role, unit);

    // JSON export / import
    preview_import(json: String, overwrite: bool) -> ImportReport => |v| v.preview_import(&json, overwrite);
    apply_import(json: String, overwrite: bool) -> ImportReport => |v| v.apply_import(&json, overwrite);
}

/// Writes the JSON export to the Downloads folder and returns the file's path.
#[tauri::command]
pub fn export_to_downloads(app: tauri::AppHandle, state: State<'_, AppState>) -> CmdResult<String> {
    use tauri::Manager;
    let json = state.with_vault(|v| v.export_json())?;
    let dir = app
        .path()
        .download_dir()
        .or_else(|_| app.path().home_dir())
        .map_err(|e| CmdError(format!("can't find your Downloads folder: {e}")))?;
    let day = json
        .split("\"exported_at\": \"")
        .nth(1)
        .map(|s| s[..10].to_string())
        .unwrap_or_else(|| "export".into());
    let mut path = dir.join(format!("rapport-{day}.json"));
    for n in 2.. {
        if !path.exists() {
            break;
        }
        path = dir.join(format!("rapport-{day}-{n}.json"));
    }
    std::fs::write(&path, json)
        .map_err(|e| CmdError(format!("couldn't save {}: {e}", path.display())))?;
    Ok(path.display().to_string())
}
