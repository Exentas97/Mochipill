; Inno Setup script. Run it through build.ps1, which supplies the defines.

#ifndef AppVersion
  #error AppVersion is not set. Use installer\build.ps1.
#endif
#ifndef AppExe
  #error AppExe is not set. Use installer\build.ps1.
#endif

#define Repo "https://github.com/Exentas97/Mochipill"

[Setup]
; Never change AppId: Windows uses it to recognise updates.
AppId={{7D0C5B0E-3B0F-4E0B-9C55-6B1A2F9D4E71}
AppName=Mochipill
AppVersion={#AppVersion}
AppVerName=Mochipill {#AppVersion}
; Shown in the file details of the installer itself.
VersionInfoVersion={#AppVersion}
AppPublisher=Redwan Rahat (Exentas)
AppPublisherURL={#Repo}
AppSupportURL={#Repo}/issues
AppUpdatesURL={#Repo}/releases
; Installs for the current user only, so no administrator prompt.
PrivilegesRequired=lowest
DefaultDirName={autopf}\Mochipill
DisableProgramGroupPage=yes
DisableDirPage=auto
MinVersion=10.0
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; The code below closes a running copy.
CloseApplications=no
SetupIconFile=mochipill.ico
UninstallDisplayIcon={app}\mochipill.ico
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
OutputDir=..\dist
OutputBaseFilename=mochipill-setup

[Tasks]
Name: startup; Description: "Start Mochipill with Windows"
Name: desktopicon; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "{#AppExe}"; DestDir: "{app}"; DestName: "mochipill.exe"; Flags: ignoreversion
Source: "mochipill.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Mochipill"; Filename: "{app}\mochipill.exe"; IconFilename: "{app}\mochipill.ico"
Name: "{autodesktop}\Mochipill"; Filename: "{app}\mochipill.exe"; IconFilename: "{app}\mochipill.ico"; Tasks: desktopicon

[Registry]
; The same value the app's own "Start with Windows" menu item uses.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Mochipill"; ValueData: """{app}\mochipill.exe"""; Tasks: startup

[Run]
Filename: "{app}\mochipill.exe"; Description: "{cm:LaunchProgram,Mochipill}"; Flags: nowait postinstall skipifsilent

[Code]
const
  WM_CLOSE = $0010;
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';

{ Asks a running copy to quit, wherever it was started from, and waits for it. }
function CloseRunningApp(): Boolean;
var
  Wnd: HWND;
  Tries: Integer;
begin
  Tries := 0;
  while CheckForMutexes('Mochipill.SingleInstance') and (Tries < 50) do
  begin
    Wnd := FindWindowByClassName('Mochipill');
    if Wnd <> 0 then
      PostMessage(Wnd, WM_CLOSE, 0, 0);
    Sleep(100);
    Tries := Tries + 1;
  end;
  Result := not CheckForMutexes('Mochipill.SingleInstance');
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  if not CloseRunningApp() then
    Result := 'Mochipill is still running. Right-click the island, choose Quit, then try again.';
end;

function InitializeUninstall(): Boolean;
begin
  Result := CloseRunningApp();
  if not Result then
    SuppressibleMsgBox('Mochipill is still running. Right-click the island, choose Quit, then try again.',
      mbError, MB_OK, IDOK);
end;

{ Startup may have been turned on from the app's menu, so check it here too,
  but leave it alone if it belongs to a copy in another folder. }
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Command: String;
begin
  if CurUninstallStep = usUninstall then
    if RegQueryStringValue(HKCU, RunKey, 'Mochipill', Command) then
      if CompareText(RemoveQuotes(Command), ExpandConstant('{app}\mochipill.exe')) = 0 then
        RegDeleteValue(HKCU, RunKey, 'Mochipill');
end;
