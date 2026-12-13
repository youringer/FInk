@echo off
rem 枫墨 FInk 统一构建环境：所有缓存与产物锁在 E 盘，保护紧张的 C 盘
set "CARGO_HOME=E:\cargo-home"
set "CARGO_TARGET_DIR=E:\FInk\target"

rem 临时文件也导到 E 盘：dlltool/npm 等会在 TEMP 写大量 .o，避免撑爆 C 盘
if not exist "E:\FInk\tmp" mkdir "E:\FInk\tmp"
set "TEMP=E:\FInk\tmp"
set "TMP=E:\FInk\tmp"

rem MinGW：gpui 依赖链需要 dlltool.exe（windows-strings / windows-result）
if exist "D:\arke\tools\mingw\mingw64\bin\dlltool.exe" (
    set "PATH=D:\arke\tools\mingw\mingw64\bin;%PATH%"
) else if exist "%~dp0..\tools\mingw\mingw64\bin\dlltool.exe" (
    set "PATH=%~dp0..\tools\mingw\mingw64\bin;%PATH%"
)
