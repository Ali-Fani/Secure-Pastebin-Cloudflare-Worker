const state = { config: null, status: null };
const $ = (id) => document.getElementById(id);
const invoke = async (command, args = {}) => {
  if (window.__TAURI__?.core?.invoke) return window.__TAURI__.core.invoke(command, args);
  throw new Error("VaultNest is not running inside the Tauri desktop shell.");
};

function showToast(message, error = false) {
  const toast = $("toast");
  toast.textContent = message;
  toast.className = `toast show${error ? " error" : ""}`;
  window.clearTimeout(showToast.timer);
  showToast.timer = window.setTimeout(() => { toast.className = "toast"; }, 3400);
}

function setValue(id, value = "") { const element = $(id); if (element) element.value = value ?? ""; }
function setChecked(id, value) { const element = $(id); if (element) element.checked = Boolean(value); }
function setSecretHint(id, saved, label) { const element = $(id); if (!element) return; element.value = ""; element.placeholder = saved ? `${label} saved securely · leave blank to keep` : `Enter ${label}`; }
function formatDate(value) { if (!value) return "No backup yet"; const date = new Date(value); return Number.isNaN(date.getTime()) ? value : date.toLocaleString([], { dateStyle: "medium", timeStyle: "short" }); }
function escapeHtml(value) { return String(value ?? "").replace(/[&<>"']/g, (char) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#039;" }[char])); }

function navigate(view) {
  document.querySelectorAll(".nav-item").forEach((item) => item.classList.toggle("active", item.dataset.view === view));
  document.querySelectorAll(".view").forEach((item) => item.classList.toggle("active-view", item.id === `view-${view}`));
  const titles = { overview: "Your vault, safely nested.", settings: "Settings", destinations: "Destinations", history: "Backup history" };
  $("page-title").textContent = titles[view] || titles.overview;
}

document.querySelectorAll("[data-view]").forEach((item) => item.addEventListener("click", () => navigate(item.dataset.view)));

function fillConfig(config) {
  state.config = config;
  const p = config.public;
  setValue("bw-cli-path", p.bw_cli_path);
  setValue("bw-server-url", p.bw_server_url);
  setValue("bw-email", p.bw_email);
  setSecretHint("bw-password", config.has_bitwarden_password, "master password");
  setSecretHint("backup-passphrase", config.has_backup_passphrase, "backup passphrase");
  setValue("schedule-time", p.schedule_time);
  setChecked("schedule-enabled", p.schedule_enabled);
  setValue("retention-count", p.retention_count);
  setChecked("local-enabled", p.local_enabled);
  setValue("local-path", p.local_path);
  setChecked("telegram-enabled", p.telegram_enabled);
  setSecretHint("telegram-token", config.has_telegram_bot_token, "bot token");
  setValue("telegram-chat-id", p.telegram_chat_id);
  setChecked("s3-enabled", p.s3_enabled);
  setValue("s3-endpoint", p.s3_endpoint);
  setValue("s3-region", p.s3_region);
  setValue("s3-bucket", p.s3_bucket);
  setValue("s3-prefix", p.s3_prefix);
  setChecked("s3-path-style", p.s3_path_style);
  setSecretHint("s3-access-key", config.has_s3_credentials, "access key");
  setSecretHint("s3-secret-key", config.has_s3_credentials, "secret key");
  setChecked("google-enabled", p.google_enabled);
  setValue("google-folder-id", p.google_folder_id);
  setSecretHint("google-refresh-token", config.has_google_refresh_token, "refresh token");
  updateCredentialChecklist(config);
}

function updateCredentialChecklist(config) {
  const checks = [["check-bw", config.has_bitwarden_password], ["check-key", config.has_backup_passphrase], ["check-destination", Boolean(config.public.local_enabled || config.public.telegram_enabled || config.public.s3_enabled || config.public.google_enabled)]];
  checks.forEach(([id, complete]) => { const row = $(id); row.classList.toggle("complete", complete); row.querySelector("span").textContent = complete ? "✓" : "○"; });
  const complete = checks.every(([, value]) => value);
  $("credential-state").textContent = complete ? "Ready for encrypted backup" : "Setup in progress";
}

