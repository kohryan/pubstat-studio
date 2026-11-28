; Pemasang Windows Pubstat Studio (Inno Setup 6).
; Dipakai oleh .github/workflows/build.yml:
;   ISCC.exe /DAppVersion=0.2.0 /DSourceExe=..\..\target\release\publikasi-studio.exe pubstat-studio.iss
; Dipasang per pengguna (tanpa hak admin) agar bisa dipakai di komputer kantor.

#ifndef AppVersion
  #define AppVersion "0.2.0"
#endif
#ifndef SourceExe
  #define SourceExe "..\..\target\release\publikasi-studio.exe"
#endif

[Setup]
AppId={{6F0B7A52-3C1E-4C8B-9D1A-5B0C2E7F4A11}
AppName=Pubstat Studio
AppVersion={#AppVersion}
AppPublisher=BPS
DefaultDirName={autopf}\Pubstat Studio
DefaultGroupName=Pubstat Studio
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\..\target\dist
OutputBaseFilename=PubstatStudio-Setup-{#AppVersion}-x64
SetupIconFile=PubstatStudio.ico
UninstallDisplayIcon={app}\Pubstat Studio.exe
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ChangesAssociations=yes

[Languages]
; Bahasa Indonesia tidak ikut di Inno Setup bawaan runner GitHub: pemasang memakai bahasa Inggris.
Name: "en"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "Pubstat Studio.exe"; Flags: ignoreversion

[Icons]
Name: "{group}\Pubstat Studio"; Filename: "{app}\Pubstat Studio.exe"
Name: "{autodesktop}\Pubstat Studio"; Filename: "{app}\Pubstat Studio.exe"; Tasks: desktopicon

[Registry]
; Berkas .pubstat dibuka dengan Pubstat Studio.
Root: HKA; Subkey: "Software\Classes\.pubstat"; ValueType: string; ValueName: ""; ValueData: "PubstatStudio.Document"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\PubstatStudio.Document"; ValueType: string; ValueName: ""; ValueData: "Publikasi Pubstat Studio"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\PubstatStudio.Document\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\Pubstat Studio.exe,0"
Root: HKA; Subkey: "Software\Classes\PubstatStudio.Document\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\Pubstat Studio.exe"" ""%1"""

[Run]
Filename: "{app}\Pubstat Studio.exe"; Description: "{cm:LaunchProgram,Pubstat Studio}"; Flags: nowait postinstall skipifsilent
