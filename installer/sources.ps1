# the driver is free software, so its source is published beside ours
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)

$to = 'target\third-party'
if (Test-Path $to) { Remove-Item $to -Recurse -Force }
foreach ($part in @(('PawnIO', '2.2.0'), ('PawnIO.Modules', '0.2.12'))) {
    $name, $tag = $part
    git -c advice.detachedHead=false clone -q --depth 1 --recurse-submodules --shallow-submodules `
        --branch $tag "https://github.com/namazso/$name" "$to\$name"
    if ($LASTEXITCODE) { throw "The source of $name could not be fetched." }
}
Get-ChildItem $to -Recurse -Force -Filter .git | Remove-Item -Recurse -Force
New-Item -ItemType Directory -Force dist | Out-Null
Compress-Archive "$to\*" dist\mochipill-third-party-source.zip -Force
Get-Item dist\mochipill-third-party-source.zip | Select-Object Name, Length
