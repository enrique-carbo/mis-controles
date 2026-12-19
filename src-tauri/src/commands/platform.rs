use serde::Serialize;
use tauri::{AppHandle, Runtime};

use crate::error::CommandError;
use crate::state::{BiometricUnlockPolicy, read_biometric_policy, vault_paths};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformInfo {
    pub is_android: bool,
    pub keystore_available: bool,
    pub share_available: bool,
    pub biometric_unlock_policy: BiometricUnlockPolicy,
}

#[tauri::command]
pub fn app_version<R: Runtime>(app: AppHandle<R>) -> String {
    app.package_info().version.to_string()
}

#[tauri::command]
pub fn platform_info<R: Runtime>(app: AppHandle<R>) -> PlatformInfo {
    let policy = vault_paths(&app)
        .map(|paths| read_biometric_policy(&paths))
        .unwrap_or_default();
    PlatformInfo {
        is_android: cfg!(target_os = "android"),
        keystore_available: cfg!(target_os = "android"),
        share_available: cfg!(target_os = "android"),
        biometric_unlock_policy: policy,
    }
}

#[cfg_attr(not(target_os = "android"), allow(dead_code))]
#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShareFileInput {
    pub path: String,
    pub mime_type: String,
    pub title: Option<String>,
}

#[tauri::command]
pub async fn share_report_file<R: Runtime>(
    app: AppHandle<R>,
    input: ShareFileInput,
) -> Result<(), CommandError> {
    #[cfg(target_os = "android")]
    {
        use tauri::Manager;
        use tauri_plugin_sharekit::{ShareExt, ShareFileOptions};

        let window = app
            .get_webview_window("main")
            .ok_or_else(|| CommandError::new("no_window", "ventana principal no encontrada"))?;
        app.share()
            .share_file(
                window,
                input.path,
                ShareFileOptions {
                    mime_type: Some(input.mime_type),
                    title: input.title,
                    position: None,
                },
            )
            .await
            .map_err(|error| CommandError::new("share_error", error.to_string()))?;
        Ok(())
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, input);
        Err(CommandError::new(
            "unavailable",
            "Compartir archivo está disponible solo en Android; en desktop usá el archivo guardado.",
        ))
    }
}
