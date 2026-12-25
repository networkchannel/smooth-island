$ErrorActionPreference = "Continue"

$exe = Join-Path $env:LOCALAPPDATA "Programs\Smooth\smooth.exe"
if (Test-Path $exe) {
    & $exe --quit 2>$null | Out-Null
    Start-Sleep -Milliseconds 700
}
Get-Process smooth -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300

if (Test-Path $exe) {
    & $exe --restore 2>$null | Out-Null
}

# Fallback: ensure Explorer taskbar is visible and running.
$note = Join-Path $env:LOCALAPPDATA "Smooth\taskbar.txt"
if (Test-Path $note) {
    Remove-Item $note -Force -ErrorAction SilentlyContinue
}
if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) {
    Start-Process explorer.exe
}
Write-Output "Windows taskbar restored."
