# Bitwarden Backup Research

## Repository assessment

The selected repository is a Cloudflare Worker-based encrypted pastebin. It uses browser-side AES-256-GCM for messages and Cloudflare KV for ciphertext storage. It is not a Windows desktop/service application, so the backup product should be added as a separate application directory rather than replacing the existing worker.

## Bitwarden CLI facts (official documentation)

The Bitwarden CLI supports `bw unlock --passwordenv <ENV>` to read the master password from a child-process environment variable and return a session key. It also supports `--passwordfile`, but the official documentation warns that the file must be access-restricted; the planned app should avoid a persistent plaintext password file.

The CLI uses `BW_SESSION` for subsequent vault commands. The export command supports `--raw`, `--format json`, `--format encrypted_json`, `--format zip` (including attachments), `--password` for encrypted JSON exports, and `--output <path>`. The backup app should prefer raw JSON captured through a pipe or temporary memory/file handling, then apply its own authenticated encryption before upload. Temporary plaintext exports must be deleted and the app must never log passwords, session keys, or vault JSON.

## Destination facts

Telegram's official Bot API exposes `sendDocument` for multipart document uploads. The backup UI should show a provider-specific size warning and treat Telegram as a convenience destination rather than the only copy for large vault exports.

Google Drive's official API supports simple, multipart, and resumable uploads; the Drive provider should use resumable upload for robustness.

S3-compatible object stores support `PutObject` and multipart upload. The S3 provider should accept endpoint, region, bucket, access key, secret key, prefix, and path-style options, and use TLS by default.
