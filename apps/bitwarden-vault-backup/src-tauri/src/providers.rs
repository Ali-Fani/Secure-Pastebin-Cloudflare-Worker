use crate::models::{ArtifactFile, DestinationResult, PublicConfig, SecretConfig};
use aws_credential_types::{provider::SharedCredentialsProvider, Credentials};
use aws_sdk_s3::{primitives::ByteStream, Client as S3Client};
use chrono::Utc;
use reqwest::header::{AUTHORIZATION, CONTENT_LENGTH, CONTENT_TYPE, LOCATION};
use reqwest::multipart::{Form, Part};
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ProviderError {
    #[error("provider is not configured")]
    NotConfigured,
    #[error("network error: {0}")]
    Network(String),
    #[error("provider rejected the upload: {0}")]
    Rejected(String),
    #[error("local storage error: {0}")]
    Local(String),
}

pub async fn upload_all(
    public: &PublicConfig,
    secrets: &SecretConfig,
    artifact: &ArtifactFile,
) -> Vec<DestinationResult> {
    let mut results = Vec::new();
    if public.local_enabled {
        results.push(result("Local folder", upload_local(public, artifact).await));
    }
    if public.telegram_enabled {
        results.push(result(
            "Telegram",
            upload_telegram(public, secrets, artifact).await,
        ));
    }
    if public.s3_enabled {
        results.push(result(
            "S3-compatible",
            upload_s3(public, secrets, artifact).await,
        ));
    }
    if public.google_enabled {
        results.push(result(
            "Google Drive",
            upload_google(public, secrets, artifact).await,
        ));
    }
    results
}

fn result(name: &str, value: Result<String, ProviderError>) -> DestinationResult {
    match value {
        Ok(detail) => DestinationResult {
            name: name.into(),
            status: "success".into(),
            detail,
        },
        Err(error) => DestinationResult {
            name: name.into(),
            status: "failed".into(),
            detail: error.to_string(),
        },
    }
}

async fn upload_local(
    public: &PublicConfig,
    artifact: &ArtifactFile,
) -> Result<String, ProviderError> {
    if public.local_path.trim().is_empty() {
        return Err(ProviderError::NotConfigured);
    }
    let destination = PathBuf::from(&public.local_path);
    tokio::fs::create_dir_all(&destination)
        .await
        .map_err(|e| ProviderError::Local(e.to_string()))?;
    let final_path = destination.join(&artifact.name);
    let temp_path = destination.join(format!(".{}.uploading", artifact.name));
    tokio::fs::copy(&artifact.path, &temp_path)
        .await
        .map_err(|e| ProviderError::Local(e.to_string()))?;
    tokio::fs::rename(&temp_path, &final_path)
        .await
        .map_err(|e| ProviderError::Local(e.to_string()))?;
    trim_local_retention(&destination, public.retention_count);
    Ok(final_path.display().to_string())
}

fn trim_local_retention(dir: &Path, retain: u32) {
    if retain == 0 {
        return;
    }
    let mut files: Vec<_> = match fs::read_dir(dir) {
        Ok(entries) => entries
            .filter_map(Result::ok)
            .filter(|e| e.path().extension().and_then(|v| v.to_str()) == Some("vaultnest"))
            .collect(),
        Err(_) => return,
    };
    files.sort_by_key(|entry| entry.metadata().and_then(|m| m.modified()).ok());
    while files.len() > retain as usize {
        if let Some(entry) = files.first() {
            let _ = fs::remove_file(entry.path());
        }
        files.remove(0);
    }
}

async fn upload_telegram(
    public: &PublicConfig,
    secrets: &SecretConfig,
    artifact: &ArtifactFile,
) -> Result<String, ProviderError> {
    let token = secrets
        .telegram_bot_token
        .as_deref()
        .ok_or(ProviderError::NotConfigured)?;
    if public.telegram_chat_id.trim().is_empty() {
        return Err(ProviderError::NotConfigured);
    }
    let bytes = tokio::fs::read(&artifact.path)
        .await
        .map_err(|e| ProviderError::Local(e.to_string()))?;
    if bytes.len() > 50 * 1024 * 1024 {
        return Err(ProviderError::Rejected("Telegram bot uploads are limited; choose S3, Drive, or local storage for large artifacts".into()));
    }
    let part = Part::bytes(bytes)
        .file_name(artifact.name.clone())
        .mime_str("application/octet-stream")
        .map_err(|e| ProviderError::Network(e.to_string()))?;
    let form = Form::new()
        .text("chat_id", public.telegram_chat_id.clone())
        .part("document", part)
        .text(
            "caption",
            format!(
                "VaultNest backup · {}",
                Utc::now().format("%Y-%m-%d %H:%M UTC")
            ),
        );
    let response = reqwest::Client::builder()
        .timeout(Duration::from_secs(90))
        .build()
        .map_err(|e| ProviderError::Network(e.to_string()))?
        .post(format!("https://api.telegram.org/bot{token}/sendDocument"))
        .multipart(form)
        .send()
        .await
        .map_err(|e| ProviderError::Network(e.to_string()))?;
    if !response.status().is_success() {
        return Err(ProviderError::Rejected(format!(
            "HTTP {}",
            response.status()
        )));
    }
    Ok("document sent".into())
}

