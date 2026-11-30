; Inno Setup script for battray-setup.exe, a per-user installer that needs no
; administrator rights. Built by CI:
;   iscc /DAppVersion=0.5.0 /DExePath=..\target\release\battray.exe installer\battray.iss
;
; battray updates itself by running a newer battray-setup.exe with
;   /SILENT /SUPPRESSMSGBOXES /NORESTART /launch=1
; and finds out that it was installed through the uninstall key of AppId
; (see INSTALLER_APP_ID in src/update.rs).

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef ExePath
  #define ExePath "..\target\release\battray.exe"
#endif

[Setup]
AppId={{EF60DE34-F800-4ADF-AC8C-51A27893E9FF}
AppName=battray
AppVersion={#AppVersion}
AppVerName=battray {#AppVersion}
AppPublisher=Kacper Formas
AppPublisherURL=https://github.com/forkacper/battray
AppSupportURL=https://github.com/forkacper/battray/issues
AppUpdatesURL=https://github.com/forkacper/battray/releases
VersionInfoVersion={#AppVersion}
PrivilegesRequired=lowest
DefaultDirName={autopf}\battray
DisableProgramGroupPage=yes
DisableReadyPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
WizardStyle=modern
SetupIconFile=..\res\battray.ico
UninstallDisplayIcon={app}\battray.exe
UninstallDisplayName=battray
; battray is closed by the [Code] below, which knows its tray window.
CloseApplications=no
Compression=lzma2
SolidCompression=yes
OutputDir=Output
OutputBaseFilename=battray-setup

[Tasks]
Name: desktopicon; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#ExePath}"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\battray"; Filename: "{app}\battray.exe"
Name: "{autodesktop}\battray"; Filename: "{app}\battray.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\battray.exe"; Description: "{cm:LaunchProgram,battray}"; Flags: postinstall nowait skipifsilent
; A silent update started by battray itself starts it again, in the tray.
Filename: "{app}\battray.exe"; Parameters: "--tray"; Flags: nowait; Check: LaunchAfterUpdate

[Code]
const
  WM_CLOSE = $0010;
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';

function LaunchAfterUpdate: Boolean;
begin
  Result := WizardSilent and (ExpandConstant('{param:launch|0}') = '1');
end;

{ Asks a running battray to exit through its hidden tray window, and waits until
  its single-instance mutex is gone, so its executable can be replaced. }
procedure CloseBattray;
var
  Wnd: HWND;
  Waited: Integer;
begin
  Wnd := FindWindowByClassName('battray');
  if Wnd <> 0 then
    SendMessage(Wnd, WM_CLOSE, 0, 0);
  Waited := 0;
  while CheckForMutexes('Local\battray-single-instance') and (Waited < 10000) do
  begin
    Sleep(100);
    Waited := Waited + 100;
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  CloseBattray;
  Result := '';
end;

function InitializeUninstall: Boolean;
begin
  CloseBattray;
  Result := True;
end;

{ Removes "Start with Windows" if it points at this installation. }
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Command: String;
begin
  if (CurUninstallStep = usPostUninstall)
    and RegQueryStringValue(HKCU, RunKey, 'battray', Command)
    and (Pos(Lowercase(ExpandConstant('{app}')), Lowercase(Command)) > 0) then
    RegDeleteValue(HKCU, RunKey, 'battray');
end;
