@echo off
setlocal
set "GenLoginShortcut=%APPDATA%\Microsoft\Windows\Start Menu\Programs\GenLogin.lnk"

if not exist "%GenLoginShortcut%" (
    >&2 echo GenLogin shortcut missing. Install GenLogin or restore its Start Menu shortcut.
    exit /b 1
)

start "" "%GenLoginShortcut%"
exit /b %errorlevel%
