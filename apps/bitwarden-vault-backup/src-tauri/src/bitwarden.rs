use crate::models::{PublicConfig, SecretConfig};
use std::path::Path;
use std::time::Duration;
use thiserror::Error;
use tokio::process::Command;
use tokio::time::timeout;

#[derive(Debug, Error)]
pub enum BitwardenError {
    #[error("Bitwarden master password is not configured")]
    MissingPassword,
    #[error("Bitwarden CLI is not configured")]
    MissingCli,
    #[error("Bitwarden CLI timed out")]
    Timeout,
    #[error("Bitwarden CLI failed: {0}")]
    Command(String),
    #[error("Bitwarden returned invalid JSON")]
    InvalidJson,
}

pub async fn export_json(
    public: &PublicConfig,
    secrets: &SecretConfig,
    data_dir: &Path,
) -> Result<Vec<u8>, BitwardenError> {
    let password = secrets
        .bitwarden_password
        .as_deref()
        .ok_or(BitwardenError::MissingPassword)?;
    if public.bw_cli_path.trim().is_empty() {
        return Err(BitwardenError::MissingCli);
    }
    let cli_profile = data_dir.join("bitwarden-cli");
    tokio::fs::create_dir_all(&cli_profile)
        .await
        .map_err(|e| BitwardenError::Command(e.to_string()))?;
    let config_args = vec![
        "config".to_string(),
        "server".to_string(),
        public.bw_server_url.clone(),
    ];
    let configured = run_cli(
        &public.bw_cli_path,
        &cli_profile,
        &config_args,
        None,
        Duration::from_secs(20),
    )
    .await?;
    if !configured.status.success() {
        return Err(BitwardenError::Command(redact_cli_error(
            &configured.stderr,
        )));
    }

    let unlock_args = vec![
        "unlock".into(),
        "--passwordenv".into(),
        "BW_PASSWORD".into(),
        "--raw".into(),
    ];
    let unlocked = run_cli(
        &public.bw_cli_path,
        &cli_profile,
        &unlock_args,
        Some(("BW_PASSWORD", password)),
        Duration::from_secs(60),
    )
    .await?;
    if !unlocked.status.success() {
        return Err(BitwardenError::Command(redact_cli_error(&unlocked.stderr)));
    }
    let session = String::from_utf8_lossy(&unlocked.stdout).trim().to_string();
    if session.is_empty() {
        return Err(BitwardenError::Command(
            "Bitwarden returned an empty session".into(),
        ));
    }

    let export_args = vec![
        "export".into(),
        "--raw".into(),
        "--format".into(),
        "json".into(),
        "--session".into(),
        session.clone(),
    ];
    let exported = run_cli(
        &public.bw_cli_path,
        &cli_profile,
        &export_args,
        None,
        Duration::from_secs(90),
    )
    .await;
    let lock_args = vec!["lock".into(), "--session".into(), session];
    let _ = run_cli(
        &public.bw_cli_path,
        &cli_profile,
        &lock_args,
        None,
        Duration::from_secs(20),
    )
    .await;
    let exported = exported?;
    if !exported.status.success() {
        return Err(BitwardenError::Command(redact_cli_error(&exported.stderr)));
    }
    if serde_json::from_slice::<serde_json::Value>(&exported.stdout).is_err() {
        return Err(BitwardenError::InvalidJson);
    }
    Ok(exported.stdout)
}

struct Output {
    status: std::process::ExitStatus,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

async fn run_cli(
    cli: &str,
    profile: &Path,
    args: &[String],
    secret: Option<(&str, &str)>,
    limit: Duration,
) -> Result<Output, BitwardenError> {
    let mut command = Command::new(cli);
    command.args(args).env("BITWARDENCLI_APPDATA_DIR", profile);
    if let Some((name, value)) = secret {
        command.env(name, value);
    }
    let output = timeout(limit, command.output())
        .await
        .map_err(|_| BitwardenError::Timeout)?
        .map_err(|e| BitwardenError::Command(e.to_string()))?;
    Ok(Output {
        status: output.status,
        stdout: output.stdout,
        stderr: output.stderr,
    })
}

fn redact_cli_error(bytes: &[u8]) -> String {
    let message = String::from_utf8_lossy(bytes);
    let cleaned = message.replace(['\n', '\r'], " ");
    if cleaned.len() > 300 {
        cleaned[..300].to_string()
    } else {
        cleaned
    }
}
