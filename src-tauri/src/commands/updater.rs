//! Comprobación e instalación de actualizaciones firmadas desde GitHub Releases.

use serde::Serialize;
use tauri::AppHandle;
use tauri_plugin_updater::UpdaterExt;

use crate::error::{AppError, AppResult};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current_version: String,
    pub version: String,
    pub notes: Option<String>,
    pub date: Option<String>,
}

fn update_error(context: &str, error: impl std::fmt::Display) -> AppError {
    AppError::Message(format!("{context}: {error}"))
}

#[tauri::command]
pub async fn check_update(app: AppHandle) -> AppResult<Option<UpdateInfo>> {
    let updater = app
        .updater()
        .map_err(|e| update_error("No se pudo iniciar el actualizador", e))?;
    let update = updater
        .check()
        .await
        .map_err(|e| update_error("No se pudo comprobar si hay actualizaciones", e))?;
    Ok(update.map(|update| UpdateInfo {
        current_version: update.current_version,
        version: update.version,
        notes: update.body,
        date: update.date.map(|date| date.to_string()),
    }))
}

#[tauri::command]
pub async fn install_update(app: AppHandle) -> AppResult<()> {
    let updater = app
        .updater()
        .map_err(|e| update_error("No se pudo iniciar el actualizador", e))?;
    let update = updater
        .check()
        .await
        .map_err(|e| update_error("No se pudo comprobar la actualización", e))?
        .ok_or_else(|| AppError::Message("Ya tienes la última versión instalada.".into()))?;
    update
        .download_and_install(|_chunk, _total| {}, || {})
        .await
        .map_err(|e| update_error("No se pudo descargar o instalar la actualización", e))
}
