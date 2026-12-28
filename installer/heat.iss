; the service that reads the heat, and the driver it needs. the main setup runs this one
#ifndef HeatVersion
  #error HeatVersion is not set. Use installer\build.ps1.
#endif

#define Repo "https://github.com/Exentas97/Mochipill"

[Setup]
AppId=Mochipill Heat
AppName=Mochipill CPU and case heat
AppVersion={#HeatVersion}
AppVerName=Mochipill CPU and case heat
VersionInfoVersion={#HeatVersion}
AppPublisher=Redwan Rahat (Exentas)
AppPublisherURL={#Repo}
PrivilegesRequired=admin
; only administrators can change files there
DefaultDirName={commonpf64}\Mochipill Heat
DisableDirPage=yes
DisableProgramGroupPage=yes
UsePreviousAppDir=no
MinVersion=10.0
ArchitecturesAllowed=x64os
ArchitecturesInstallIn64BitMode=x64os
CloseApplications=no
SetupIconFile=mochipill.ico
UninstallDisplayIcon={app}\mochipill.ico
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
OutputDir={#Parts}
OutputBaseFilename=mochipill-heat-setup

[Files]
Source: "{#HeatExe}"; DestDir: "{app}"; DestName: "mochipill-heat.exe"; Flags: ignoreversion
Source: "{#Parts}\IntelMSR.bin"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Parts}\AMDFamily17.bin"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Parts}\LpcIO.bin"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Parts}\PawnIO_setup.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "mochipill.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "pawnio\*"; DestDir: "{app}\pawnio"; Flags: ignoreversion

[Code]
const
  Service = 'MochipillHeat';
  DriverKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO';
  OwnKey = 'Software\Mochipill Heat';
  RestartNeeded = 3010;

var
  Restart, Failed: Boolean;

function Quietly(const FileName, Params: String): Integer;
begin
  if not Exec(FileName, Params, '', SW_HIDE, ewWaitUntilTerminated, Result) then
    Result := -1;
end;

function Sc(const Params: String): Boolean;
begin
  Result := Quietly(ExpandConstant('{sys}\sc.exe'), Params) = 0;
end;

procedure StopService();
begin
  // unlike sc, this waits until it has stopped
  Quietly(ExpandConstant('{sys}\net.exe'), 'stop ' + Service);
  Sleep(500);
end;

function DriverVersion(): Int64;
var
  Text: String;
begin
  Result := 0;
  if RegQueryStringValue(HKLM64, DriverKey, 'DisplayVersion', Text) then
    if not StrToVersion(Text, Result) then
      Result := 0;
end;

function InstallDriver(): Boolean;
var
  Needed: Int64;
  Code: Integer;
  WasThere: Boolean;
begin
  StrToVersion('{#DriverVersion}', Needed);
  Result := ComparePackedVersion(DriverVersion(), Needed) >= 0;
  if Result then
    exit;
  WasThere := RegKeyExists(HKLM64, DriverKey);
  ExtractTemporaryFile('PawnIO_setup.exe');
  Code := Quietly(ExpandConstant('{tmp}\PawnIO_setup.exe'), '-install -silent');
  Log('PawnIO setup returned ' + IntToStr(Code));
  Restart := Code = RestartNeeded;
  Result := (Code = 0) or Restart;
  if Result and not WasThere then
    RegWriteDWordValue(HKLM64, OwnKey, 'DriverIsOurs', 1);
end;

function InstallService(): Boolean;
var
  Exe: String;
begin
  // the inner quotes matter, there is a space in the path
  Exe := '"\"' + ExpandConstant('{app}\mochipill-heat.exe') + '\""';
  if not Sc('query ' + Service) then
    Sc('create ' + Service + ' binPath= ' + Exe + ' start= auto DisplayName= "Mochipill CPU and case heat"');
  Sc('description ' + Service + ' "Reads the heat of the processor and the case for Mochipill. It sleeps while the pill is closed."');
  Sc('failure ' + Service + ' reset= 86400 actions= restart/5000/restart/60000/restart/600000');
  // it does not need more than this
  Sc('privs ' + Service + ' SeChangeNotifyPrivilege/SeCreateGlobalPrivilege');
  Result := Sc('start ' + Service);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  if not InstallDriver() then
    Result := 'The PawnIO driver could not be installed.';
  StopService();
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
    Failed := not InstallService();
end;

function GetCustomSetupExitCode(): Integer;
begin
  Result := 0;
  if Failed then
    Result := 1;
end;

function NeedRestart(): Boolean;
begin
  Result := Restart;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Ours: Cardinal;
begin
  if CurUninstallStep <> usUninstall then
    exit;
  StopService();
  Sc('delete ' + Service);
  if RegQueryDWordValue(HKLM64, OwnKey, 'DriverIsOurs', Ours) then
    if SuppressibleMsgBox('Remove the PawnIO sensor driver as well? Keep it if you use another program that shows temperatures or controls fans.',
      mbConfirmation, MB_YESNO, IDNO) = IDYES then
      Quietly(ExpandConstant('{app}\PawnIO_setup.exe'), '-uninstall -silent');
  RegDeleteKeyIncludingSubkeys(HKLM64, OwnKey);
end;
