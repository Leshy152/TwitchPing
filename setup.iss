#ifndef AppVersion
  #error AppVersion is required
#endif
[Setup]
AppId=GLGStudio.TwitchPing
AppName=Twitch Ping
AppVersion={#AppVersion}
AppPublisher=Leshy152
AppPublisherURL=https://github.com/Leshy152/TwitchPing
DefaultDirName={localappdata}\Programs\TwitchPing
DisableDirPage=no
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
WizardStyle=modern
Compression=lzma2
SolidCompression=yes
OutputDir=.
OutputBaseFilename=TwitchPing-Setup
SetupIconFile=TwitchPing.ico
UninstallDisplayIcon={app}\TwitchPing.exe
CloseApplications=yes
RestartApplications=no
VersionInfoVersion={#AppVersion}.0
[Languages]
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"
[Tasks]
Name: "desktopicon"; Description: "Создать ярлык на рабочем столе"; GroupDescription: "Ярлыки"
[Files]
Source: "TwitchPing.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "TwitchPingUpdater.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "WebView2Loader.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "WebView2\*.txt"; DestDir: "{app}\WebView2"; Flags: ignoreversion
Source: "README.md"; DestDir: "{app}"; Flags: ignoreversion
[Icons]
Name: "{userprograms}\Twitch Ping"; Filename: "{app}\TwitchPingUpdater.exe"; IconFilename: "{app}\TwitchPing.exe"; WorkingDir: "{app}"
Name: "{userdesktop}\Twitch Ping"; Filename: "{app}\TwitchPingUpdater.exe"; IconFilename: "{app}\TwitchPing.exe"; WorkingDir: "{app}"; Tasks: desktopicon
[Run]
Filename: "{app}\TwitchPingUpdater.exe"; Description: "Запустить Twitch Ping"; Flags: nowait postinstall skipifsilent
[UninstallDelete]
Type: files; Name: "{app}\TwitchPing.bak"
Type: files; Name: "{app}\TwitchPing.pending"
Type: files; Name: "{app}\TwitchPing.patch.json"
[Code]
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Cmd: String;
begin
  if CurUninstallStep = usUninstall then
    if RegQueryStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'TwitchPingOBS', Cmd) then
      if CompareText(Cmd, ExpandConstant('"{app}\TwitchPingUpdater.exe" --obs')) = 0 then
      begin
        RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'TwitchPingOBS');
        Sleep(2200);
      end;
end;
