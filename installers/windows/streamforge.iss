#ifndef AppVersion
  #error AppVersion required
#endif
#define RootDir "..\.."
[Setup]
AppId=StreamForge.Juanppdev
AppName=StreamForge
AppVersion={#AppVersion}
AppPublisher=Juanppdev
AppPublisherURL=https://github.com/juanppdev/streamforge
DefaultDirName={localappdata}\Programs\StreamForge
DefaultGroupName=StreamForge
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir={#RootDir}\dist
OutputBaseFilename=StreamForge-Setup-{#AppVersion}-x64
SetupIconFile={#RootDir}\assets\icons\streamforge.ico
UninstallDisplayIcon={app}\streamforge.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no
[Tasks]
Name: desktopicon; Description: "Create a desktop shortcut"; Flags: unchecked
[Files]
Source: "{#RootDir}\target\release\streamforge.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#RootDir}\target\release\streamforge-updater.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#RootDir}\build\msvc-runtime\x64\*.dll"; DestDir: "{app}"; Flags: ignoreversion
[Icons]
Name: "{group}\StreamForge"; Filename: "{app}\streamforge.exe"
Name: "{autodesktop}\StreamForge"; Filename: "{app}\streamforge.exe"; Tasks: desktopicon
[Run]
Filename: "{app}\streamforge.exe"; Description: "Launch StreamForge"; Flags: nowait postinstall skipifsilent
