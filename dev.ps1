# Live preview: runs Mochipill, and rebuilds and restarts it after every change.
#     powershell -ExecutionPolicy Bypass -File dev.ps1
# Press Ctrl+C to stop.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

# Without the Visual C++ linker, use the GNU toolchain if it is installed.
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$linker = if (Test-Path $vswhere) {
    & $vswhere -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
}
$gnu = 'stable-x86_64-pc-windows-gnu'
if (-not $linker -and -not $env:RUSTUP_TOOLCHAIN -and ((rustup toolchain list) -match $gnu)) {
    $env:RUSTUP_TOOLCHAIN = $gnu
}

# The preview runs from a copy, because Windows locks an exe while it is running.
$built = 'target\release\mochipill.exe'
$copy = 'target\preview\mochipill.exe'
New-Item -ItemType Directory -Force (Split-Path $copy) | Out-Null

function Get-Snapshot {
    $files = @(Get-ChildItem src -Recurse -File) + @(Get-Item Cargo.toml, build.rs)
    ($files | ForEach-Object { "$($_.FullName) $($_.LastWriteTimeUtc.Ticks)" }) -join "`n"
}
function Stop-App {
    # Only one island can run at a time, so this includes an installed copy.
    Get-Process mochipill -ErrorAction SilentlyContinue | ForEach-Object {
        Stop-Process $_ -Force
        $_.WaitForExit(5000) | Out-Null
    }
}
function Write-Status($text, $color) {
    Write-Host "$(Get-Date -Format HH:mm:ss)  $text" -ForegroundColor $color
}

$seen = $null
try {
    while ($true) {
        $now = Get-Snapshot
        if ($now -ne $seen) {
            $seen = $now
            Write-Status 'Building...' Gray
            cargo build --release --quiet
            if ($LASTEXITCODE) {
                Write-Status 'Build failed. The last working version stays open.' Red
            } else {
                Stop-App
                Copy-Item $built $copy -Force
                Start-Process (Resolve-Path $copy).Path
                Write-Status 'Updated. Waiting for changes, Ctrl+C to stop.' Green
            }
        }
        Start-Sleep -Milliseconds 500
    }
} finally {
    Stop-App
    Write-Host 'Preview stopped. Open Mochipill from the Start menu to use the installed version.'
}
