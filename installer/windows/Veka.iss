; Veka's Windows installer (Inno Setup 6), built by `cargo xtask package`:
;   ISCC.exe /DVersion=0.1.0 /DFileVersion=0.1.0-261207.1 "/DVerName=Veka v0.1 (261207.1)" /DStage=…\target\package\stage /DOutDir=…\target\package Veka.iss
;
; Installs Veka, the hub, which then installs what the person chooses in %LOCALAPPDATA%\Veka: Veka
; Editor (Editors), the veka command (CLI), the C and C++ SDK (SDK). For the current user only by default,
; without administrator rights (%LOCALAPPDATA%\Programs\Veka), or for everyone (C:\Program Files\Veka).
; Associates .veka and veka:// links with Veka, can add the veka command to the PATH
; (%LOCALAPPDATA%\Veka\bin, which Veka points to the newest command) and sets VEKA_SDK. Uninstalling
; removes all of it, what Veka installed too; the user's projects are never touched.

#ifndef Version
  #define Version "0.0.0"
#endif
#ifndef FileVersion
  #define FileVersion Version
#endif
#ifndef VerName
  #define VerName "Veka " + Version
#endif
#ifndef Stage
  #define Stage "..\..\target\package\stage"
#endif
#ifndef OutDir
  #define OutDir "..\..\target\package"
#endif

