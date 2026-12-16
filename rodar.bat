@echo off
cd /d "%~dp0"
if not exist target\release\SweiVideoTool.exe (
  cargo build --release || (pause & exit /b 1)
)
target\release\SweiVideoTool.exe
