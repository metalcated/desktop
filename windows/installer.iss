; Mirador's Windows installer (Inno Setup 6). CI builds it after the release build:
;
;   ISCC /DAppVersion=0.1.26 /DSourceDir=<folder with mirador.exe and the WebView2 setup> windows\installer.iss
;
; scripts/windows-installer.sh builds both without Windows. /DWithoutWebView2Setup leaves
; Microsoft's WebView2 setup out, for a test on a PC known to have WebView2 (Windows 11).
;
; It installs for the signed-in user only, in %LOCALAPPDATA%\Programs\Mirador: no
; administrator password, and an update can run it again quietly (/VERYSILENT, and
; /RELAUNCH=1 to open Mirador after). Mail and settings live elsewhere (%APPDATA%\Mirador)
; and stay when Mirador is uninstalled.

#ifndef AppVersion
  #error Pass the version: /DAppVersion=x.y.z
#endif
#ifndef SourceDir
  #error Pass the folder with mirador.exe: /DSourceDir=...
#endif

[Setup]
; Never change: Windows knows the installed Mirador by it (updates, uninstall).
AppId={{EA2C3455-42BF-4AAB-B57E-AB229B114049}
AppName=Mirador
AppVersion={#AppVersion}
AppVerName=Mirador {#AppVersion}
AppPublisher=Mirador
AppPublisherURL=https://github.com/metalcated/mirador-desktop
AppSupportURL=https://github.com/metalcated/mirador-desktop
VersionInfoVersion={#AppVersion}
VersionInfoProductName=Mirador
VersionInfoDescription=Mirador Setup
; This user only: no UAC prompt, installed under %LOCALAPPDATA%\Programs.
PrivilegesRequired=lowest
DefaultDirName={autopf}\Mirador
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
WizardStyle=modern
SetupIconFile=..\assets\windows\mirador.ico
UninstallDisplayIcon={app}\mirador.exe
UninstallDisplayName=Mirador
OutputDir=..\target\installer
OutputBaseFilename=Mirador-Setup-{#AppVersion}
Compression=lzma2/max
SolidCompression=yes
; A running Mirador is asked to quit before its files are replaced (it quits on close).
CloseApplications=yes
RestartApplications=no
; Tells Windows the mail app registration below changed, so Default apps lists Mirador.
ChangesAssociations=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#SourceDir}\mirador.exe"; DestDir: "{app}"; Flags: ignoreversion
; The assistants' helper (src/bin/mirador-mcp.rs), started by assistants from here.
Source: "{#SourceDir}\mirador-mcp.exe"; DestDir: "{app}"; Flags: ignoreversion
; Microsoft's small library that finds WebView2. Only a build made with MinGW
; (scripts/windows-installer.sh) needs it beside it; MSVC links it into mirador.exe.
#if FileExists(SourceDir + "\WebView2Loader.dll")
Source: "{#SourceDir}\WebView2Loader.dll"; DestDir: "{app}"; Flags: ignoreversion
#endif
; Microsoft's WebView2 installer, run only on a PC without WebView2 (a few Windows 10s).
#ifndef WithoutWebView2Setup
Source: "{#SourceDir}\MicrosoftEdgeWebview2Setup.exe"; DestDir: "{tmp}"; Flags: deleteafterinstall; Check: NeedsWebView2
#endif

[Icons]
; The id Windows knows Mirador's toasts and taskbar button by (src/notify_windows.rs).
Name: "{autoprograms}\Mirador"; Filename: "{app}\mirador.exe"; AppUserModelID: "dev.metalcated.mirador"
Name: "{autodesktop}\Mirador"; Filename: "{app}\mirador.exe"; AppUserModelID: "dev.metalcated.mirador"; Tasks: desktopicon

[Registry]
; Mirador writes these itself at start (its toasts' name and icon, and the mirador: link a
; toast opens); listed here so uninstalling takes them away.
Root: HKCU; Subkey: "Software\Classes\mirador"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\dev.metalcated.mirador"; Flags: uninsdeletekey
; The COM class Windows calls with a toast click (ACTIVATOR in src/notify_windows.rs).
Root: HKCU; Subkey: "Software\Classes\CLSID\{{4F72E309-55FE-42F5-8C60-0CA184233428}"; Flags: uninsdeletekey
; Mirador as a mail app for mailto: links (src/mail_app_windows.rs), for this user like the
; rest. Windows then offers it in Settings › Apps › Default apps; only the user can choose
; it there (Settings › General › Default mail app opens that page). It is never made the
; default here. The ProgID starts Mirador with the link, which hands it to a running Mirador
; (src/one_instance.rs).
Root: HKCU; Subkey: "Software\Classes\Mirador.Url.mailto"; ValueType: string; ValueName: ""; ValueData: "URL:MailTo Protocol"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Mirador.Url.mailto"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Mirador.Url.mailto"; ValueType: string; ValueName: "FriendlyTypeName"; ValueData: "Mirador email link"
Root: HKCU; Subkey: "Software\Classes\Mirador.Url.mailto\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\mirador.exe"",0"
Root: HKCU; Subkey: "Software\Classes\Mirador.Url.mailto\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\mirador.exe"" ""%1"""
Root: HKCU; Subkey: "Software\Clients\Mail\Mirador"; ValueType: string; ValueName: ""; ValueData: "Mirador"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Clients\Mail\Mirador\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "Mirador"
Root: HKCU; Subkey: "Software\Clients\Mail\Mirador\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "A calm, fast email client."
Root: HKCU; Subkey: "Software\Clients\Mail\Mirador\Capabilities"; ValueType: string; ValueName: "ApplicationIcon"; ValueData: """{app}\mirador.exe"",0"
Root: HKCU; Subkey: "Software\Clients\Mail\Mirador\Capabilities\URLAssociations"; ValueType: string; ValueName: "mailto"; ValueData: "Mirador.Url.mailto"
Root: HKCU; Subkey: "Software\Clients\Mail\Mirador\Capabilities\FileAssociations"; ValueType: string; ValueName: ".eml"; ValueData: "Mirador.eml"
Root: HKCU; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "Mirador"; ValueData: "Software\Clients\Mail\Mirador\Capabilities"; Flags: uninsdeletevalue
; Mirador in Open with for .eml files (src/eml_files.rs), which open in a window of their own.
; Never made their default here: the app they open with stays the user's choice.
Root: HKCU; Subkey: "Software\Classes\Mirador.eml"; ValueType: string; ValueName: ""; ValueData: "Email message"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Mirador.eml\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\mirador.exe"",0"
Root: HKCU; Subkey: "Software\Classes\Mirador.eml\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\mirador.exe"" ""%1"""
Root: HKCU; Subkey: "Software\Classes\.eml\OpenWithProgids"; ValueType: none; ValueName: "Mirador.eml"; Flags: uninsdeletevalue

[Run]
#ifndef WithoutWebView2Setup
Filename: "{tmp}\MicrosoftEdgeWebview2Setup.exe"; Parameters: "/silent /install"; StatusMsg: "Installing Microsoft Edge WebView2..."; Check: NeedsWebView2; Flags: waituntilterminated
#endif
Filename: "{app}\mirador.exe"; Description: "Open Mirador"; Flags: nowait postinstall skipifsilent
; An update Mirador runs quietly once it has quit (src/update_windows.rs): /RELAUNCH=1 when
; the person asked to restart into the new version.
Filename: "{app}\mirador.exe"; Flags: nowait; Check: RelaunchAsked

[Code]
// Emails and the message editor are drawn by WebView2. Windows 11 has it; it is looked
// up where its installer records it, for the machine and for this user.
const
  WebView2Key = 'Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';

function HasWebView2(Root: Integer; Key: String): Boolean;
var
  Version: String;
begin
  Result := RegQueryStringValue(Root, Key, 'pv', Version) and (Version <> '') and (Version <> '0.0.0.0');
end;

function RelaunchAsked: Boolean;
begin
  Result := ExpandConstant('{param:RELAUNCH|0}') = '1';
end;

function NeedsWebView2: Boolean;
begin
  Result := not (HasWebView2(HKLM, 'SOFTWARE\WOW6432Node\' + WebView2Key)
    or HasWebView2(HKLM, 'SOFTWARE\' + WebView2Key)
    or HasWebView2(HKCU, 'Software\' + WebView2Key));
end;

// Open at login (Settings › General) is Mirador's own value in the user's Run key
// (src/system.rs): uninstalling takes it away, so Windows doesn't try to start a Mirador
// that is gone.
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
    RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'Mirador');
end;
