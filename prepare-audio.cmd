@echo off
setlocal
cd /d "%~dp0"
node driver/build.mjs --check
if errorlevel 1 echo Driver kit check incomplete. Source download can still proceed.
set "SRC=driver\upstream\Windows-driver-samples"
if exist "%SRC%" (
 echo Existing source directory found. No overwrite or update attempted.
 goto verify
)
git clone --depth 1 --filter=blob:none --sparse https://github.com/microsoft/Windows-driver-samples.git "%SRC%" || goto failed
git -C "%SRC%" sparse-checkout set --skip-checks audio/sysvad wil || goto failed
git -C "%SRC%" submodule update --init --recursive -- wil || goto failed
:verify
if not exist "%SRC%\audio\sysvad\adapter.cpp" goto failed
if not exist "%SRC%\wil\include\wil\result.h" goto failed
git -C "%SRC%" rev-parse HEAD || goto failed
echo SysVAD and WIL sources ready. No drivers built or installed.
pause
exit /b 0
:failed
echo Source setup incomplete. Keep this output for diagnosis.
pause
exit /b 1

