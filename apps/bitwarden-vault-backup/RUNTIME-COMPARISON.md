# Lightweight Desktop Runtime Decision

## Findings

Tauri’s official documentation describes a Rust-based native shell that uses the operating system’s web renderer. On Windows, that means WebView2, which is already available on Windows 11. Tauri supports native commands and OS integration while keeping application payloads small.

Electrobun’s official repository lists Windows 11+ as officially supported and is a serious lightweight alternative with a TypeScript/Bun development model. It has a smaller ecosystem and fewer established examples for Windows Service registration, DPAPI bindings, and enterprise-style installer workflows than Tauri.

## Decision

Use **Tauri 2** for the production desktop shell. It is the better fit for a security-sensitive Windows utility because the native side can be implemented in Rust, the UI can remain a polished web frontend, Windows WebView2 is system-provided on Windows 11, and the final application does not ship a second Chromium runtime. The backup engine and Windows service remain separate from the GUI so the service can run without opening the UI.

Electrobun remains a viable future alternative if the project prioritizes TypeScript-only development over the Rust native layer. It is not selected for this first implementation because the service and credential-store boundary is more important than minimizing Rust usage.

## Consequence for the existing scaffold

The Electron package manifest and Electron-specific entrypoint are obsolete. The project should be converted to a Tauri 2 layout with a Rust native layer, a `ui/` frontend, and a standalone Node-free service/backup implementation written in Rust. Node modules used only for Electron and Node AWS clients should be removed; Rust crates or direct HTTPS implementations should provide the required functionality.
