param([switch]$RemoveSettings)
Get-Process -Name FluentFlyoutNative -ErrorAction SilentlyContinue | Stop-Process -Force
Remove-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -Name "FluentFlyoutNative" -ErrorAction SilentlyContinue
$destDir = Join-Path $env:LOCALAPPDATA "Programs\FluentFlyoutNative"
Remove-Item -Recurse -Force $destDir -ErrorAction SilentlyContinue
if ($RemoveSettings) {
    Remove-Item -Recurse -Force (Join-Path $env:APPDATA "FluentFlyout") -ErrorAction SilentlyContinue
}
Write-Host "FluentFlyoutNative desinstalado."
