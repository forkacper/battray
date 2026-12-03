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
VersionInfoProductName=battray
VersionInfoProductTextVersion={#AppVersion}
VersionInfoTextVersion={#AppVersion}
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
ShowLanguageDialog=auto

; The wizard follows the Windows display language, like battray itself.
[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "pl"; MessagesFile: "compiler:Languages\Polish.isl"
Name: "de"; MessagesFile: "compiler:Languages\German.isl"
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"

[CustomMessages]
en.CheckUpdates=Check GitHub once a day for a new version of battray
en.UpdatesGroup=Updates:
pl.CheckUpdates=Sprawdzaj raz dziennie na GitHubie, czy jest nowa wersja battray
pl.UpdatesGroup=Aktualizacje:
de.CheckUpdates=Einmal täglich auf GitHub nach einer neuen Version von battray suchen
de.UpdatesGroup=Updates:
fr.CheckUpdates=Rechercher une nouvelle version de battray sur GitHub une fois par jour
fr.UpdatesGroup=Mises à jour :
es.CheckUpdates=Buscar una nueva versión de battray en GitHub una vez al día
es.UpdatesGroup=Actualizaciones:

[Tasks]
Name: desktopicon; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: checkupdates; Description: "{cm:CheckUpdates}"; GroupDescription: "{cm:UpdatesGroup}"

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

{ Sets one key=value line in battray's config.ini, keeping the other settings. }
procedure SetConfigValue(Key, Value: String);
var
  Path: String;
  Lines: TArrayOfString;
  I: Integer;
  Found: Boolean;
begin
  Path := ExpandConstant('{userappdata}\battray\config.ini');
  if not LoadStringsFromFile(Path, Lines) then
    SetArrayLength(Lines, 0);
  Found := False;
  for I := 0 to GetArrayLength(Lines) - 1 do
    if Pos(Key + '=', Lines[I]) = 1 then
    begin
      Lines[I] := Key + '=' + Value;
      Found := True;
    end;
  if not Found then
  begin
    SetArrayLength(Lines, GetArrayLength(Lines) + 1);
    Lines[GetArrayLength(Lines) - 1] := Key + '=' + Value;
  end;
  ForceDirectories(ExtractFileDir(Path));
  SaveStringsToFile(Path, Lines, False);
end;

{ Applies the update check choice from the wizard. A silent update started by
  battray keeps the setting the user picked in battray since. }
procedure CurStepChanged(CurStep: TSetupStep);
begin
  if (CurStep = ssPostInstall) and not WizardSilent then
    if WizardIsTaskSelected('checkupdates') then
      SetConfigValue('check_updates', '1')
    else
      SetConfigValue('check_updates', '0');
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
