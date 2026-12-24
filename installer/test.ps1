$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)

$app = "$env:LOCALAPPDATA\Programs\Mochipill"
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$shortcut = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Mochipill.lnk"
$setup = (Resolve-Path dist\mochipill-setup.exe).Path
$silent = '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART'

function Confirm-That($what, $ok) {
    if (-not $ok) { throw "FAILED: $what" }
    Write-Host "ok: $what"
}
function Invoke-Setup($file, $arguments) {
    $p = Start-Process $file -ArgumentList $arguments -PassThru
    if (-not $p.WaitForExit(60000)) { throw "$file did not finish." }
    $p.ExitCode
}
function Get-FileVersion($file) {
    $raw = (Get-Item $file).VersionInfo.FileVersionRaw
    "$($raw.Major).$($raw.Minor).$($raw.Build)"
}
function Get-Startup { (Get-ItemProperty $run -ErrorAction SilentlyContinue).Mochipill }

if ((Test-Path $app) -or (Get-Process mochipill -ErrorAction SilentlyContinue)) {
    throw 'Mochipill is already installed or running here.'
}

$version = (cargo metadata --no-deps --format-version 1 | ConvertFrom-Json).packages[0].version
Confirm-That "setup file shows version $version" ((Get-FileVersion $setup) -eq $version)
Confirm-That 'setup succeeds' ((Invoke-Setup $setup $silent) -eq 0)
Confirm-That 'files are installed' ((Test-Path "$app\mochipill.exe") -and (Test-Path "$app\mochipill.ico"))
Confirm-That "installed app shows version $version" ((Get-FileVersion "$app\mochipill.exe") -eq $version)
Confirm-That 'Start menu shortcut exists' (Test-Path $shortcut)
Confirm-That 'startup entry points to the app' ((Get-Startup) -eq "`"$app\mochipill.exe`"")

$first = Start-Process "$app\mochipill.exe" -PassThru
Start-Sleep 5
Confirm-That 'the installed app keeps running' (-not $first.HasExited)

Confirm-That 'updating a running app succeeds' ((Invoke-Setup $setup $silent) -eq 0)
Confirm-That 'the update closed the running app' $first.WaitForExit(1000)

Confirm-That 'a silent install does not start the app' (-not (Get-Process mochipill -ErrorAction SilentlyContinue))
$old = Start-Process "$app\mochipill.exe" -PassThru
Start-Sleep 3
Confirm-That 'self-update succeeds' ((Invoke-Setup $setup ($silent + '/RELAUNCH=1')) -eq 0)
Confirm-That 'self-update closed the old copy' $old.WaitForExit(1000)
Start-Sleep 3
$new = Get-Process mochipill -ErrorAction SilentlyContinue
Confirm-That 'self-update opened the new copy' (@($new).Count -eq 1 -and $new.Path -eq "$app\mochipill.exe")
Stop-Process $new
$new.WaitForExit(5000) | Out-Null

$second = Start-Process "$app\mochipill.exe" -PassThru
Start-Sleep 3
Confirm-That 'uninstall succeeds' ((Invoke-Setup "$app\unins000.exe" $silent) -eq 0)
Confirm-That 'uninstall closed the running app' $second.WaitForExit(1000)
for ($i = 0; $i -lt 50 -and (Test-Path $app); $i++) { Start-Sleep -Milliseconds 200 }
Confirm-That 'files are removed' (-not (Test-Path $app))
Confirm-That 'shortcut is removed' (-not (Test-Path $shortcut))
Confirm-That 'startup entry is removed' ($null -eq (Get-Startup))
