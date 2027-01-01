; A1 Mini Handwriter v4.0 - Inno Setup 6 Windows Installer
[Setup]
AppId={{8F4E2A91-6C3D-4B18-9F52-7D3A1C9E4020}
AppName=A1 Mini Handwriter
AppVersion=4.1
AppVerName=A1 Mini Handwriter v4.1
AppPublisher=A1 Mini Handwriter
DefaultDirName={localappdata}\Programs\A1 Mini Handwriter
DefaultGroupName=A1 Mini Handwriter
OutputDir=..\dist
OutputBaseFilename=A1MiniHandwriter_Setup
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\A1MiniHandwriter.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
PrivilegesRequired=lowest
CloseApplications=yes
ArchitecturesInstallIn64BitMode=x64compatible
DisableProgramGroupPage=yes

[Languages]
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\target\release\A1MiniHandwriter.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\icon.ico"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\A1 Mini Handwriter"; Filename: "{app}\A1MiniHandwriter.exe"; IconFilename: "{app}\icon.ico"
Name: "{group}\Удалить A1 Mini Handwriter"; Filename: "{uninstallexe}"
Name: "{userdesktop}\A1 Mini Handwriter"; Filename: "{app}\A1MiniHandwriter.exe"; IconFilename: "{app}\icon.ico"; Tasks: desktopicon

[Run]
Filename: "{app}\A1MiniHandwriter.exe"; Description: "{cm:LaunchProgram,A1 Mini Handwriter}"; Flags: nowait postinstall skipifsilent
