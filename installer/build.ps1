$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)

$iscc = @(
    (Get-Command iscc -ErrorAction SilentlyContinue).Source
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if (-not $iscc) { throw 'Inno Setup 6 was not found.' }

cargo build --release --locked
if ($LASTEXITCODE) { throw 'cargo build failed.' }

$project = cargo metadata --no-deps --format-version 1 | ConvertFrom-Json
$version = $project.packages[0].version
$release = Join-Path $project.target_directory 'release'
$exe = Join-Path $release 'mochipill.exe'

# change this when the heat service, its modules or the driver change. people are only
# asked for an administrator again when it is new
$heat = '1.0.0'
$driver = '2.2.0'
$modules = '0.2.12'
$parts = Join-Path $project.target_directory 'parts'
New-Item -ItemType Directory -Force $parts | Out-Null

function Get-Part($name, $url, $hash) {
    $file = Join-Path $parts $name
    if (-not (Test-Path $file)) { Invoke-WebRequest $url -OutFile $file -UseBasicParsing }
    if ((Get-FileHash $file).Hash -ne $hash) {
        Remove-Item $file
        throw "$name is not the file it should be."
    }
    $file
}
$from = 'https://github.com/namazso'
Get-Part 'PawnIO_setup.exe' "$from/PawnIO.Setup/releases/download/$driver/PawnIO_setup.exe" `
    '1F519A22E47187F70A1379A48CA604981C4FCF694F4E65B734AAA74A9FBA3032' | Out-Null
$zip = Get-Part 'modules.zip' "$from/PawnIO.Modules/releases/download/$modules/release_$($modules -replace '\.', '_').zip" `
    '09698897CE19B92F1043A2E322CFCF0B1FE823E0B576971B178A65244FB0AF9D'
Expand-Archive $zip $parts -Force

New-Item -ItemType Directory -Force dist | Out-Null
Copy-Item $exe dist\mochipill.exe
& $iscc /Qp "/DHeatVersion=$heat" "/DDriverVersion=$driver" "/DParts=$parts" `
    "/DHeatExe=$release\mochipill-heat.exe" installer\heat.iss
if ($LASTEXITCODE) { throw 'Inno Setup failed.' }
& $iscc /Qp "/DAppVersion=$version" "/DAppExe=$exe" "/DHeatVersion=$heat" `
    "/DHeatSetup=$parts\mochipill-heat-setup.exe" installer\mochipill.iss
if ($LASTEXITCODE) { throw 'Inno Setup failed.' }

Get-ChildItem dist | Select-Object Name, Length