function readPatch() {
  const p = state.config?.public || {};
  return {
    public: {
      version: 1,
      bw_cli_path: $("bw-cli-path").value.trim() || "bw",
      bw_server_url: $("bw-server-url").value.trim() || "https://vault.bitwarden.com",
      bw_email: $("bw-email").value.trim(),
      schedule_enabled: $("schedule-enabled").checked,
      schedule_time: $("schedule-time").value || "02:30",
      retention_count: Number($("retention-count").value || 14),
      local_enabled: $("local-enabled").checked,
      local_path: $("local-path").value.trim(),
      telegram_enabled: $("telegram-enabled").checked,
      telegram_chat_id: $("telegram-chat-id").value.trim(),
      s3_enabled: $("s3-enabled").checked,
      s3_endpoint: $("s3-endpoint").value.trim(),
      s3_region: $("s3-region").value.trim() || "us-east-1",
      s3_bucket: $("s3-bucket").value.trim(),
      s3_prefix: $("s3-prefix").value.trim() || "vaultnest",
      s3_path_style: $("s3-path-style").checked,
      google_enabled: $("google-enabled").checked,
      google_folder_id: $("google-folder-id").value.trim(),
    },
    bitwarden_password: $("bw-password").value || null,
    backup_passphrase: $("backup-passphrase").value || null,
    telegram_bot_token: $("telegram-token").value || null,
    s3_access_key: $("s3-access-key").value || null,
    s3_secret_key: $("s3-secret-key").value || null,
    google_refresh_token: $("google-refresh-token").value || null,
    previous_public: p,
  };
}

async function saveSettings() {
  const newPass = $("backup-passphrase").value;
  const confirm = $("backup-passphrase-confirm").value;
  if (newPass && newPass !== confirm) throw new Error("Backup passphrase confirmation does not match.");
  if (newPass && newPass.length < 12) throw new Error("Use a backup passphrase of at least 12 characters.");
  const patch = readPatch();
  delete patch.previous_public;
  const saved = await invoke("save_config", { patch });
  fillConfig(saved);
  setValue("backup-passphrase-confirm", "");
  showToast("Settings saved to the Windows credential store.");
}

async function refresh() {
  try {
    const [config, status] = await Promise.all([invoke("load_config"), invoke("get_status")]);
    fillConfig(config);
    state.status = status;
    renderStatus(status);
    renderHistory(status.history || []);
  } catch (error) {
    showToast(error.message || String(error), true);
  }
}

function renderStatus(status) {
  $("next-run").textContent = status.schedule_enabled ? formatDate(status.next_run) : "Paused";
  $("schedule-state").textContent = status.schedule_enabled ? "Daily Windows service schedule" : "Automatic runs are paused";
  $("last-run").textContent = status.last_run ? formatDate(status.last_run.timestamp) : "No backup yet";
  $("last-detail").textContent = status.last_run ? `${status.last_run.status} · ${status.last_run.artifact_bytes.toLocaleString()} bytes` : "Your first run will appear here";
  $("destination-count").textContent = status.configured_destinations;
  $("cli-status").textContent = status.cli_detected ? "Detected" : "Not found";
  $("service-pill").innerHTML = `<i></i>${status.schedule_enabled ? "Service ready" : "Service paused"}`;
}

function renderHistory(entries) {
  const list = $("history-list");
  if (!entries.length) {
    list.innerHTML = `<div class="empty-state"><div>◷</div><h3>No backups recorded yet</h3><p>Run your first backup from the Overview screen.</p></div>`;
    return;
  }
  list.innerHTML = entries.map((entry) => {
    const successes = (entry.destinations || []).filter((item) => item.status === "success").length;
    const count = (entry.destinations || []).length;
    return `<div class="history-row"><div>${escapeHtml(formatDate(entry.timestamp))}<small>${escapeHtml(entry.duration_ms)} ms</small></div><div>${escapeHtml(entry.artifact_name)}<small>${Number(entry.artifact_bytes || 0).toLocaleString()} bytes · ${escapeHtml(entry.checksum.slice(0, 12))}…</small></div><div>${successes}/${count} targets<small>${(entry.destinations || []).map((item) => escapeHtml(item.name)).join(" · ")}</small></div><div><span class="status-badge ${escapeHtml(entry.status)}">${escapeHtml(entry.status)}</span></div></div>`;
  }).join("");
}

async function runBackup() {
  const button = $("run-backup");
  button.disabled = true;
  button.innerHTML = `<span class="button-icon">…</span>Encrypting and uploading`;
  try {
    const result = await invoke("run_backup");
    showToast(result.status === "success" ? "Backup uploaded successfully." : `Backup finished with ${result.status} status.`);
    await refresh();
  } catch (error) {
    showToast(error.message || String(error), true);
  } finally {
    button.disabled = false;
    button.innerHTML = `<span class="button-icon">↥</span>Run backup now`;
  }
}

$("save-settings").addEventListener("click", () => saveSettings().catch((error) => showToast(error.message || String(error), true)));
$("save-destinations").addEventListener("click", () => saveSettings().catch((error) => showToast(error.message || String(error), true)));
$("run-backup").addEventListener("click", runBackup);
$("refresh-button").addEventListener("click", refresh);
$("refresh-history").addEventListener("click", refresh);
refresh();
