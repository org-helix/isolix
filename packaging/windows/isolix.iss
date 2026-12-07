; isolix installer for Windows (Inno Setup 6).
;
; Build isolix first, then from the repository root:
;   iscc packaging\windows\isolix.iss
; The installer lands in dist\isolix-windows-setup.exe.
;
; Installs for the current user by default: no administrator rights, no UAC prompt.
; IT staff can install for every user of the machine with:  isolix-windows-setup.exe /ALLUSERS
; Silent install:  isolix-windows-setup.exe /VERYSILENT /SUPPRESSMSGBOXES

#define AppName "isolix"
#define Exe "..\..\target\release\isolix.exe"
#ifndef AppVersion
  #define AppVersion GetStringFileInfo(Exe, "ProductVersion")
#endif

[Setup]
; Never change AppId: it is how Windows recognises isolix for updates and uninstall.
AppId={{5212E978-7F28-458A-BA7A-53843CEADC7A}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=Helix
AppPublisherURL=https://github.com/org-helix
AppSupportURL=https://github.com/org-helix/isolix/issues
AppUpdatesURL=https://github.com/org-helix/isolix/releases
VersionInfoVersion={#AppVersion}
VersionInfoProductName={#AppName}
VersionInfoDescription={#AppName} setup

DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
DisableDirPage=auto
DisableReadyPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=commandline
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0

ChangesAssociations=yes
CloseApplications=yes
UninstallDisplayIcon={app}\isolix.exe
UninstallDisplayName={#AppName}

WizardStyle=modern
SetupIconFile=..\..\assets\icon\isolix.ico
WizardImageFile=wizard-100.bmp,wizard-125.bmp,wizard-150.bmp,wizard-200.bmp
WizardSmallImageFile=wizard-small-100.bmp,wizard-small-125.bmp,wizard-small-150.bmp,wizard-small-200.bmp
ShowLanguageDialog=auto

OutputDir=..\..\dist
OutputBaseFilename=isolix-windows-setup
Compression=lzma2/max
SolidCompression=yes

[Languages]
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
fr.AssocDesc=Ouvrir les fichiers .isolix avec isolix
en.AssocDesc=Open .isolix files with isolix
fr.FileType=Diagramme isolix
en.FileType=isolix diagram

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "assoc"; Description: "{cm:AssocDesc}"

[Files]
Source: "{#Exe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}\licenses"; Flags: ignoreversion
Source: "..\..\assets\fonts\OFL-*.txt"; DestDir: "{app}\licenses"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\isolix.exe"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\isolix.exe"; Tasks: desktopicon

[Registry]
; .isolix files open in isolix (HKA = current user, or the machine with /ALLUSERS).
Root: HKA; Subkey: "Software\Classes\.isolix"; ValueType: string; ValueName: ""; ValueData: "isolix.Diagram"; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: assoc
Root: HKA; Subkey: "Software\Classes\.isolix"; ValueType: string; ValueName: "Content Type"; ValueData: "application/x-isolix"; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: assoc
Root: HKA; Subkey: "Software\Classes\.isolix\OpenWithProgids"; ValueType: string; ValueName: "isolix.Diagram"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty; Tasks: assoc
Root: HKA; Subkey: "Software\Classes\isolix.Diagram"; ValueType: string; ValueName: ""; ValueData: "{cm:FileType}"; Flags: uninsdeletekey; Tasks: assoc
Root: HKA; Subkey: "Software\Classes\isolix.Diagram\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\isolix.exe,0"; Tasks: assoc
Root: HKA; Subkey: "Software\Classes\isolix.Diagram\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\isolix.exe"" ""%1"""; Tasks: assoc
Root: HKA; Subkey: "Software\Classes\Applications\isolix.exe"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Applications\isolix.exe\SupportedTypes"; ValueType: string; ValueName: ".isolix"; ValueData: ""

[Run]
Filename: "{app}\isolix.exe"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent
