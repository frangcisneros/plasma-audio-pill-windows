param(
    [string]$Source = (Join-Path $PSScriptRoot "..\target\release\FluentFlyoutNative.exe")
)
$ErrorActionPreference = "Stop"
if (-not (Test-Path $Source)) {
    $alt = Join-Path $PSScriptRoot "..\dist\FluentFlyoutNative.exe"
    if (Test-Path $alt) { $Source = $alt } else { throw "No se encontro FluentFlyoutNative.exe. Compila con: cargo build --release" }
}
$destDir = Join-Path $env:LOCALAPPDATA "Programs\FluentFlyoutNative"
New-Item -ItemType Directory -Force $destDir | Out-Null
$dest = Join-Path $destDir "FluentFlyoutNative.exe"

Get-Process -Name FluentFlyoutNative -ErrorAction SilentlyContinue | Stop-Process -Force
Get-Process -Name FluentFlyout -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 400
Copy-Item $Source $dest -Force

$runKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run"
$old = (Get-ItemProperty -Path $runKey -Name "FluentFlyout" -ErrorAction SilentlyContinue).FluentFlyout
if ($old) {
    Set-Content -Path (Join-Path $destDir "legacy-run-value.txt") -Value $old -Encoding UTF8
    Remove-ItemProperty -Path $runKey -Name "FluentFlyout" -ErrorAction SilentlyContinue
}
Set-ItemProperty -Path $runKey -Name "FluentFlyoutNative" -Value ('"' + $dest + '"')

Start-Process -FilePath $dest
Write-Host "Instalado en: $dest"
Write-Host "Inicio automatico: FluentFlyoutNative -> $dest"
if ($old) { Write-Host "Valor antiguo FluentFlyout guardado en legacy-run-value.txt y retirado del inicio automatico." }
