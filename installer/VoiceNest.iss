; Compilar desde build-windows.ps1 para Windows x64.
; La versión llega desde build-windows.ps1 cuando se compila una etiqueta vX.Y.Z.
#ifndef Version
  #define Version "0.1.1"
#endif

[Setup]
AppId={{2BCEF0C4-180A-4622-B39E-52DA26194CCA}
AppName=VoiceNest
AppVersion={#Version}
DefaultDirName={localappdata}\Programs\VoiceNest
DefaultGroupName=VoiceNest
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir=..\dist
OutputBaseFilename=VoiceNest-Setup-x64
SetupIconFile=..\assets\voicenest.ico
UninstallDisplayIcon={app}\VoiceNest.exe
WizardStyle=modern
Compression=lzma2
SolidCompression=yes
CloseApplications=yes

[Languages]
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Files]
Source: "..\target\x86_64-pc-windows-msvc\release\voicenest.exe"; DestDir: "{app}"; DestName: "VoiceNest.exe"; Flags: ignoreversion

[Icons]
Name: "{group}\VoiceNest"; Filename: "{app}\VoiceNest.exe"; IconFilename: "{app}\VoiceNest.exe"

[Run]
Filename: "{app}\VoiceNest.exe"; Description: "{cm:LaunchProgram,VoiceNest}"; Flags: nowait postinstall skipifsilent
; Al actualizar desde la propia app (instalación silenciosa con /relanzar=1), VoiceNest vuelve a abrirse.
Filename: "{app}\VoiceNest.exe"; Flags: nowait; Check: Relanzar

[Code]
function Relanzar: Boolean;
begin
  Result := ExpandConstant('{param:relanzar|0}') = '1';
end;
