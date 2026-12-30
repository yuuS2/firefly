[Setup]
AppName=Baixador
AppVersion=0.1.0
DefaultDirName={autopf}\Baixador
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\target
OutputBaseFilename=Baixador-Setup
[Files]
Source: "..\target\release\baixador.exe"; DestDir: "{app}"
Source: "..\deps\*.exe"; DestDir: "{app}"; Excludes: "vc_redist.x64.exe"
Source: "..\deps\vc_redist.x64.exe"; DestDir: "{tmp}"; Flags: deleteafterinstall
[Icons]
Name: "{autoprograms}\Baixador"; Filename: "{app}\baixador.exe"
Name: "{autodesktop}\Baixador"; Filename: "{app}\baixador.exe"
[Run]
Filename: "{tmp}\vc_redist.x64.exe"; Parameters: "/install /quiet /norestart"; StatusMsg: "Instalando Visual C++..."
Filename: "{app}\baixador.exe"; Description: "Abrir o Baixador"; Flags: postinstall nowait skipifsilent
