; Lanternfall's Windows installer (Inno Setup 6). Built by scripts\package.ps1 -Installer, which
; stages the game into a folder and passes it in:
;
;   ISCC.exe /DStageDir=<staged game> /DVersion=<x.y.z> /DOutputDir=<dist> /DOutputName=<file>
;            [/DIconFile=<lanternfall.ico>] installer\windows\lanternfall.iss
;
; Upgrades: AppId never changes, so a newer setup finds the old install, reuses its folder and
; replaces it (assets\ and content\ are wiped first so files dropped from the game don't linger).
; Saves aren't in the install folder (they're in %APPDATA%\Lanternfall), so installing,
; upgrading and uninstalling never touch them.
;
; Installs per user by default (no admin prompt, into %LOCALAPPDATA%\Programs\Lanternfall);
; the first page lets the player pick "all users" instead.

#ifndef StageDir
  #error Pass /DStageDir=<folder holding lanternfall.exe, assets\ and content\>
#endif
#ifndef Version
  #error Pass /DVersion=<x.y.z>
#endif
#ifndef OutputDir
  #define OutputDir "dist"
#endif
#ifndef OutputName
  #define OutputName "lanternfall-" + Version + "-windows-x86_64-setup"
#endif
; Windows' file version must be numbers only: "0.2.0-beta.1" -> "0.2.0".
#define NumericVersion Copy(Version, 1, (Pos("-", Version) > 0 ? Pos("-", Version) - 1 : Len(Version)))

[Setup]
; NEVER change this: it's how a new version finds the old install to upgrade.
AppId={{44633A5E-6E8C-481F-B609-FD50D5D50EBB}
AppName=Lanternfall
AppVersion={#Version}
AppVerName=Lanternfall {#Version}
AppPublisher=Panda Studios
AppPublisherURL=https://github.com/thePanda-X/lanternfall
AppSupportURL=https://github.com/thePanda-X/lanternfall/issues
AppUpdatesURL=https://github.com/thePanda-X/lanternfall/releases
AppCopyright=Copyright (c) 2026 Panda Studios
VersionInfoVersion={#NumericVersion}
VersionInfoProductName=Lanternfall
VersionInfoDescription=Lanternfall Setup
DefaultDirName={autopf}\Lanternfall
DefaultGroupName=Lanternfall
DisableProgramGroupPage=yes
; Per-user by default; the player may switch to an all-users install (asks for admin).
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir={#OutputDir}
OutputBaseFilename={#OutputName}
#ifdef IconFile
SetupIconFile={#IconFile}
#endif
UninstallDisplayIcon={app}\lanternfall.exe
UninstallDisplayName=Lanternfall
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
; A running game holds its files open: offer to close it, and don't restart it ourselves.
CloseApplications=yes
RestartApplications=no
ShowLanguageDialog=auto
UsePreviousLanguage=no

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "ptbr"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[CustomMessages]
en.RustNote=Lanternfall compiles your code with the Rust compiler, which is installed separately (free, from https://rustup.rs). The game checks for it on the title screen and walks you through it if it's missing.
es.RustNote=Lanternfall compila tu código con el compilador de Rust, que se instala aparte (gratis, desde https://rustup.rs). El juego lo busca en la pantalla de título y te guía si falta.
ptbr.RustNote=Lanternfall compila seu código com o compilador do Rust, que é instalado à parte (grátis, em https://rustup.rs). O jogo procura por ele na tela de título e te orienta se estiver faltando.
en.ReadMe=Read me (installing Rust, troubleshooting)
es.ReadMe=Léeme (instalar Rust, problemas frecuentes)
ptbr.ReadMe=Leia-me (instalar o Rust, problemas comuns)

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[InstallDelete]
; Upgrades start from clean data folders: a file the new version dropped must not linger.
Type: filesandordirs; Name: "{app}\assets"
Type: filesandordirs; Name: "{app}\content"

[Files]
Source: "{#StageDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\Lanternfall"; Filename: "{app}\lanternfall.exe"; WorkingDir: "{app}"
Name: "{autodesktop}\Lanternfall"; Filename: "{app}\lanternfall.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\README-PLAYERS.txt"; Description: "{cm:ReadMe}"; Flags: postinstall shellexec skipifsilent unchecked
Filename: "{app}\lanternfall.exe"; Description: "{cm:LaunchProgram,Lanternfall}"; Flags: postinstall nowait skipifsilent

[Code]
// The "Rust is separate" note, shown under the Ready to Install page's summary.
procedure InitializeWizard;
var
  Note: TNewStaticText;
begin
  Note := TNewStaticText.Create(WizardForm);
  Note.Parent := WizardForm.ReadyPage;
  Note.Caption := CustomMessage('RustNote');
  Note.WordWrap := True;
  Note.Left := WizardForm.ReadyMemo.Left;
  Note.Width := WizardForm.ReadyMemo.Width;
  WizardForm.ReadyMemo.Height := WizardForm.ReadyMemo.Height - ScaleY(48);
  Note.Top := WizardForm.ReadyMemo.Top + WizardForm.ReadyMemo.Height + ScaleY(8);
  Note.Height := ScaleY(40);
end;
