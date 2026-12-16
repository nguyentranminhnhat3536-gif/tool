@echo off
setlocal
set "EXT_DIR=C:\TOOL\marketing-suite-local\extension"
set "PROF_DIR=C:\TOOL\marketing-suite-local\extension-profile"
set "TOKEN_FILE=C:\TOOL\app\token.txt"
if not exist "%TOKEN_FILE%" set "TOKEN_FILE=C:\TOOL\marketing-suite-local\marketing-suite\.token"

set "TOKEN="
if exist "%TOKEN_FILE%" set /p TOKEN=<"%TOKEN_FILE%"

set "EDGE=C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"
if not exist "%EDGE%" set "EDGE=C:\Program Files\Microsoft\Edge\Application\msedge.exe"
if not exist "%EDGE%" (
  echo Khong tim thay Microsoft Edge tren may nay.
  pause
  exit /b 1
)

if not exist "%PROF_DIR%" mkdir "%PROF_DIR%"

if not "%TOKEN%"=="" (
  powershell -NoProfile -Command "$cfg = @{ serverUrl='http://127.0.0.1:3462'; panelToken='%TOKEN%' } | ConvertTo-Json; [System.IO.File]::WriteAllText('%EXT_DIR%\local-config.json', $cfg, (New-Object System.Text.UTF8Encoding($false)))" >nul 2>&1
  start "" "%EDGE%" --user-data-dir="%PROF_DIR%" --load-extension="%EXT_DIR%" --no-first-run --no-default-browser-check "https://www.facebook.com/" "http://localhost:3462/?token=%TOKEN%"
) else (
  start "" "%EDGE%" --user-data-dir="%PROF_DIR%" --load-extension="%EXT_DIR%" --no-first-run --no-default-browser-check "https://www.facebook.com/" "http://localhost:3462/"
)
exit /b 0
