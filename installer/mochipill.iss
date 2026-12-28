#ifndef AppVersion
  #error AppVersion is not set. Use installer\build.ps1.
#endif
#ifndef AppExe
  #error AppExe is not set. Use installer\build.ps1.
#endif

#ifndef HeatSetup
  #error HeatSetup is not set. Use installer\build.ps1.
#endif

#define Repo "https://github.com/Exentas97/Mochipill"

[Setup]
; never change this, updates depend on it
AppId={{7D0C5B0E-3B0F-4E0B-9C55-6B1A2F9D4E71}
AppName=Mochipill
AppVersion={#AppVersion}
AppVerName=Mochipill {#AppVersion}
VersionInfoVersion={#AppVersion}
AppPublisher=Redwan Rahat (Exentas)
AppPublisherURL={#Repo}
AppSupportURL={#Repo}/issues
AppUpdatesURL={#Repo}/releases
PrivilegesRequired=lowest
DefaultDirName={autopf}\Mochipill
DisableProgramGroupPage=yes
DisableDirPage=auto
MinVersion=10.0
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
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
; it needs an administrator, so it is a setup of its own
Source: "{#HeatSetup}"; DestName: "mochipill-heat-setup.exe"; Flags: dontcopy
Source: "{#AppExe}"; DestDir: "{app}"; DestName: "mochipill.exe"; Flags: ignoreversion
Source: "mochipill.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "..\src\fonts\OFL.txt"; DestDir: "{app}"; DestName: "font-LICENSE.txt"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Mochipill"; Filename: "{app}\mochipill.exe"; IconFilename: "{app}\mochipill.ico"
Name: "{autodesktop}\Mochipill"; Filename: "{app}\mochipill.exe"; IconFilename: "{app}\mochipill.ico"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Mochipill"; ValueData: """{app}\mochipill.exe"""; Tasks: startup

[Run]
Filename: "{app}\mochipill.exe"; Description: "{cm:LaunchProgram,Mochipill}"; Flags: nowait postinstall skipifsilent
Filename: "{app}\mochipill.exe"; Flags: nowait skipifnotsilent; Check: WasUpdate

[Code]
const
  WM_CLOSE = $0010;
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';
  OwnKey = 'Software\Mochipill';
  HeatKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\Mochipill Heat_is1';

function WasUpdate(): Boolean;
begin
  Result := ExpandConstant('{param:RELAUNCH|0}') = '1';
end;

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

function HeatVersion(): String;
begin
  Result := '';
  RegQueryStringValue(HKLM64, HeatKey, 'DisplayVersion', Result);
end;

// -1 when people said no
function RunAsAdmin(const FileName, Params: String): Integer;
begin
  if not ShellExec('runas', FileName, Params, '', SW_SHOW, ewWaitUntilTerminated, Result) then
    Result := -1;
end;

procedure InstallHeat();
var
  Code: Integer;
  Text: String;
begin
  ExtractTemporaryFile('mochipill-heat-setup.exe');
  Code := RunAsAdmin(ExpandConstant('{tmp}\mochipill-heat-setup.exe'),
    '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /RESTARTEXITCODE=3010');
  Log('Heat setup returned ' + IntToStr(Code));
  case Code of
    0: exit;
    3010: Text := 'Restart the computer once to see CPU and case heat.';
  else
    Text := 'Mochipill is installed, but without CPU and case heat. Run this setup again if you want to add it.';
  end;
  SuppressibleMsgBox(Text, mbInformation, MB_OK, IDOK);
end;

procedure RemoveHeat();
var
  Command, Params: String;
begin
  if not RegQueryStringValue(HKLM64, HeatKey, 'UninstallString', Command) then
    exit;
  Params := '/SILENT /NORESTART';
  if UninstallSilent() then
    Params := '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART';
  Log('Heat uninstaller returned ' + IntToStr(RunAsAdmin(RemoveQuotes(Command), Params)));
end;

// a silent update does not bring back what people refused or removed
function WantsHeat(): Boolean;
begin
  Result := IsX64OS and (HeatVersion() <> '{#HeatVersion}');
  if Result and WizardSilent() and (HeatVersion() = '') then
    Result := not RegValueExists(HKCU, OwnKey, 'HeatOffered');
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if (CurStep = ssPostInstall) and WantsHeat() then
  begin
    RegWriteStringValue(HKCU, OwnKey, 'HeatOffered', '{#HeatVersion}');
    InstallHeat();
  end;
end;

function UpdateReadyMemo(Space, NewLine, MemoUserInfoInfo, MemoDirInfo, MemoTypeInfo, MemoComponentsInfo, MemoGroupInfo, MemoTasksInfo: String): String;
begin
  Result := MemoDirInfo + NewLine + NewLine;
  if MemoTasksInfo <> '' then
    Result := Result + MemoTasksInfo + NewLine + NewLine;
  if WantsHeat() then
    Result := Result + 'CPU and case heat:' + NewLine
      + Space + 'Adds a small service and PawnIO, a signed sensor driver.' + NewLine
      + Space + 'Windows asks for an administrator. Say No to leave this out.';
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Command: String;
begin
  if (CurUninstallStep = usPostUninstall) and (HeatVersion() <> '') then
    RemoveHeat();
  if CurUninstallStep = usPostUninstall then
    RegDeleteKeyIncludingSubkeys(HKCU, OwnKey);
  if CurUninstallStep = usUninstall then
    if RegQueryStringValue(HKCU, RunKey, 'Mochipill', Command) then
      if CompareText(RemoveQuotes(Command), ExpandConstant('{app}\mochipill.exe')) = 0 then
        RegDeleteValue(HKCU, RunKey, 'Mochipill');
end;
