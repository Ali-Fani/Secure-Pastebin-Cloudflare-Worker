#requires -Version 5.1
[CmdletBinding()]
param(
  [ValidateSet("Install", "Uninstall")]
  [string]$Action = "Install"
)

$ErrorActionPreference = "Stop"
$serviceName = "VaultNestService"
$displayName = "VaultNest Encrypted Backup Service"
$servicePath = Join-Path $PSScriptRoot "..\vaultnest-service.exe"
$servicePath = [System.IO.Path]::GetFullPath($servicePath)

if ($Action -eq "Uninstall") {
  $existing = Get-Service -Name $serviceName -ErrorAction SilentlyContinue
  if ($existing) {
    if ($existing.Status -ne "Stopped") { Stop-Service -Name $serviceName -Force -ErrorAction SilentlyContinue }
    sc.exe delete $serviceName | Out-Null
    Write-Host "VaultNest service removed."
  } else {
    Write-Host "VaultNest service is not installed."
  }
  exit 0
}

if (-not (Test-Path $servicePath)) {
  throw "Missing $servicePath. Build the service binary with: cargo build --release --manifest-path src-tauri/Cargo.toml --bin vaultnest-service, then copy target\release\vaultnest-service.exe next to this script."
}

$existing = Get-Service -Name $serviceName -ErrorAction SilentlyContinue
if ($existing) {
  if ($existing.Status -ne "Stopped") { Stop-Service -Name $serviceName -Force -ErrorAction SilentlyContinue }
  sc.exe delete $serviceName | Out-Null
  Start-Sleep -Milliseconds 500
}

Write-Host "The service must run as your Windows user so it can access the same credential vault as the GUI."
$credential = Get-Credential -UserName "$env:USERDOMAIN\$env:USERNAME" -Message "Enter the Windows account password for the VaultNest service"
New-Service -Name $serviceName -BinaryPathName ('"{0}"' -f $servicePath) -DisplayName $displayName -Description "Runs encrypted Bitwarden backups on the configured schedule." -StartupType Automatic -Credential $credential | Out-Null
sc.exe failure $serviceName reset= 86400 actions= restart/60000/restart/60000/none/ | Out-Null
Start-Service -Name $serviceName
Write-Host "VaultNest service installed and started."
