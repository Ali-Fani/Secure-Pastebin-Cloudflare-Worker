use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicConfig {
    pub version: u32,
    pub bw_cli_path: String,
    pub bw_server_url: String,
    pub bw_email: String,
    pub schedule_enabled: bool,
    pub schedule_time: String,
    pub retention_count: u32,
    pub local_enabled: bool,
    pub local_path: String,
    pub telegram_enabled: bool,
    pub telegram_chat_id: String,
    pub s3_enabled: bool,
    pub s3_endpoint: String,
    pub s3_region: String,
    pub s3_bucket: String,
    pub s3_prefix: String,
    pub s3_path_style: bool,
    pub google_enabled: bool,
    pub google_folder_id: String,
}

impl Default for PublicConfig {
    fn default() -> Self {
        Self {
            version: 1,
            bw_cli_path: "bw".into(),
            bw_server_url: "https://vault.bitwarden.com".into(),
            bw_email: String::new(),
            schedule_enabled: true,
            schedule_time: "02:30".into(),
            retention_count: 14,
            local_enabled: true,
            local_path: String::new(),
            telegram_enabled: false,
            telegram_chat_id: String::new(),
            s3_enabled: false,
            s3_endpoint: String::new(),
            s3_region: "us-east-1".into(),
            s3_bucket: String::new(),
            s3_prefix: "vaultnest".into(),
            s3_path_style: false,
            google_enabled: false,
            google_folder_id: String::new(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct SecretConfig {
    pub bitwarden_password: Option<String>,
    pub backup_passphrase: Option<String>,
    pub telegram_bot_token: Option<String>,
    pub s3_access_key: Option<String>,
    pub s3_secret_key: Option<String>,
    pub google_refresh_token: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigEnvelope {
    pub public: PublicConfig,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ConfigPatch {
    pub public: PublicConfig,
    pub bitwarden_password: Option<String>,
    pub backup_passphrase: Option<String>,
    pub telegram_bot_token: Option<String>,
    pub s3_access_key: Option<String>,
    pub s3_secret_key: Option<String>,
    pub google_refresh_token: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct UiConfig {
    pub public: PublicConfig,
    pub has_bitwarden_password: bool,
    pub has_backup_passphrase: bool,
    pub has_telegram_bot_token: bool,
    pub has_s3_credentials: bool,
    pub has_google_refresh_token: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DestinationResult {
    pub name: String,
    pub status: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: String,
    pub timestamp: String,
    pub status: String,
    pub artifact_name: String,
    pub artifact_bytes: u64,
    pub checksum: String,
    pub duration_ms: u128,
    pub destinations: Vec<DestinationResult>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AppStatus {
    pub service_installed: bool,
    pub schedule_enabled: bool,
    pub next_run: String,
    pub last_run: Option<HistoryEntry>,
    pub history: Vec<HistoryEntry>,
    pub cli_detected: bool,
    pub configured_destinations: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncryptedArtifact {
    pub format: String,
    pub version: u32,
    pub algorithm: String,
    pub kdf: String,
    pub kdf_params: HashMap<String, u32>,
    pub salt: String,
    pub iv: String,
    pub aad: String,
    pub ciphertext: String,
    pub tag: String,
    pub created_at: String,
    pub source: String,
}

#[derive(Debug, Clone)]
pub struct ArtifactFile {
    pub name: String,
    pub path: std::path::PathBuf,
    pub bytes: u64,
    pub checksum: String,
}
