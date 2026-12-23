pub mod ai;
mod commands;
mod state;

use std::time::Duration;

use tauri::{Emitter, Manager};

use crate::state::AppState;

const VAULT_FILE: &str = "rapport.vault";
const SETTINGS_FILE: &str = "settings.json";

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            app.manage(AppState::new(dir.join(VAULT_FILE), dir.join(SETTINGS_FILE)));

            ai::start_if_enabled(app.handle());

            // Idle auto-lock watchdog.
            let handle = app.handle().clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_secs(5));
                if handle.state::<AppState>().lock_if_idle() {
                    let _ = handle.emit("vault-locked", "idle");
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            // Lock as soon as the last window closes.
            if let tauri::WindowEvent::Destroyed = event {
                window.state::<AppState>().lock();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::vault_status,
            commands::create_vault,
            commands::unlock_vault,
            commands::lock_vault,
            commands::change_password,
            commands::touch,
            commands::set_idle_minutes,
            commands::list_people,
            commands::person_detail,
            commands::create_person,
            commands::update_person,
            commands::delete_person,
            commands::set_me,
            commands::get_me,
            commands::list_org_units,
            commands::create_org_unit,
            commands::update_org_unit,
            commands::delete_org_unit,
            commands::org_unit_members,
            commands::add_membership,
            commands::remove_membership,
            commands::set_membership_period,
            commands::set_membership_kind,
            commands::end_membership,
            commands::move_membership,
            commands::list_projects,
            commands::create_project,
            commands::update_project,
            commands::delete_project,
            commands::project_members,
            commands::add_project_member,
            commands::remove_project_member,
            commands::set_project_member_period,
            commands::end_project_membership,
            commands::list_topics,
            commands::topic_by_name,
            commands::rename_topic,
            commands::delete_topic,
            commands::set_person_topic,
            commands::remove_person_topic,
            commands::upsert_relationship,
            commands::delete_relationship,
            commands::add_interaction,
            commands::delete_interaction,
            commands::search,
            commands::who_to_ask,
            commands::intro_path,
            commands::colleagues,
            commands::landscape,
            commands::person_photo,
            commands::person_thumbs,
            commands::set_person_photo,
            commands::remove_person_photo,
            commands::clipboard_image,
            commands::landscape_positions,
            commands::save_landscape_positions,
            commands::reset_landscape_positions,
            commands::person_timeline,
            commands::delete_role_change,
            commands::set_personal,
            commands::list_interests,
            commands::people_with_interest,
            commands::rename_interest,
            commands::upcoming_dates,
            commands::list_roles,
            commands::rename_role,
            commands::people_with_role,
            commands::export_to_downloads,
            commands::preview_import,
            commands::apply_import,
            commands::get_settings,
            commands::save_settings,
            commands::ai_command,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Rapport");
}
