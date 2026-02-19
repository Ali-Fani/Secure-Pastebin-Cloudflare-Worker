# Secure Pastebin (PHP Version)

An end-to-end encrypted, zero-knowledge pastebin rewritten in PHP for easy deployment on shared hosting environments. This project is a fork/rewrite of the [Secure-Pastebin-Cloudflare-Worker](https://github.com/Ali-Fani/Secure-Pastebin-Cloudflare-Worker).

## Features

- **End-to-End Encryption**: All encryption and decryption happen in the browser using the Web Crypto API (AES-256-GCM).
- **Zero-Knowledge**: The server never sees the encryption keys or the plain-text content.
- **Shared Hosting Friendly**: Built with pure PHP and file-based storage. No database or complex setup required.
- **Self-Destructing**: Supports "Burn after reading" and configurable expiration times.
- **Password Protection**: Optional extra layer of security using PBKDF2 key derivation.
- **RTL Support**: Full support for Persian, Arabic, Hebrew, and other RTL languages.

## Installation

1. Upload all files to your PHP hosting server.
2. Ensure the `data/` directory is writable by the web server (`chmod 777 data`).
3. Make sure `.htaccess` is supported (Apache with `mod_rewrite` enabled).

## Technical Details

- **Backend**: PHP 7.4+
- **Storage**: SQLite database file (`data/pastebin.sqlite`).
- **Encryption**: AES-256-GCM (Browser-side)
- **Key Derivation**: PBKDF2 with 100,000 iterations (Browser-side)

## Security Note

The encryption key is stored in the URL fragment (after the `#`). This part of the URL is never sent to the server. If you lose the URL, the data is lost forever.

## License

MIT
