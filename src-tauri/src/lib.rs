mod commands;
mod error;
mod state;

use commands::*;
use state::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default().manage(AppState::default());

    #[cfg(target_os = "android")]
    let builder = builder
        .plugin(tauri_plugin_keystore::init())
        .plugin(tauri_plugin_sharekit::init());

    if let Err(error) = builder
        .invoke_handler(tauri::generate_handler![
            vault_status,
            init_vault,
            unlock_vault,
            lock_vault,
            get_session,
            update_profile,
            list_medications,
            save_medication,
            delete_medication,
            get_daily_doses,
            get_dose_range,
            record_dose_taken,
            record_dose_omitted,
            log_measurements,
            list_measurements,
            export_report_pdf,
            create_backup,
            restore_backup,
            regenerate_recovery_phrase,
            recover_vault_with_phrase,
            platform_info,
            share_report_pdf,
            enable_biometric_unlock,
            disable_biometric_unlock,
            unlock_vault_with_keystore,
        ])
        .run(tauri::generate_context!())
    {
        eprintln!("error while running tauri application: {error}");
        std::process::exit(1);
    }
}
