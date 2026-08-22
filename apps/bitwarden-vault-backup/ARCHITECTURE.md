# VaultNest — Secure Bitwarden Backup Architecture

## Product shape

VaultNest is a Windows 11 desktop utility with two cooperating processes. The desktop process provides the local GUI, tray behavior, setup wizard, provider testing, manual backup controls, and backup history. A separate background runner performs the daily backup independently of the GUI. On Windows, the installer registers the runner as a native service through the `node-windows` service wrapper; the runner can also be launched directly in development.

The existing Secure Pastebin worker remains untouched. This application lives under `apps/bitwarden-vault-backup/` as a distinct product with its own package and release artifact.

## Data flow

1. The runner loads the user configuration from `%PROGRAMDATA%\\VaultNest\\config.json` and decrypts secrets using Windows DPAPI with the current user scope. In development or on non-Windows systems, an explicit development fallback is available but is visibly marked as insecure and must never be used for production credentials.
2. The runner invokes the Bitwarden CLI with `BW_PASSWORD` and `BITWARDENCLI_APPDATA_DIR` provided only in the child-process environment. It never places the master password or session key in command-line arguments, logs, or persistent plaintext files.
3. It runs `bw unlock --passwordenv BW_PASSWORD --raw` to obtain a short-lived session key, then runs `bw export --raw --format json --session <session>` and captures the JSON in memory. The export is parsed only to validate JSON and normalize UTF-8; it is not written to disk.
4. The raw vault JSON is encrypted locally with AES-256-GCM. The encryption key is derived from the user-provided backup passphrase using `scrypt` with a random 16-byte salt. Each artifact has a random 12-byte nonce, authenticated metadata, versioning, creation time, and a SHA-256 checksum of the ciphertext envelope.
5. The encrypted artifact is streamed or written as a short-lived encrypted file under the application data directory with restrictive permissions. The plaintext never touches disk. After provider uploads complete, the encrypted staging file is securely deleted where the platform allows it.
6. The runner uploads the artifact independently to every enabled destination. Provider failures are isolated: one failed destination does not prevent successful destinations from completing, and the final run status records per-provider results.
7. The runner appends a redacted history record containing timestamp, artifact size, checksum, duration, and destination statuses. Secrets, vault contents, and access tokens never enter the history log.

## Encrypted artifact format

The artifact is UTF-8 JSON with the following shape, where `ciphertext` and `tag` are base64-encoded:

```json
{
  "format": "vaultnest",
  "version": 1,
  "algorithm": "aes-256-gcm",
  "kdf": "scrypt",
  "kdfParams": { "N": 32768, "r": 8, "p": 1 },
  "salt": "base64",
  "iv": "base64",
  "aad": "base64",
  "ciphertext": "base64",
  "tag": "base64",
  "createdAt": "ISO-8601",
  "source": "bitwarden-cli-json"
}
```

The AAD covers stable metadata such as format, version, algorithm, and creation time, so tampering causes authenticated decryption failure. A separate SHA-256 digest is displayed in the UI for integrity checks and deduplication; it is not used as a security primitive.

## Credential handling

The GUI uses IPC rather than exposing Node capabilities to the renderer. Sensitive fields are sent to the main process only when the user saves or tests settings. The main process stores secrets in a DPAPI-protected JSON record. The renderer receives only masked placeholders and non-sensitive status values. The application does not send credentials to a remote server.

The backup passphrase is independent of the Bitwarden master password. The GUI requires confirmation before saving it and makes clear that losing it makes every encrypted backup unrecoverable. Recovery is performed by importing the `.vaultnest` artifact and entering the same backup passphrase; a restore workflow is planned as the next extension.

## Providers

| Provider | Stored configuration | Upload behavior |
| --- | --- | --- |
| Local folder | Folder path | Atomic copy/rename into the configured directory; retention cleanup is local and opt-in. |
| Telegram | Bot token, chat ID | `sendDocument` multipart upload with the artifact as a document and a concise caption. The UI displays a large-file warning. |
| S3-compatible | Endpoint, region, bucket, access key, secret key, prefix, path-style toggle | HTTPS `PutObject`; provider adapter supports any AWS Signature V4-compatible endpoint. |
| Google Drive | OAuth refresh token, folder ID | Resumable upload through Drive API; OAuth token acquisition is a GUI step and the refresh token is stored in DPAPI. |

Provider modules implement a common interface: `validate(config)`, `upload(file, metadata)`, and `describe()`. No provider gets access to the Bitwarden password or backup passphrase.

## Scheduling and reliability

The default schedule is once per day at a user-selected local time. The runner persists the last successful run and next scheduled run. It retries transient provider errors with exponential backoff, never retries authentication failures indefinitely, and supports a manual run that shares the same execution path. If the computer was asleep at the planned time, the runner performs one catch-up run after startup and avoids duplicate runs for the same calendar date.

## Windows packaging

The release target is a per-user Windows 11 installer created with Electron Builder. The installer includes the Electron GUI, runner code, Bitwarden CLI binary placeholder/download guidance, service installation scripts, and a README. Because service registration and code-signing require a real Windows environment, CI or a Windows release machine must perform the final signed build. The Linux development environment validates the JavaScript modules, UI, artifact format, and provider request construction.
