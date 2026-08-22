use crate::bitwarden;
use crate::crypto;
use crate::models::{AppStatus, DestinationResult, HistoryEntry};
use crate::providers;
use crate::store::{AppStore, StoreError};
use chrono::{Local, Utc};
use std::time::Instant;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum BackupError {
    #[error("{0}")]
    Store(#[from] StoreError),
    #[error("{0}")]
    Bitwarden(#[from] bitwarden::BitwardenError),
    #[error("{0}")]
    Crypto(#[from] crypto::CryptoError),
    #[error("no backup destination is enabled")]
    NoDestination,
}

pub async fn run_backup(store: &AppStore) -> Result<HistoryEntry, BackupError> {
    let started = Instant::now();
    let (public, secrets) = store.snapshot()?;
    if !public.local_enabled
        && !public.telegram_enabled
        && !public.s3_enabled
        && !public.google_enabled
    {
        return Err(BackupError::NoDestination);
    }
    let passphrase = secrets
        .backup_passphrase
        .as_deref()
        .ok_or(crypto::CryptoError::EmptyPassphrase)?;
    let vault_json = bitwarden::export_json(&public, &secrets, &store.data_dir).await?;
    let staging = store.data_dir.join("staging");
    tokio::fs::create_dir_all(&staging)
        .await
        .map_err(StoreError::from)?;
    let name = format!("vaultnest-{}.vaultnest", Utc::now().format("%Y%m%d-%H%M%S"));
    let artifact_path = staging.join(&name);
    let artifact = crypto::encrypt_to_file(&vault_json, passphrase, &artifact_path)?;
    let destinations = providers::upload_all(&public, &secrets, &artifact).await;
    let success_count = destinations
        .iter()
        .filter(|entry| entry.status == "success")
        .count();
    let status = if success_count == destinations.len() {
        "success"
    } else if success_count > 0 {
        "partial"
    } else {
        "failed"
    };
    let entry = HistoryEntry {
        id: Utc::now()
            .timestamp_nanos_opt()
            .unwrap_or_default()
            .to_string(),
        timestamp: Utc::now().to_rfc3339(),
        status: status.into(),
        artifact_name: artifact.name.clone(),
        artifact_bytes: artifact.bytes,
        checksum: artifact.checksum.clone(),
        duration_ms: started.elapsed().as_millis(),
        destinations,
    };
    store.append_history(entry.clone())?;
    let _ = tokio::fs::remove_file(&artifact_path).await;
    Ok(entry)
}

pub fn status(store: &AppStore) -> Result<AppStatus, BackupError> {
    let public = store.public.lock().map_err(|_| StoreError::Lock)?.clone();
    let history = store.history()?;
    let configured_destinations = [
        public.local_enabled,
        public.telegram_enabled,
        public.s3_enabled,
        public.google_enabled,
    ]
    .iter()
    .filter(|v| **v)
    .count();
    let cli_detected = std::process::Command::new(&public.bw_cli_path)
        .arg("--version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false);
    Ok(AppStatus {
        service_installed: cfg!(windows),
        schedule_enabled: public.schedule_enabled,
        next_run: next_run(&public.schedule_time),
        last_run: history.first().cloned(),
        history,
        cli_detected,
        configured_destinations,
    })
}

fn next_run(time: &str) -> String {
    let now = Local::now();
    let parts: Vec<u32> = time
        .split(':')
        .filter_map(|value| value.parse().ok())
        .collect();
    if parts.len() != 2 || parts[0] > 23 || parts[1] > 59 {
        return "Schedule time needs attention".into();
    }
    let today = now.date_naive().and_hms_opt(parts[0], parts[1], 0).unwrap();
    let scheduled = if today > now.naive_local() {
        today
    } else {
        (now + chrono::Duration::days(1))
            .date_naive()
            .and_hms_opt(parts[0], parts[1], 0)
            .unwrap()
    };
    scheduled
        .and_local_timezone(*now.offset())
        .single()
        .map(|date| date.to_rfc3339())
        .unwrap_or_else(|| "Next run unavailable".into())
}

pub fn destination_results_ok(results: &[DestinationResult]) -> bool {
    !results.is_empty() && results.iter().all(|item| item.status == "success")
}
