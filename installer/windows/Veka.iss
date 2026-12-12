; Installateur Windows de Veka (Inno Setup 6). Construit par `cargo xtask package` :
;   ISCC.exe /DVersion=0.1.0 /DFileVersion=0.1.0-261207.1 "/DVerName=Veka v0.1 (261207.1)" /DStage=…\target\package\stage /DOutDir=…\target\package Veka.iss
;
; Installe Veka Editor, la commande veka (veka run, veka mcp, veka editor) et le SDK C. Par défaut pour l'utilisateur seul, sans droits
; administrateur (%LOCALAPPDATA%\Programs\Veka) ; au choix pour tous (C:\Program Files\Veka).
; Associe .veka à l'éditeur, peut ajouter Veka\bin au PATH, définit VEKA_SDK. Tout est retiré à la
; désinstallation ; les projets de l'utilisateur ne sont jamais touchés.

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
UninstallDisplayIcon={app}\VekaEditor.exe
UninstallDisplayName=Veka
WizardStyle=modern
Compression=lzma2
SolidCompression=yes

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

[Icons]
Name: "{autoprograms}\Veka Editor"; Filename: "{app}\VekaEditor.exe"
Name: "{autoprograms}\Veka Symbols"; Filename: "{app}\VekaSymbols.exe"
Name: "{autodesktop}\Veka Editor"; Filename: "{app}\VekaEditor.exe"; Tasks: desktopicon

[Run]
; Update from the editor (`VekaSetup.exe /SILENT /relaunch=yes`): the editor is reopened at the end.
Filename: "{app}\VekaEditor.exe"; Flags: nowait; Check: Relaunch

[Registry]
; .veka -> Veka Editor (HKA : HKCU pour l'utilisateur seul, HKLM pour tous).
Root: HKA; Subkey: "Software\Classes\.veka"; ValueType: string; ValueName: ""; ValueData: "Veka.Project"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.veka\OpenWithProgids"; ValueType: string; ValueName: "Veka.Project"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\Veka.Project"; ValueType: string; ValueName: ""; ValueData: "{cm:ProjectType}"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Veka.Project\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\VekaProject.ico"
Root: HKA; Subkey: "Software\Classes\Veka.Project\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\VekaEditor.exe"" ""%1"""
Root: HKA; Subkey: "Software\Classes\Applications\VekaEditor.exe"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "Veka Editor"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Applications\VekaEditor.exe\SupportedTypes"; ValueType: string; ValueName: ".veka"; ValueData: ""
; VEKA_SDK : pour CMake (find_package(Veka)), Unreal, Unity.
Root: HKCU; Subkey: "Environment"; ValueType: string; ValueName: "VEKA_SDK"; ValueData: "{app}\sdk"; Flags: uninsdeletevalue; Check: not IsAdminInstallMode
Root: HKLM; Subkey: "SYSTEM\CurrentControlSet\Control\Session Manager\Environment"; ValueType: string; ValueName: "VEKA_SDK"; ValueData: "{app}\sdk"; Flags: uninsdeletevalue; Check: IsAdminInstallMode

[Code]
function Relaunch: Boolean;
begin
  Result := ExpandConstant('{param:relaunch|no}') = 'yes';
end;

const
  SystemEnv = 'SYSTEM\CurrentControlSet\Control\Session Manager\Environment';

function EnvRoot: Integer;
begin
  if IsAdminInstallMode then Result := HKEY_LOCAL_MACHINE else Result := HKEY_CURRENT_USER;
end;

function EnvKey: String;
begin
  if IsAdminInstallMode then Result := SystemEnv else Result := 'Environment';
end;

{ Position de Dir dans la liste Paths (séparée par des ;), 0 si absent. }
function PathIndex(Paths, Dir: String): Integer;
begin
  Result := Pos(';' + Uppercase(Dir) + ';', ';' + Uppercase(Paths) + ';');
end;

procedure AddToPath(Dir: String);
var
  Paths: String;
begin
  if not RegQueryStringValue(EnvRoot, EnvKey, 'Path', Paths) then Paths := '';
  if PathIndex(Paths, Dir) > 0 then Exit;
  if (Paths <> '') and (Copy(Paths, Length(Paths), 1) <> ';') then Paths := Paths + ';';
  RegWriteExpandStringValue(EnvRoot, EnvKey, 'Path', Paths + Dir);
end;

procedure RemoveFromPath(Dir: String);
var
  Paths: String;
  P: Integer;
begin
  if not RegQueryStringValue(EnvRoot, EnvKey, 'Path', Paths) then Exit;
  P := PathIndex(Paths, Dir);
  if P = 0 then Exit;
  { Dir occupe Paths[P .. P+Length(Dir)-1] : on retire aussi un ; voisin. }
  if P > 1 then
    Delete(Paths, P - 1, Length(Dir) + 1)
  else
    Delete(Paths, P, Length(Dir) + 1);
  RegWriteExpandStringValue(EnvRoot, EnvKey, 'Path', Paths);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if (CurStep = ssPostInstall) and WizardIsTaskSelected('addtopath') then
    AddToPath(ExpandConstant('{app}\bin'));
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
    RemoveFromPath(ExpandConstant('{app}\bin'));
end;
