use crate::models::{
    ConfigEnvelope, ConfigPatch, HistoryEntry, PublicConfig, SecretConfig, UiConfig,
};
use directories::ProjectDirs;
use keyring::Entry;
use serde_json::json;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use thiserror::Error;

const KEYRING_SERVICE: &str = "com.ali.vaultnest";
const SECRET_KEYS: [&str; 6] = [
    "bitwarden_password",
    "backup_passphrase",
    "telegram_bot_token",
    "s3_access_key",
    "s3_secret_key",
    "google_refresh_token",
];

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("could not locate the application data directory")]
    NoDataDirectory,
    #[error("could not read settings: {0}")]
    Read(#[from] std::io::Error),
    #[error("could not parse settings: {0}")]
    Parse(#[from] serde_json::Error),
    #[error("secure credential storage failed: {0}")]
    Keyring(String),
    #[error("settings lock is poisoned")]
    Lock,
}

pub struct AppStore {
    pub data_dir: PathBuf,
    pub public: Mutex<PublicConfig>,
    pub secrets: Mutex<SecretConfig>,
}

impl AppStore {
    pub fn load() -> Result<Self, StoreError> {
        let data_dir = data_dir()?;
        fs::create_dir_all(&data_dir)?;
        let config_path = data_dir.join("config.json");
        let public = if config_path.exists() {
            let bytes = fs::read(&config_path)?;
            serde_json::from_slice::<ConfigEnvelope>(&bytes)?.public
        } else {
            PublicConfig::default()
        };
        let secrets = load_secrets()?;
        Ok(Self {
            data_dir,
            public: Mutex::new(public),
            secrets: Mutex::new(secrets),
        })
    }

    pub fn ui_config(&self) -> Result<UiConfig, StoreError> {
        let public = self.public.lock().map_err(|_| StoreError::Lock)?.clone();
        let secrets = self.secrets.lock().map_err(|_| StoreError::Lock)?.clone();
        Ok(UiConfig {
            public,
            has_bitwarden_password: secrets.bitwarden_password.is_some(),
            has_backup_passphrase: secrets.backup_passphrase.is_some(),
            has_telegram_bot_token: secrets.telegram_bot_token.is_some(),
            has_s3_credentials: secrets.s3_access_key.is_some() && secrets.s3_secret_key.is_some(),
            has_google_refresh_token: secrets.google_refresh_token.is_some(),
        })
    }

    pub fn snapshot(&self) -> Result<(PublicConfig, SecretConfig), StoreError> {
        let public = self.public.lock().map_err(|_| StoreError::Lock)?.clone();
        let secrets = self.secrets.lock().map_err(|_| StoreError::Lock)?.clone();
        Ok((public, secrets))
    }

    pub fn save_patch(&self, patch: ConfigPatch) -> Result<UiConfig, StoreError> {
        {
            let mut public = self.public.lock().map_err(|_| StoreError::Lock)?;
            *public = patch.public.clone();
            let envelope = ConfigEnvelope {
                public: public.clone(),
            };
            atomic_write(
                &self.data_dir.join("config.json"),
                serde_json::to_vec_pretty(&envelope)?,
            )?;
        }
        {
            let mut secrets = self.secrets.lock().map_err(|_| StoreError::Lock)?;
            update_secret(
                &mut secrets.bitwarden_password,
                "bitwarden_password",
                patch.bitwarden_password,
            )?;
            update_secret(
                &mut secrets.backup_passphrase,
                "backup_passphrase",
                patch.backup_passphrase,
            )?;
            update_secret(
                &mut secrets.telegram_bot_token,
                "telegram_bot_token",
                patch.telegram_bot_token,
            )?;
            update_secret(
                &mut secrets.s3_access_key,
                "s3_access_key",
                patch.s3_access_key,
            )?;
            update_secret(
                &mut secrets.s3_secret_key,
                "s3_secret_key",
                patch.s3_secret_key,
            )?;
            update_secret(
                &mut secrets.google_refresh_token,
                "google_refresh_token",
                patch.google_refresh_token,
            )?;
        }
        self.ui_config()
    }

    pub fn history(&self) -> Result<Vec<HistoryEntry>, StoreError> {
        let path = self.data_dir.join("history.json");
        if !path.exists() {
            return Ok(Vec::new());
        }
        let bytes = fs::read(path)?;
        Ok(serde_json::from_slice(&bytes).unwrap_or_default())
    }

    pub fn append_history(&self, entry: HistoryEntry) -> Result<(), StoreError> {
        let mut history = self.history()?;
        history.insert(0, entry);
        history.truncate(100);
        atomic_write(
            &self.data_dir.join("history.json"),
            serde_json::to_vec_pretty(&history)?,
        )
    }
}

fn data_dir() -> Result<PathBuf, StoreError> {
    if let Ok(custom) = std::env::var("VAULTNEST_DATA_DIR") {
        return Ok(PathBuf::from(custom));
    }
    ProjectDirs::from("com", "Ali", "VaultNest")
        .map(|dirs| dirs.data_local_dir().to_path_buf())
        .ok_or(StoreError::NoDataDirectory)
}

fn entry(key: &str) -> Result<Entry, StoreError> {
    Entry::new(KEYRING_SERVICE, key).map_err(|e| StoreError::Keyring(e.to_string()))
}

fn load_secrets() -> Result<SecretConfig, StoreError> {
    let mut values = Vec::new();
    for key in SECRET_KEYS {
        let value = entry(key)?.get_password().ok().filter(|v| !v.is_empty());
        values.push(value);
    }
    Ok(SecretConfig {
        bitwarden_password: values[0].clone(),
        backup_passphrase: values[1].clone(),
        telegram_bot_token: values[2].clone(),
        s3_access_key: values[3].clone(),
        s3_secret_key: values[4].clone(),
        google_refresh_token: values[5].clone(),
    })
}

fn update_secret(
    slot: &mut Option<String>,
    key: &str,
    requested: Option<String>,
) -> Result<(), StoreError> {
    let Some(value) = requested else {
        return Ok(());
    };
    let credential = entry(key)?;
    if value.trim().is_empty() {
        let _ = credential.delete_credential();
        *slot = None;
    } else {
        credential
            .set_password(&value)
            .map_err(|e| StoreError::Keyring(e.to_string()))?;
        *slot = Some(value);
    }
    Ok(())
}

fn atomic_write(path: &Path, bytes: Vec<u8>) -> Result<(), StoreError> {
    let temp = path.with_extension("tmp");
    let mut file = fs::File::create(&temp)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    fs::rename(temp, path)?;
    Ok(())
}

pub fn redacted_health(store: &AppStore) -> Result<serde_json::Value, StoreError> {
    let config = store.ui_config()?;
    Ok(json!({
        "dataDir": store.data_dir,
        "credentials": {
            "bitwarden": config.has_bitwarden_password,
            "encryption": config.has_backup_passphrase,
            "telegram": config.has_telegram_bot_token,
            "s3": config.has_s3_credentials,
            "googleDrive": config.has_google_refresh_token,
        }
    }))
}
