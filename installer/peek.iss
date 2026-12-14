; Inno Setup Script for Peek Image & Video Viewer
[Setup]
AppId={{8E3F2A1B-4C5D-4E6F-9A0B-1C2D3E4F5A6B}
AppName=Peek
AppVersion=1.0.3
AppPublisher=leohaghighi
DefaultDirName={localappdata}\Programs\Peek
DefaultGroupName=Peek
AllowNoIcons=yes
PrivilegesRequired=lowest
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
Root: HKCU; Subkey: "Software\Classes\Applications\peek.exe"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "Peek"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Applications\peek.exe\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\peek.exe"" ""%1"""
Root: HKCU; Subkey: "Software\Classes\Applications\peek.exe\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\peek.exe,0"

; Supported image & video types for "Open with"
Root: HKCU; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".png"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".jpg"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".jpeg"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".webp"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".bmp"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".gif"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".tif"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".tiff"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".tga"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".ico"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".svg"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".exr"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".hdr"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".psd"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".jxr"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".heic"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".heif"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".avif"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".dng"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".mp4"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".mkv"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".mov"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".webm"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".avi"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".wmv"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\peek.exe\SupportedTypes"; ValueType: string; ValueName: ".m4v"; ValueData: ""

; Register in Windows Default Apps
Root: HKCU; Subkey: "Software\Peek\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "Peek"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Peek\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "Ultra-fast native Windows 11 image and video viewer"
Root: HKCU; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "Peek"; ValueData: "Software\Peek\Capabilities"; Flags: uninsdeletevalue

[Run]
Filename: "{app}\peek.exe"; Description: "{cm:LaunchProgram,Peek}"; Flags: nowait postinstall skipifsilent
