# Builds dist\mochipill.exe and dist\mochipill-setup.exe.
# Needs Inno Setup 6: https://jrsoftware.org/isinfo.php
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
$exe = Join-Path $project.target_directory 'release\mochipill.exe'

New-Item -ItemType Directory -Force dist | Out-Null
Copy-Item $exe dist\mochipill.exe
& $iscc /Qp "/DAppVersion=$version" "/DAppExe=$exe" installer\mochipill.iss
if ($LASTEXITCODE) { throw 'Inno Setup failed.' }

Get-ChildItem dist | Select-Object Name, Length
