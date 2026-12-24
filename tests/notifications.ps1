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
    [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint x, uint y, uint data, UIntPtr extra);
    [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(Point p);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string name, IntPtr title);
    [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr window, uint message, IntPtr w, IntPtr l);
}
'@
function Confirm-That($what, $ok) {
    if (-not $ok) { throw "FAILED: $what" }
    Write-Host "ok: $what"
}

# windows powershell can still reach the notifications of windows itself
function Invoke-Windows($code) {
    $code = "`$ProgressPreference = 'SilentlyContinue'; $code"
    $code = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($code))
    Start-Process powershell "-NoProfile -EncodedCommand $code" -NoNewWindow -PassThru
}
function Send-Toast($xml) {
    [void](Invoke-Windows @"
[void][Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]
[void][Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom, ContentType = WindowsRuntime]
`$toast = New-Object Windows.Data.Xml.Dom.XmlDocument
`$toast.LoadXml('$xml')
`$sender = '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe'
`$notifier = [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier(`$sender)
`$notifier.Show(`$toast)
"sent, notifications are `$(`$notifier.Setting)"
"@)
}
function Wait-Wide($wide) {
    # starting powershell alone can take a while
    foreach ($i in 1..400) {
        Start-Sleep -Milliseconds 100
        if (([Native]::WindowFromPoint($probe) -eq $window) -eq $wide) { return $true }
    }
    (Invoke-Windows @'
[void][Windows.UI.Notifications.Management.UserNotificationListener, Windows.UI.Notifications, ContentType = WindowsRuntime]
"reading notifications is $([Windows.UI.Notifications.Management.UserNotificationListener]::Current.GetAccessStatus())"
'@).WaitForExit()
    $false
}

$settings = "$env:APPDATA\Mochipill\settings.txt"
if (Test-Path $settings) { throw 'this test needs a computer without Mochipill settings' }
[void](New-Item -ItemType Directory -Force (Split-Path $settings))
Set-Content $settings 'windows notifications = yes', 'calls = yes'

[void][Native]::SetProcessDPIAware()
$scale = [Native]::GetDpiForSystem() / 96
# only a message is this wide while closed
$probe = New-Object Native+Point
$probe.X = [Native]::GetSystemMetrics(0) / 2 - 135 * $scale
$probe.Y = 30 * $scale

$app = Start-Process $Exe -PassThru
try {
    Start-Sleep 6
    $window = [Native]::FindWindowW('Mochipill', [IntPtr]::Zero)
    Confirm-That 'the island is running' ($window -ne [IntPtr]::Zero)
    Confirm-That 'it starts closed' ([Native]::WindowFromPoint($probe) -ne $window)

    Send-Toast '<toast><visual><binding template="ToastGeneric"><text>Sam</text><text>See you at 8</text></binding></visual></toast>'
    Confirm-That 'it shows a notification from another app' (Wait-Wide $true)
    Confirm-That 'the notification leaves again' (Wait-Wide $false)

    Send-Toast '<toast scenario="incomingCall"><visual><binding template="ToastGeneric"><text>Sam</text><text>Incoming call</text></binding></visual><actions><action content="Answer" arguments="answer"/><action content="Decline" arguments="decline"/></actions><audio silent="true"/></toast>'
    Confirm-That 'a call shows up' (Wait-Wide $true)
    Start-Sleep 8
    Confirm-That 'it stays while it rings, unlike a message' ([Native]::WindowFromPoint($probe) -eq $window)
    $middle = [Native]::GetSystemMetrics(0) / 2
    [void][Native]::SetCursorPos($middle + 79 * $scale, 38 * $scale)
    Start-Sleep -Milliseconds 400
    [Native]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero)
    [Native]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 200
    [void][Native]::SetCursorPos($middle, [Native]::GetSystemMetrics(1) - 200)
    Confirm-That 'declining it here ends it in windows' (Wait-Wide $false)

    [void][Native]::PostMessageW($window, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero)
    Confirm-That 'it quits cleanly' ($app.WaitForExit(5000) -and $app.ExitCode -eq 0)
}
finally {
    if (-not $app.HasExited) { Stop-Process -Id $app.Id }
    Remove-Item $settings
}
