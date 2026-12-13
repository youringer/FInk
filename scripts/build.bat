@echo off
call "%~dp0env.bat"
cd /d "%~dp0.."
cargo build --workspace
if errorlevel 1 exit /b 1
echo.
echo 构建完成，产物在 E:\FInk\target\debug\
