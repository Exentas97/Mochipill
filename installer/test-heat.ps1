# cpu and case heat. installs a driver, so only for test computers
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)
if (-not $env:CI) { throw 'This test installs and removes a driver. It only runs on GitHub.' }

$setup = (Resolve-Path dist\mochipill-setup.exe).Path
$app = "$env:LOCALAPPDATA\Programs\Mochipill"
$heat = "$env:ProgramFiles\Mochipill Heat"
$log = "$env:TEMP\heat-setup.log"
$silent = '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=$log"

function Confirm-That($what, $ok) {
    if (-not $ok) {
        Get-ChildItem $env:TEMP -Filter *setup*.log | ForEach-Object { Get-Content $_.FullName -Tail 60 }
        throw "FAILED: $what"
    }
    Write-Host "ok: $what"
}
function Invoke-Setup($file, $arguments) {
    $p = Start-Process $file -ArgumentList $arguments -PassThru
    if (-not $p.WaitForExit(120000)) { throw "$file did not finish." }
    $p.ExitCode
}
function Get-Heat { Get-CimInstance Win32_Service -Filter "Name='MochipillHeat'" }

Confirm-That 'setup succeeds' ((Invoke-Setup $setup $silent) -eq 0)
$first = Get-Heat
Confirm-That 'the service runs' ($first.State -eq 'Running' -and $first.StartMode -eq 'Auto')
Confirm-That 'its path is quoted' ($first.PathName -eq "`"$heat\mochipill-heat.exe`"")
Confirm-That 'the driver is there' ((Get-CimInstance Win32_SystemDriver -Filter "Name='PawnIO'").State -eq 'Running')
$writers = (Get-Acl $heat).Access | Where-Object {
    $_.IdentityReference -match 'Users|Everyone' -and $_.FileSystemRights -match 'Write|Modify|FullControl'
}
Confirm-That 'only administrators can change it' (-not $writers)
cargo test --locked --lib the_service_answers -- --ignored --nocapture
Confirm-That 'the pill gets an answer' ($LASTEXITCODE -eq 0)

Confirm-That 'an update succeeds' ((Invoke-Setup $setup $silent) -eq 0)
Confirm-That 'it leaves the service alone' ((Get-Heat).ProcessId -eq $first.ProcessId)

Confirm-That 'the service can be removed alone' ((Invoke-Setup "$heat\unins000.exe" $silent) -eq 0)
for ($i = 0; $i -lt 100 -and ((Get-Heat) -or (Test-Path $heat)); $i++) { Start-Sleep -Milliseconds 200 }
Confirm-That 'an update after that succeeds' ((Invoke-Setup $setup $silent) -eq 0)
Confirm-That 'it does not bring the service back' (-not (Get-Heat))
Remove-Item HKCU:\Software\Mochipill
Confirm-That 'a new setup succeeds' ((Invoke-Setup $setup $silent) -eq 0)
Confirm-That 'it has the service again' ((Get-Heat).State -eq 'Running')

Confirm-That 'uninstall succeeds' ((Invoke-Setup "$app\unins000.exe" $silent) -eq 0)
for ($i = 0; $i -lt 100 -and ((Get-Heat) -or (Test-Path $heat)); $i++) { Start-Sleep -Milliseconds 200 }
Confirm-That 'the service is removed' (-not (Get-Heat))
Confirm-That 'its files are removed' (-not (Test-Path $heat))

$driver = Invoke-Setup (Resolve-Path target\parts\PawnIO_setup.exe).Path ('-uninstall', '-silent')
Confirm-That 'the driver can be removed' ($driver -in 0, 3010)
