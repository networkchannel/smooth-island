param(
    [switch]$RemoveData
)
$ErrorActionPreference = "Continue"

$progDir = Join-Path $env:LOCALAPPDATA "Programs\Smooth"
$dataDir = Join-Path $env:LOCALAPPDATA "Smooth"
$exe = Join-Path $progDir "smooth.exe"

if (Test-Path $exe) {
    & $exe --quit 2>$null | Out-Null
    Start-Sleep -Milliseconds 700
}
Get-Process smooth -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
if (Test-Path $exe) {
    & $exe --restore 2>$null | Out-Null
}

# Remove autostart entry if present.
Remove-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -Name "Smooth" -ErrorAction SilentlyContinue

# Remove Start menu shortcuts.
$programs = [Environment]::GetFolderPath("Programs")
Get-ChildItem -Path $programs -Filter "Smooth*.lnk" -ErrorAction SilentlyContinue | Remove-Item -Force -ErrorAction SilentlyContinue

if (Test-Path $progDir) {
    Remove-Item $progDir -Recurse -Force -ErrorAction SilentlyContinue
}
if ($RemoveData -and (Test-Path $dataDir)) {
    Remove-Item $dataDir -Recurse -Force -ErrorAction SilentlyContinue
}
Write-Output "Smooth uninstalled and Windows taskbar restored."
