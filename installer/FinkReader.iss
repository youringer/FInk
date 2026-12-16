; 枫阅桌面端 Inno Setup 6 安装包脚本
; 生成：FinkReader-<version>-x64.Setup.exe
; 需要 Inno Setup 6（https://jrsoftware.org/isinfo.php）

#define MyAppName "枫阅 桌面版"
#ifndef MyVersion
  #define MyVersion "1.0.1"
#endif
#define MyPublisher "youringer"
#define MyAppId "{{7A1B2C3D-4E5F-6A7B-8C9D-FinkReader000}}"

[Setup]
AppId={#MyAppId}
AppName={#MyAppName}
AppVersion={#MyVersion}
AppVerName={#MyAppName} {#MyVersion}
AppPublisher={#MyPublisher}
AppPublisherURL=https://github.com/youringer/FInk
AppSupportURL=https://github.com/youringer/FInk/issues
DefaultDirName={autopf}\FinkReader
DefaultGroupName={#MyAppName}
OutputDir=..\packages
OutputBaseFilename=FinkReader-{#MyVersion}-x64.Setup
Compression=lzma2
SolidCompression=yes
ArchitecturesInstallIn64BitMode=x64
WizardStyle=modern
UninstallDisplayIcon={app}\fink-app.exe
PrivilegesRequired=admin

[Languages]
Name: "chinesesimplified"; MessagesFile: "Languages\ChineseSimplified.isl"

[Tasks]
Name: "desktopicon"; Description: "创建桌面快捷方式"; GroupDescription: "其他:"; Flags: unchecked

[Files]
Source: "..\target\release\fink-app.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\fink.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\fink-app.exe"; IconFilename: "{app}\fink.ico"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\fink-app.exe"; IconFilename: "{app}\fink.ico"; Tasks: desktopicon

[Run]
Filename: "{app}\fink-app.exe"; Description: "启动枫阅 桌面版"; Flags: nowait postinstall skipifsilent

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "FinkReader"; ValueData: "{app}\fink-app.exe"; Flags: uninsdeletevalue; Tasks: desktopicon