[Setup]
AppId={{6C2B8E0A-4F7D-4E59-9B0B-5A1E3C7D9F21}
AppName=Veka
AppVersion={#Version}
AppVerName={#VerName}
AppPublisher=TheMiniBoss
AppPublisherURL=https://github.com/TheMiniBoss/Veka
DefaultDirName={autopf}\Veka
DefaultGroupName=Veka
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
ChangesAssociations=yes
ChangesEnvironment=yes
OutputDir={#OutDir}
OutputBaseFilename=VekaSetup-{#FileVersion}-x64
SetupIconFile={#Stage}\VekaEditor.ico
UninstallDisplayIcon={app}\Veka.exe
UninstallDisplayName=Veka
WizardStyle=modern
Compression=lzma2
SolidCompression=yes
#ifdef Sign
; The setup and the uninstaller, with the command `cargo xtask package` declares (Docs/SIGNING.md).
SignTool=veka
SignedUninstaller=yes
#endif

[Languages]
Name: "french"; MessagesFile: "compiler:Languages\French.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
french.AddToPath=Ajouter la commande veka au PATH (pour un terminal)
english.AddToPath=Add the veka command to the PATH (for a terminal)
french.ProjectType=Projet Veka
english.ProjectType=Veka Project

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "addtopath"; Description: "{cm:AddToPath}"

[Files]
Source: "{#Stage}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
; Pinned shortcuts and "Open with" entries made for the editor open Veka.
Source: "{#Stage}\Veka.exe"; DestDir: "{app}"; DestName: "VekaEditor.exe"; Flags: ignoreversion

[InstallDelete]
; What older versions installed here: the editor now comes from Veka.
Type: files; Name: "{app}\VekaPlayer.exe"
Type: files; Name: "{app}\VekaSymbols.exe"
Type: files; Name: "{app}\bin\veka.exe"
Type: dirifempty; Name: "{app}\bin"
Type: filesandordirs; Name: "{app}\sdk"
Type: filesandordirs; Name: "{app}\plugins\veka"
Type: dirifempty; Name: "{app}\plugins"
Type: files; Name: "{autoprograms}\Veka Editor.lnk"
Type: files; Name: "{autodesktop}\Veka Editor.lnk"
; Veka Symbols was an app of its own: it is now in Veka, on the Tools page.
Type: files; Name: "{autoprograms}\Veka Symbols.lnk"

[UninstallDelete]
; What Veka installed, and its notes about it. The list of projects stays.
Type: filesandordirs; Name: "{localappdata}\Veka\Editors"
Type: filesandordirs; Name: "{localappdata}\Veka\CLI"
Type: filesandordirs; Name: "{localappdata}\Veka\SDK"
Type: files; Name: "{localappdata}\Veka\sdk-kept"
Type: filesandordirs; Name: "{localappdata}\Veka\Downloads"
Type: files; Name: "{localappdata}\Veka\editor-installed"
Type: files; Name: "{localappdata}\Veka\hub-path"

[Icons]
Name: "{autoprograms}\Veka"; Filename: "{app}\Veka.exe"
Name: "{autodesktop}\Veka"; Filename: "{app}\Veka.exe"; Tasks: desktopicon

[Run]
; An update (`VekaSetup.exe /SILENT /relaunch=yes`): Veka reopens at the end.
Filename: "{app}\Veka.exe"; Flags: nowait; Check: Relaunch

[Registry]
; .veka -> Veka, which opens it in its editor version (HKA: HKCU for one user, HKLM for everyone).
Root: HKA; Subkey: "Software\Classes\.veka"; ValueType: string; ValueName: ""; ValueData: "Veka.Project"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.veka\OpenWithProgids"; ValueType: string; ValueName: "Veka.Project"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\Veka.Project"; ValueType: string; ValueName: ""; ValueData: "{cm:ProjectType}"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Veka.Project\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\VekaProject.ico"
Root: HKA; Subkey: "Software\Classes\Veka.Project\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\Veka.exe"" ""%1"""
Root: HKA; Subkey: "Software\Classes\Applications\VekaEditor.exe"; ValueType: none; Flags: deletekey
Root: HKA; Subkey: "Software\Classes\Applications\Veka.exe"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "Veka"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Applications\Veka.exe\SupportedTypes"; ValueType: string; ValueName: ".veka"; ValueData: ""
; veka:// links, from the website's Install buttons: Veka shows the package and installs nothing by itself.
Root: HKA; Subkey: "Software\Classes\veka"; ValueType: string; ValueName: ""; ValueData: "URL:Veka"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\veka"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\veka\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\Veka.exe,0"
Root: HKA; Subkey: "Software\Classes\veka\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\Veka.exe"" ""%1"""
; VEKA_SDK, for CMake (find_package(Veka)), Unreal and Unity. What Veka installs is per user: the
; machine-wide value that older versions set is removed.
Root: HKCU; Subkey: "Environment"; ValueType: string; ValueName: "VEKA_SDK"; ValueData: "{localappdata}\Veka\SDK\current"; Flags: uninsdeletevalue
Root: HKLM; Subkey: "SYSTEM\CurrentControlSet\Control\Session Manager\Environment"; ValueType: none; ValueName: "VEKA_SDK"; Flags: deletevalue; Check: IsAdminInstallMode

[Code]
function Relaunch: Boolean;
begin
  Result := ExpandConstant('{param:relaunch|no}') = 'yes';
end;

const
  SystemEnv = 'SYSTEM\CurrentControlSet\Control\Session Manager\Environment';
  UserEnv = 'Environment';

{ A folder of Veka's data. }
function VekaData(Name: String): String;
begin
  Result := ExpandConstant('{localappdata}\Veka\') + Name;
end;

{ The position of Dir in the ;-separated list Paths, 0 if absent. }
function PathIndex(Paths, Dir: String): Integer;
begin
  Result := Pos(';' + Uppercase(Dir) + ';', ';' + Uppercase(Paths) + ';');
end;

procedure AddToPath(Root: Integer; Key, Dir: String);
var
  Paths: String;
begin
  if not RegQueryStringValue(Root, Key, 'Path', Paths) then Paths := '';
  if PathIndex(Paths, Dir) > 0 then Exit;
  if (Paths <> '') and (Copy(Paths, Length(Paths), 1) <> ';') then Paths := Paths + ';';
  RegWriteExpandStringValue(Root, Key, 'Path', Paths + Dir);
end;

procedure RemoveFromPath(Root: Integer; Key, Dir: String);
var
  Paths: String;
  P: Integer;
begin
  if not RegQueryStringValue(Root, Key, 'Path', Paths) then Exit;
  P := PathIndex(Paths, Dir);
  if P = 0 then Exit;
  { Dir is Paths[P .. P+Length(Dir)-1]: a neighbouring ; goes with it. }
  if P > 1 then
    Delete(Paths, P - 1, Length(Dir) + 1)
  else
    Delete(Paths, P, Length(Dir) + 1);
  RegWriteExpandStringValue(Root, Key, 'Path', Paths);
end;

{ Older versions put the veka command next to the editor, in the app's folder, then in the newest
  editor's. }
procedure RemoveOldPath;
begin
  if IsAdminInstallMode then
    RemoveFromPath(HKEY_LOCAL_MACHINE, SystemEnv, ExpandConstant('{app}\bin'))
  else
    RemoveFromPath(HKEY_CURRENT_USER, UserEnv, ExpandConstant('{app}\bin'));
  RemoveFromPath(HKEY_CURRENT_USER, UserEnv, VekaData('Editors\current\bin'));
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
  begin
    RemoveOldPath;
    if WizardIsTaskSelected('addtopath') then
      AddToPath(HKEY_CURRENT_USER, UserEnv, VekaData('bin'));
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
  begin
    RemoveOldPath;
    RemoveFromPath(HKEY_CURRENT_USER, UserEnv, VekaData('bin'));
    { The links first, so that removing the versions never goes through them. }
    RemoveDir(VekaData('bin'));
    RemoveDir(VekaData('Editors\current'));
    RemoveDir(VekaData('CLI\current'));
    RemoveDir(VekaData('SDK\current'));
  end;
end;
