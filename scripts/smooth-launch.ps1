param(
    [ValidateSet("normal", "try")]
    [string]$Mode = "normal"
)
$ErrorActionPreference = "Stop"

$exe = Join-Path $env:LOCALAPPDATA "Programs\Smooth\smooth.exe"
if (-not (Test-Path $exe)) {
    throw "smooth.exe not found at $exe"
}

$argList = if ($Mode -eq "try") { "--try" } else { "" }
$taskName = "SmoothUserLaunch"

# Launch detached from any shell Job Object so Smooth stays alive after the terminal exits.
try {
    $action = if ($argList) {
        New-ScheduledTaskAction -Execute $exe -Argument $argList
    } else {
        New-ScheduledTaskAction -Execute $exe
    }
    $principal = New-ScheduledTaskPrincipal -UserId "$env:USERDOMAIN\$env:USERNAME" -LogonType Interactive
    Register-ScheduledTask -TaskName $taskName -Action $action -Principal $principal -Force | Out-Null
    Start-ScheduledTask -TaskName $taskName
    Start-Sleep -Milliseconds 900
    Unregister-ScheduledTask -TaskName $taskName -Confirm:$false -ErrorAction SilentlyContinue | Out-Null
} catch {
    $cmd = if ($argList) { "`"$exe`" $argList" } else { "`"$exe`"" }
    Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{ CommandLine = $cmd } | Out-Null
}
