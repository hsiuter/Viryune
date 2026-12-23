@echo off
setlocal
cd /d "%~dp0"
if not exist node_modules\.bin\vite.cmd (
  call npm install --include=dev || goto failed
)
call npm run desktop:build || goto failed
echo Built src-tauri\target\release\viryune-studio.exe
pause
exit /b 0
:failed
echo Desktop build failed. See errors above.
pause
exit /b 1
