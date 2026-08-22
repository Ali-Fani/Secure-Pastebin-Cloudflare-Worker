# VaultNest

VaultNest is a lightweight Windows 11 desktop utility for taking daily encrypted backups of a Bitwarden vault. It uses a Tauri native shell with the Windows WebView2 runtime instead of shipping a second Chromium runtime. The user interface is a static frontend, while the backup engine and scheduled runner are implemented in Rust.

> **Important:** VaultNest is a backup tool, not a replacement for Bitwarden’s own export and recovery documentation. Test a restore procedure with a non-production copy before relying on any backup destination.

## What is implemented

| Area | Behavior |
| --- | --- |
| Bitwarden export | Invokes the Bitwarden CLI with `BW_PASSWORD` supplied only to the child process, unlocks a short-lived session, exports JSON, and locks the session afterward. |
| Backup encryption | Derives a 256-bit key from a separate backup passphrase using scrypt and encrypts the raw export with AES-256-GCM, a random salt, a random nonce, authenticated metadata, and a SHA-256 checksum. |
| Credential storage | Stores passwords and tokens through the operating-system keyring. The UI never receives existing secret values; blank secret fields preserve the saved values. |
| Local folder | Copies the encrypted `.vaultnest` artifact atomically and applies local retention cleanup. |
| Telegram | Uploads the encrypted artifact as a document using the Bot API. The UI warns that Telegram is intended for smaller artifacts. |
| S3-compatible storage | Uploads via HTTPS `PutObject` with AWS Signature Version 4-compatible credentials and endpoint/path-style support. |
| Google Drive | Uses a resumable Drive upload session and an OAuth refresh token. |
| Automation | Runs once daily at the selected local time through a separate runner process that can be installed as a Windows service. |
| Audit trail | Stores only redacted metadata such as timestamps, sizes, checksums, provider statuses, and duration. |

## Build prerequisites

A development machine needs Rust 1.80 or newer, a current stable Node.js installation for project scripts, and the Tauri prerequisites for the host operating system. Windows 11 provides the WebView2 runtime used by Tauri. The final Windows installer and service binary should be built on Windows or in a Windows CI runner so native Windows service registration and code signing can be validated.

The project is contained in `apps/bitwarden-vault-backup/` within the selected repository. The original Secure Pastebin worker remains unchanged.

## Development

From this directory, run:

```powershell
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml
cargo tauri dev --manifest-path src-tauri/Cargo.toml
```

The UI can be opened as a normal static page for visual work, but IPC-backed settings and backup actions require the Tauri shell.

## Windows release build

Build the GUI and service binary separately so the service can run without a visible window:

```powershell
cargo build --release --manifest-path src-tauri/Cargo.toml --bin vaultnest-service
cargo tauri build --manifest-path src-tauri/Cargo.toml
```

Copy `src-tauri\target\release\vaultnest-service.exe` next to the packaged `scripts\install-service.ps1`, open PowerShell as an administrator, and run:

```powershell
Set-ExecutionPolicy -Scope Process Bypass
.\scripts\install-service.ps1 -Action Install
```

The installer asks for the Windows account password because the service needs to run under the same user account that owns the credential-store entries and Bitwarden CLI profile. To remove it later, run:

```powershell
.\scripts\install-service.ps1 -Action Uninstall
```

## First-run configuration

Open VaultNest and complete the Bitwarden connection, encryption, and destination sections. Set the path to `bw.exe` if it is not on `PATH`, set the account email and master password, choose a backup passphrase of at least twelve characters, and confirm it. The backup passphrase is independent of the Bitwarden master password; losing it makes the encrypted artifacts unrecoverable.

The Bitwarden CLI must already be authenticated to the desired account. For API-key or SSO-based accounts, authenticate with the Bitwarden CLI first, then configure the master-password field only if the account’s unlock flow supports it. VaultNest intentionally does not put a password in command-line arguments or a persistent plaintext password file.

Enable a local folder whenever possible. A cloud provider can fail, revoke credentials, or change limits; keeping two different destinations is safer than relying on one transport. A successful run is recorded as `success` only when every enabled destination succeeds. Runs with mixed provider results are recorded as `partial`.

## Artifact recovery

Each artifact is a self-contained JSON envelope with a `.vaultnest` extension. The envelope contains the algorithm version, scrypt parameters, salt, nonce, authenticated metadata, ciphertext, authentication tag, creation time, and source marker. The current build includes the encryption and decryption primitives and round-trip tests. A dedicated restore workflow should be added before using the application for production recovery; until then, treat the artifact as a protected export that must be decrypted through a trusted recovery utility.

## Security boundaries

The application is local-first: no configuration or vault data is sent to a VaultNest server. Only the encrypted artifact is sent to enabled providers. The GUI never displays saved secret values, the history log is redacted, and the temporary encrypted staging file is removed after provider uploads complete. The operating-system keyring protects stored secrets; do not enable or use a plaintext fallback in a production build.

## Research references

The implementation follows the documented Bitwarden CLI export and unlock model, Tauri’s system-webview architecture, Telegram’s document-upload API, and Google Drive’s resumable upload flow.

1. [Bitwarden Password Manager CLI](https://bitwarden.com/help/cli/) — export formats, `--raw`, `--passwordenv`, session handling, and `BW_SESSION`.
2. [Tauri 2.0](https://v2.tauri.app/) — native shell and system webview model.
3. [Telegram Bot API](https://core.telegram.org/bots/api) — `sendDocument` endpoint and multipart upload behavior.
4. [Google Drive API: Upload file data](https://developers.google.com/workspace/drive/api/guides/manage-uploads) — simple, multipart, and resumable upload flows.
5. [Amazon S3: PutObject](https://docs.aws.amazon.com/AmazonS3/latest/API/API_PutObject.html) — object upload semantics used by S3-compatible services.
