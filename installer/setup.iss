; Instalador do League Voice Overlay (Inno Setup 6).
; Compilar: ISCC.exe /DMyAppVersion=0.1.0 installer\setup.iss
; Espera o executável em target\release\leaguevoice-overlay.exe.

#ifndef MyAppVersion
  #define MyAppVersion "0.0.0"
#endif
#define MyAppName "League Voice Overlay"
#define MyAppExe "LeagueVoiceOverlay.exe"
#define MyAppURL "https://github.com/RenanHCosta/leaguevoice-overlay"

[Setup]
AppId={{533D0BCA-6A05-4470-ADCA-AF002DD010D1}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher=RenanHCosta
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}/issues
AppUpdatesURL={#MyAppURL}/releases
; Instala só para o usuário atual: não pede administrador.
PrivilegesRequired=lowest
DefaultDirName={autopf}\{#MyAppName}
DisableProgramGroupPage=yes
DisableDirPage=auto
OutputDir=..\dist
OutputBaseFilename=LeagueVoiceOverlay-{#MyAppVersion}-setup
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\{#MyAppExe}
UninstallDisplayName={#MyAppName}
InfoBeforeFile=notice.txt
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; O app abre um mutex com este nome; o instalador pede para fechá-lo antes de atualizar ou desinstalar.
AppMutex=LeagueVoiceOverlay.SingleInstance
CloseApplications=yes
VersionInfoVersion={#MyAppVersion}
VersionInfoProductName={#MyAppName}

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "brazilianportuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[CustomMessages]
english.StartWithWindows=Start with Windows
brazilianportuguese.StartWithWindows=Iniciar com o Windows
english.Shortcuts=Shortcuts:
brazilianportuguese.Shortcuts=Atalhos:

[Tasks]
Name: "startup"; Description: "{cm:StartWithWindows}"; GroupDescription: "{cm:Shortcuts}"
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:Shortcuts}"; Flags: unchecked

[Files]
Source: "..\target\release\leaguevoice-overlay.exe"; DestDir: "{app}"; DestName: "{#MyAppExe}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExe}"; Tasks: desktopicon

[Registry]
; Mesmo valor que a opção "Iniciar com o Windows" do app usa.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "LeagueVoiceOverlay"; ValueData: """{app}\{#MyAppExe}"""; Tasks: startup
; Na desinstalação, remove o valor mesmo que tenha sido criado pelo app.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "LeagueVoiceOverlay"; Flags: uninsdeletevalue dontcreatekey

[Run]
Filename: "{app}\{#MyAppExe}"; Description: "{cm:LaunchProgram,{#MyAppName}}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; Cache de ícones de campeão. As configurações (%APPDATA%) ficam, para uma reinstalação.
Type: filesandordirs; Name: "{localappdata}\leaguevoice-overlay"
