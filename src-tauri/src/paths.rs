use std::path::PathBuf;

use tauri::{AppHandle, Manager};

use crate::error::AppError;

pub fn clinic_root(app: &AppHandle) -> Result<PathBuf, AppError> {
    let local = app
        .path()
        .local_data_dir()
        .map_err(|err| AppError::io(err.to_string()))?;
    Ok(local.join("PulmoEMR"))
}
