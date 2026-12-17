mod commands;
mod db;
mod error;
mod paths;
mod pdf;
mod state;

use std::path::PathBuf;

use state::Db;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let root = paths::clinic_root(app.handle())?;
            std::fs::create_dir_all(&root)?;
            let cache = root.join("print-cache");
            std::fs::create_dir_all(&cache)?;
            pdf::prune_print_cache(&cache);
            let db_path: PathBuf = root.join("clinic.db");
            let conn = db::open_clinic_db(&db_path)?;
            app.manage(Db::new(conn));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::settings::get_clinic_settings,
            commands::settings::update_clinic_settings,
            commands::patients::search_patients,
            commands::patients::get_patient,
            commands::patients::create_patient,
            commands::patients::update_patient,
            commands::formulary::list_formulary,
            commands::formulary::get_formulary_drug,
            commands::formulary::create_formulary_drug,
            commands::formulary::update_formulary_drug,
            commands::formulary::set_formulary_active,
            commands::formulary::toggle_formulary_favorite,
            commands::rx_groups::list_rx_groups,
            commands::rx_groups::get_rx_group,
            commands::rx_groups::save_rx_group,
            commands::rx_groups::delete_rx_group,
            commands::templates::list_templates,
            commands::templates::save_template,
            commands::templates::delete_template,
            commands::visits::create_visit,
            commands::visits::get_visit,
            commands::visits::list_visits,
            commands::visits::save_visit_draft,
            commands::visits::copy_last_rx,
            commands::visits::apply_rx_group,
            commands::visits::apply_template,
            commands::visits::finalize_visit,
            commands::visits::add_visit_addendum,
            commands::visits::list_visit_addenda,
            commands::visits::delete_draft_visit,
            commands::pdf::render_visit_pdf,
            commands::pdf::print_visit_pdf,
            commands::trends::get_patient_trends,
            commands::attachments::import_attachment,
            commands::attachments::list_attachments,
            commands::attachments::list_attachments_for_visit,
            commands::attachments::delete_attachment,
            commands::attachments::read_attachment_bytes,
        ])
        .run(tauri::generate_context!())
        .expect("error while running PulmoEMR");
}
