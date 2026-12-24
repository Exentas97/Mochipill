param([Parameter(Mandatory)] [string] $Exe)
$ErrorActionPreference = 'Stop'

Add-Type -AssemblyName System.Windows.Forms
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class Screen2 {
    [StructLayout(LayoutKind.Sequential)] public struct Point { public int X, Y; }
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern int GetSystemMetrics(int index);
    [DllImport("user32.dll")] public static extern uint GetDpiForSystem();
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(Point p);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string name, IntPtr title);
}
'@
function Confirm-That($what, $ok) {
    if (-not $ok) { throw "FAILED: $what" }
    Write-Host "ok: $what"
}

# moves the mouse!
[void][Screen2]::SetProcessDPIAware()
$scale = [Screen2]::GetDpiForSystem() / 96
$middle = [Screen2]::GetSystemMetrics(0) / 2
$bottom = [Screen2]::GetSystemMetrics(1)
[void][Screen2]::SetCursorPos($middle, $bottom - 200)

# only the splash reaches this low
$probe = New-Object Screen2+Point
$probe.X = $middle - 60 * $scale
$probe.Y = 80 * $scale

$form = New-Object Windows.Forms.Form
$form.StartPosition = 'Manual'
$form.SetBounds(0, $bottom - 200, 200, 120)

function Wait-Seconds($seconds) {
    $until = (Get-Date).AddSeconds($seconds)
    $splashed = $false
    while ((Get-Date) -lt $until) {
        [Windows.Forms.Application]::DoEvents()
        if ([Screen2]::WindowFromPoint($probe) -eq $window) { $splashed = $true }
        Start-Sleep -Milliseconds 50
    }
    $splashed
}
function Open-Page($title) { $form.Text = $title; $form.Show(); Wait-Seconds 6 }
function Close-Page { $form.Hide(); [void](Wait-Seconds 4) }

$app = Start-Process $Exe -PassThru
try {
    Start-Sleep 4
    $window = [Screen2]::FindWindowW('Mochipill', [IntPtr]::Zero)
    Confirm-That 'nothing splashes by itself' (-not (Wait-Seconds 2))
    Confirm-That 'opening YouTube splashes' (Open-Page 'YouTube - Brave')
    Close-Page
    Confirm-That 'reopening YouTube splashes again' (Open-Page '(2) YouTube - Google Chrome')
    Close-Page
    Confirm-That 'going back to a video does not' (-not (Open-Page 'A video - YouTube - Brave'))
}
finally {
    $form.Dispose()
    if (-not $app.HasExited) { Stop-Process -Id $app.Id }
}
