# Checks that the island keeps animating while its right-click menu is open.
# Used by CI. It moves the pointer, so avoid running it while you are working.
param([Parameter(Mandatory)] [string] $Exe)
$ErrorActionPreference = 'Stop'

Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class Native {
    [StructLayout(LayoutKind.Sequential)] public struct Point { public int X, Y; }
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern int GetSystemMetrics(int index);
    [DllImport("user32.dll")] public static extern uint GetDpiForSystem();
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(Point p);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string name, IntPtr title);
    [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr window, uint message, IntPtr w, IntPtr l);
}
'@
function Confirm-That($what, $ok) {
    if (-not $ok) { throw "FAILED: $what" }
    Write-Host "ok: $what"
}

[void][Native]::SetProcessDPIAware()
$scale = [Native]::GetDpiForSystem() / 96
$middle = [Native]::GetSystemMetrics(0) / 2
# Covered by the island only when it is open. Its window ignores clear pixels.
$probe = New-Object Native+Point
$probe.X = $middle - 140 * $scale
$probe.Y = 55 * $scale
function Test-Open { [Native]::WindowFromPoint($probe) -eq $window }

[void][Native]::SetCursorPos($middle, [Native]::GetSystemMetrics(1) - 200)
$app = Start-Process $Exe -PassThru
try {
    Start-Sleep 4
    $window = [Native]::FindWindowW('Mochipill', [IntPtr]::Zero)
    Confirm-That 'the island is running' ($window -ne [IntPtr]::Zero)
    Confirm-That 'it starts closed' (-not (Test-Open))

    $rightButtonUp = 0x0205; $cancelMode = 0x001F; $close = 0x0010
    [void][Native]::PostMessageW($window, $rightButtonUp, [IntPtr]::Zero, [IntPtr]::Zero)
    Start-Sleep 2
    Confirm-That 'it finishes opening while the menu is showing' (Test-Open)

    [void][Native]::PostMessageW($window, $cancelMode, [IntPtr]::Zero, [IntPtr]::Zero)
    Start-Sleep 2
    Confirm-That 'it closes after the menu is dismissed' (-not (Test-Open))

    [void][Native]::PostMessageW($window, $close, [IntPtr]::Zero, [IntPtr]::Zero)
    Confirm-That 'it quits cleanly' ($app.WaitForExit(5000) -and $app.ExitCode -eq 0)
}
finally {
    if (-not $app.HasExited) { Stop-Process -Id $app.Id }
}
