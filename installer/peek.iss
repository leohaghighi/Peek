; Inno Setup Script for Peek Image & Video Viewer
#ifndef MyAppVersion
  #define MyAppVersion "1.0.3"
#endif

[Setup]
AppId={{8E3F2A1B-4C5D-4E6F-9A0B-1C2D3E4F5A6B}
AppName=Peek
AppVersion={#MyAppVersion}
VersionInfoVersion={#MyAppVersion}
AppPublisher=leohaghighi
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DefaultDirName={autopf}\Peek
DefaultGroupName=Peek
AllowNoIcons=yes
PrivilegesRequired=admin
OutputDir=Output
OutputBaseFilename=Peek-Setup-x64
SetupIconFile=..\assets\peek.ico
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\peek.exe

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\target\release\peek.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "ffmpeg\ffmpeg.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "ffmpeg\ffprobe.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Peek"; Filename: "{app}\peek.exe"
Name: "{autodesktop}\Peek"; Filename: "{app}\peek.exe"; Tasks: desktopicon

[Registry]
; Register Peek in Windows "Open with" menu & Default Apps
Root: HKA; Subkey: "Software\Classes\Applications\peek.exe"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "Peek"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Applications\peek.exe\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\peek.exe"" ""%1"""
Root: HKA; Subkey: "Software\Classes\Applications\peek.exe\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\peek.exe,0"

; Supported image & video types for "Open with"
Root: HKA; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".png"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".jpg"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".jpeg"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".webp"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".bmp"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".gif"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".tif"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".tiff"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".tga"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".ico"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".svg"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".exr"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".hdr"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".psd"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".jxr"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".heic"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".heif"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".avif"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".dng"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".mp4"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".mkv"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".mov"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".webm"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".avi"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".wmv"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".m4v"; ValueData: ""

; Register in Windows Default Apps
Root: HKA; Subkey: "Software\Peek\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "Peek"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Peek\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "Ultra-fast native Windows 11 image and video viewer"
Root: HKA; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "Peek"; ValueData: "Software\Peek\Capabilities"; Flags: uninsdeletevalue

[Run]
Filename: "{app}\peek.exe"; Description: "{cm:LaunchProgram,Peek}"; Flags: nowait postinstall skipifsilent
