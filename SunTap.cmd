@echo off
cd /d "%~dp0"
if not exist release\SunTap.exe (
  powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File .\install.ps1
  if errorlevel 1 (pause & exit /b 1)
)
start "" "release\SunTap.exe"

