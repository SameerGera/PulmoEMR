use std::collections::HashMap;

use serde::Deserialize;
use serde_json::json;

use crate::error::AppError;

const FILES: &str = "https://www.googleapis.com/drive/v3/files";
const UPLOAD: &str = "https://www.googleapis.com/upload/drive/v3/files";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DriveFile {
    pub id: String,
    pub name: String,
    pub created_time: Option<String>,
    pub size: Option<String>,
}

#[derive(Deserialize)]
struct FileList {
    files: Option<Vec<DriveFile>>,
    #[serde(rename = "nextPageToken")]
    next_page_token: Option<String>,
}

#[derive(Deserialize)]
struct FileMeta {
    id: String,
    trashed: Option<bool>,
}

pub async fn file_alive(token: &str, file_id: &str) -> Result<bool, AppError> {
    let http = reqwest::Client::new();
    let response = http
        .get(format!("{FILES}/{file_id}"))
        .query(&[("fields", "id,trashed")])
        .bearer_auth(token)
        .send()
        .await
        .map_err(|err| AppError::io(err.to_string()))?;
    if response.status().as_u16() == 404 {
        return Ok(false);
    }
    if !response.status().is_success() {
        return Err(drive_error(response).await);
    }
    let meta: FileMeta = response.json().await.map_err(|err| AppError::io(err.to_string()))?;
    Ok(!meta.trashed.unwrap_or(false))
}

pub async fn find_folder(token: &str, name: &str, parent: &str) -> Result<Option<String>, AppError> {
    let query = format!(
        "mimeType='application/vnd.google-apps.folder' and name='{name}' and '{parent}' in parents and trashed=false"
    );
    let files = list_files(token, &query, None, 10).await?;
    Ok(files.into_iter().next().map(|file| file.id))
}

pub async fn create_folder(token: &str, name: &str, parent: &str) -> Result<String, AppError> {
    let http = reqwest::Client::new();
    let response = http
        .post(FILES)
        .bearer_auth(token)
        .json(&json!({
            "name": name,
            "mimeType": "application/vnd.google-apps.folder",
            "parents": [parent]
        }))
        .send()
        .await
        .map_err(|err| AppError::io(err.to_string()))?;
    if !response.status().is_success() {
        return Err(drive_error(response).await);
    }
    let meta: FileMeta = response.json().await.map_err(|err| AppError::io(err.to_string()))?;
    Ok(meta.id)
}

pub async fn upload_bytes_resumable(
    token: &str,
    folder_id: &str,
    filename: &str,
    bytes: &[u8],
) -> Result<DriveFile, AppError> {
    let http = reqwest::Client::new();
    let start = http
        .post(format!("{UPLOAD}?uploadType=resumable&fields=id,name,size,createdTime"))
        .bearer_auth(token)
        .header("X-Upload-Content-Type", "application/octet-stream")
        .header("X-Upload-Content-Length", bytes.len().to_string())
        .json(&json!({ "name": filename, "parents": [folder_id] }))
        .send()
        .await
        .map_err(|err| AppError::io(err.to_string()))?;
    if !start.status().is_success() {
        return Err(drive_error(start).await);
    }
    let location = start
        .headers()
        .get(reqwest::header::LOCATION)
        .and_then(|value| value.to_str().ok())
        .ok_or_else(|| AppError::io("Google Drive did not return an upload URL"))?
        .to_string();
    let put = http
        .put(location)
        .bearer_auth(token)
        .header(reqwest::header::CONTENT_TYPE, "application/octet-stream")
        .body(bytes.to_vec())
        .send()
        .await
        .map_err(|err| AppError::io(err.to_string()))?;
    if !put.status().is_success() {
        return Err(drive_error(put).await);
    }
    put.json().await.map_err(|err| AppError::io(err.to_string()))
}

pub async fn list_db_backups(token: &str, folder_id: &str) -> Result<Vec<DriveFile>, AppError> {
    let query = format!(
        "'{folder_id}' in parents and name contains 'pulmoemr_backup_' and name contains '.pulmo.enc' and mimeType != 'application/vnd.google-apps.folder' and trashed = false"
    );
    list_files(token, &query, Some("createdTime desc"), 100).await
}

pub async fn prune_db_backups(token: &str, folder_id: &str) -> Result<(), AppError> {
    let files = list_db_backups(token, folder_id).await?;
    for file in files.into_iter().skip(20) {
        if file.name.starts_with("pulmoemr_backup_") && file.name.ends_with(".pulmo.enc") {
            delete_file(token, &file.id).await?;
        }
    }
    Ok(())
}

pub async fn list_folder_files_map(token: &str, folder_id: &str) -> Result<HashMap<String, String>, AppError> {
    let query = format!("'{folder_id}' in parents and trashed = false");
    let mut map = HashMap::new();
    let mut page: Option<String> = None;
    loop {
        let (files, next) = list_files_page(token, &query, None, 1000, page.as_deref()).await?;
        for file in files {
            map.insert(file.name, file.id);
        }
        match next {
            Some(token_value) => page = Some(token_value),
            None => break,
        }
    }
    Ok(map)
}

pub async fn download_file(token: &str, file_id: &str) -> Result<Vec<u8>, AppError> {
    let http = reqwest::Client::new();
    let response = http
        .get(format!("{FILES}/{file_id}"))
        .query(&[("alt", "media")])
        .bearer_auth(token)
        .send()
        .await
        .map_err(|err| AppError::io(err.to_string()))?;
    if !response.status().is_success() {
        return Err(drive_error(response).await);
    }
    let bytes = response.bytes().await.map_err(|err| AppError::io(err.to_string()))?;
    Ok(bytes.to_vec())
}

async fn delete_file(token: &str, file_id: &str) -> Result<(), AppError> {
    let http = reqwest::Client::new();
    let response = http
        .delete(format!("{FILES}/{file_id}"))
        .bearer_auth(token)
        .send()
        .await
        .map_err(|err| AppError::io(err.to_string()))?;
    if response.status().is_success() || response.status().as_u16() == 404 {
        return Ok(());
    }
    Err(drive_error(response).await)
}

async fn list_files(
    token: &str,
    query: &str,
    order_by: Option<&str>,
    page_size: u32,
) -> Result<Vec<DriveFile>, AppError> {
    let (files, _) = list_files_page(token, query, order_by, page_size, None).await?;
    Ok(files)
}

async fn list_files_page(
    token: &str,
    query: &str,
    order_by: Option<&str>,
    page_size: u32,
    page_token: Option<&str>,
) -> Result<(Vec<DriveFile>, Option<String>), AppError> {
    let http = reqwest::Client::new();
    let mut request = http.get(FILES).bearer_auth(token).query(&[
        ("q", query),
        ("fields", "nextPageToken,files(id,name,size,createdTime)"),
        ("pageSize", &page_size.to_string()),
        ("spaces", "drive"),
    ]);
    if let Some(order) = order_by {
        request = request.query(&[("orderBy", order)]);
    }
    if let Some(page) = page_token {
        request = request.query(&[("pageToken", page)]);
    }
    let response = request.send().await.map_err(|err| AppError::io(err.to_string()))?;
    if !response.status().is_success() {
        return Err(drive_error(response).await);
    }
    let list: FileList = response.json().await.map_err(|err| AppError::io(err.to_string()))?;
    Ok((list.files.unwrap_or_default(), list.next_page_token))
}

async fn drive_error(response: reqwest::Response) -> AppError {
    let status = response.status();
    let body = response.text().await.unwrap_or_default();
    AppError::io(format!("Google Drive request failed ({status}): {body}"))
}
