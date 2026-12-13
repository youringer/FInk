@echo off
call "%~dp0env.bat"
cd /d "%~dp0.."
cargo test --workspace
if errorlevel 1 exit /b 1
echo.
echo 全部测试通过
