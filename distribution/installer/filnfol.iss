; The installer of Filnfol. Compiled by make_installer.ps1, which passes the version and the files.

#ifndef AppVersion
  #error Run make_installer.ps1 instead of compiling this file directly.
#endif

[Setup]
; Never change AppId: Windows recognizes an installed copy by it.
AppId={{7806BEC3-F476-49E4-9343-513692B79BCF}
AppName=Filnfol
AppVersion={#AppVersion}
AppPublisher=The Hello World Writer
AppCopyright=Copyright (c) 1997-2026 The Hello World Writer
AppPublisherURL=https://www.thehelloworldwriter.com/
AppSupportURL=https://www.thehelloworldwriter.com/contact/
AppUpdatesURL=https://www.thehelloworldwriter.com/filnfol/
UninstallDisplayName=Filnfol
UninstallDisplayIcon={app}\filnfol.exe
VersionInfoVersion={#AppVersion}
VersionInfoDescription=Filnfol Setup

SetupArchitecture=x64
MinVersion=10.0

; For the current user, without administrator rights, unless the user chooses all users.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
DefaultDirName={autopf}\The Hello World Writer\Filnfol
DisableProgramGroupPage=yes
LicenseFile={#FilesDir}\LICENSE.txt

WizardStyle=modern dynamic windows11
SetupIconFile=..\..\crates\filnfol\assets\filnfol.ico
WizardImageFile=assets\wizard.png
WizardImageFileDynamicDark=assets\wizard.png
WizardSmallImageFile=assets\wizard-small.png
WizardSmallImageFileDynamicDark=assets\wizard-small.png
WizardImageBackColor=none
WizardSmallImageBackColor=none

Compression=lzma2/max
SolidCompression=yes
OutputBaseFilename=Filnfol-{#AppVersion}-windows-x64-setup

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#FilesDir}\filnfol.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#FilesDir}\README.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#FilesDir}\LICENSE.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Filnfol"; Filename: "{app}\filnfol.exe"
Name: "{autodesktop}\Filnfol"; Filename: "{app}\filnfol.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\filnfol.exe"; Description: "{cm:LaunchProgram,Filnfol}"; Flags: nowait postinstall skipifsilent
