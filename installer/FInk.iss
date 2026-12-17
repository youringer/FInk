; 枫墨 FInk Inno Setup 6 安装包脚本
; 生成：FInk-<version>-x64.Setup.exe
; 需要 Inno Setup 6（https://jrsoftware.org/isinfo.php）

#define MyAppName "枫墨 FInk"
#ifndef MyVersion
  #define MyVersion "1.3.20"
#endif
#define MyPublisher "youringer"
#define MyAppId "{{8F3C1B7A-5D42-4E9A-B6C8-FInk0F2A}}"

[Setup]
AppId={{8F3C1B7A-5D42-4E9A-B6C8-F1A2B3C4D5E6}
AppName={#MyAppName}
AppVersion={#MyVersion}
AppVerName={#MyAppName} {#MyVersion}
AppPublisher={#MyPublisher}
AppPublisherURL=https://github.com/youringer/FInk
AppSupportURL=https://github.com/youringer/FInk/issues
DefaultDirName={autopf}\FInk
DefaultGroupName={#MyAppName}
OutputDir=..\packages
OutputBaseFilename=FInk-{#MyVersion}-x64.Setup
Compression=lzma2
SolidCompression=yes
ArchitecturesInstallIn64BitMode=x64
WizardStyle=modern
UninstallDisplayIcon={app}\FInk.exe
; UIA 超级置顶需安装到受保护路径（Program Files）且 exe 经 Authenticode 签名

[Languages]
; 中文语言包随项目自带（Inno Setup 官方安装不含中文），避免依赖系统 Languages 目录
Name: "chinesesimplified"; MessagesFile: "Languages\ChineseSimplified.isl"

[Tasks]
Name: "desktopicon"; Description: "创建桌面快捷方式"; GroupDescription: "其他:"; Flags: unchecked
Name: "startup"; Description: "开机启动"; GroupDescription: "其他:"; Flags: unchecked

[Files]
Source: "..\dist\FInk-{#MyVersion}-x64\FInk.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\FInk-{#MyVersion}-x64\fink.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\FInk-{#MyVersion}-x64\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\FInk-{#MyVersion}-x64\使用说明.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\FInk.exe"; IconFilename: "{app}\fink.ico"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\FInk.exe"; IconFilename: "{app}\fink.ico"; Tasks: desktopicon

[Run]
Filename: "{app}\FInk.exe"; Description: "启动枫墨 FInk"; Flags: nowait postinstall skipifsilent

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "FInk"; ValueData: "{app}\FInk.exe"; Flags: uninsdeletevalue; Tasks: startup