async fn upload_google(
    public: &PublicConfig,
    secrets: &SecretConfig,
    artifact: &ArtifactFile,
) -> Result<String, ProviderError> {
    let token = secrets
        .google_refresh_token
        .as_deref()
        .ok_or(ProviderError::NotConfigured)?;
    let bytes = tokio::fs::read(&artifact.path)
        .await
        .map_err(|e| ProviderError::Local(e.to_string()))?;
    let metadata = if public.google_folder_id.trim().is_empty() {
        json!({ "name": artifact.name, "mimeType": "application/octet-stream" })
    } else {
        json!({ "name": artifact.name, "parents": [public.google_folder_id], "mimeType": "application/octet-stream" })
    };
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(120))
        .build()
        .map_err(|e| ProviderError::Network(e.to_string()))?;
    let session = client
        .post("https://www.googleapis.com/upload/drive/v3/files?uploadType=resumable")
        .header(AUTHORIZATION, format!("Bearer {token}"))
        .header(CONTENT_TYPE, "application/json; charset=UTF-8")
        .header("X-Upload-Content-Type", "application/octet-stream")
        .header("X-Upload-Content-Length", bytes.len().to_string())
        .json(&metadata)
        .send()
        .await
        .map_err(|e| ProviderError::Network(e.to_string()))?;
    if !session.status().is_success() {
        return Err(ProviderError::Rejected(format!(
            "session HTTP {}",
            session.status()
        )));
    }
    let location = session
        .headers()
        .get(LOCATION)
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| ProviderError::Rejected("Drive did not return an upload session".into()))?;
    let uploaded = client
        .put(location)
        .header(AUTHORIZATION, format!("Bearer {token}"))
        .header(CONTENT_TYPE, "application/octet-stream")
        .header(CONTENT_LENGTH, bytes.len().to_string())
        .body(bytes)
        .send()
        .await
        .map_err(|e| ProviderError::Network(e.to_string()))?;
    if !uploaded.status().is_success() {
        return Err(ProviderError::Rejected(format!(
            "upload HTTP {}",
            uploaded.status()
        )));
    }
    Ok("resumable upload completed".into())
}

async fn upload_s3(
    public: &PublicConfig,
    secrets: &SecretConfig,
    artifact: &ArtifactFile,
) -> Result<String, ProviderError> {
    let endpoint = public.s3_endpoint.trim();
    let region = if public.s3_region.trim().is_empty() {
        "us-east-1"
    } else {
        public.s3_region.trim()
    };
    let bucket = public.s3_bucket.trim();
    let access_key = secrets
        .s3_access_key
        .as_deref()
        .ok_or(ProviderError::NotConfigured)?;
    let secret_key = secrets
        .s3_secret_key
        .as_deref()
        .ok_or(ProviderError::NotConfigured)?;
    if endpoint.is_empty() || bucket.is_empty() {
        return Err(ProviderError::NotConfigured);
    }
    let credentials = Credentials::new(access_key, secret_key, None, None, "vaultnest");
    let conf = aws_sdk_s3::config::Builder::new()
        .region(aws_sdk_s3::config::Region::new(region.to_owned()))
        .endpoint_url(endpoint)
        .credentials_provider(SharedCredentialsProvider::new(credentials))
        .force_path_style(public.s3_path_style)
        .build();
    let client = S3Client::from_conf(conf);
    let key = format!("{}/{}", public.s3_prefix.trim_matches('/'), artifact.name);
    let body = ByteStream::from_path(&artifact.path)
        .await
        .map_err(|e| ProviderError::Local(e.to_string()))?;
    client
        .put_object()
        .bucket(bucket)
        .key(&key)
        .content_type("application/octet-stream")
        .body(body)
        .send()
        .await
        .map_err(|e| ProviderError::Rejected(e.to_string()))?;
    Ok(format!("s3://{bucket}/{key}"))
}
