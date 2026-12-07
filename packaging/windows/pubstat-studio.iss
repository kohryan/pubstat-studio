; Pemasang Windows Pusaka Studio (Inno Setup 6).
; Dipakai oleh .github/workflows/build.yml:
;   ISCC.exe /DAppVersion=0.3.0 /DSourceExe=..\..\target\release\publikasi-studio.exe pubstat-studio.iss
; Dipasang per pengguna (tanpa hak admin) agar bisa dipakai di komputer kantor.

#ifndef AppVersion
  #define AppVersion "0.3.0"
#endif
#ifndef SourceExe
  #define SourceExe "..\..\target\release\publikasi-studio.exe"
#endif

[Setup]
AppId={{6F0B7A52-3C1E-4C8B-9D1A-5B0C2E7F4A11}
AppName=Pusaka Studio
AppVersion={#AppVersion}
AppPublisher=BPS
DefaultDirName={autopf}\Pusaka Studio
DefaultGroupName=Pusaka Studio
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\..\target\dist
OutputBaseFilename=PusakaStudio-Setup-{#AppVersion}-x64
SetupIconFile=PusakaStudio.ico
UninstallDisplayIcon={app}\Pusaka Studio.exe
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
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "Pusaka Studio.exe"; Flags: ignoreversion
; Preset publikasi (mis. Provinsi Jawa Timur Dalam Angka).
Source: "..\templates\*"; DestDir: "{app}\templates"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\Pusaka Studio"; Filename: "{app}\Pusaka Studio.exe"
Name: "{autodesktop}\Pusaka Studio"; Filename: "{app}\Pusaka Studio.exe"; Tasks: desktopicon

[Registry]
; Berkas .pubstat dibuka dengan Pusaka Studio.
Root: HKA; Subkey: "Software\Classes\.pubstat"; ValueType: string; ValueName: ""; ValueData: "PusakaStudio.Document"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\PusakaStudio.Document"; ValueType: string; ValueName: ""; ValueData: "Publikasi Pusaka Studio"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\PusakaStudio.Document\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\Pusaka Studio.exe,0"
Root: HKA; Subkey: "Software\Classes\PusakaStudio.Document\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\Pusaka Studio.exe"" ""%1"""
Root: HKA; Subkey: "Software\Classes\.pubbook"; ValueType: string; ValueName: ""; ValueData: "PusakaStudio.Document"; Flags: uninsdeletevalue

[Run]
Filename: "{app}\Pusaka Studio.exe"; Description: "{cm:LaunchProgram,Pusaka Studio}"; Flags: nowait postinstall skipifsilent
