@echo off
setlocal
cd /d "%~dp0"

set "PYTHON_COMMAND=python"
where py.exe >nul 2>nul
if not errorlevel 1 set "PYTHON_COMMAND=py -3"
%PYTHON_COMMAND% -c "import sys; raise SystemExit(sys.version_info < (3, 10))" >nul 2>nul
if errorlevel 1 (
    echo Cai Python 3.10 hoac moi hon, sau do mo lai tep nay.
    pause
    exit /b 1
)

if not exist ".venv\Scripts\python.exe" (
    %PYTHON_COMMAND% -m venv .venv
    if errorlevel 1 goto failed
)
".venv\Scripts\python.exe" -c "import requests" >nul 2>nul
if errorlevel 1 (
    echo Dang cai thu vien cho cong cu SEO...
    ".venv\Scripts\python.exe" -m pip install -r "marketing-suite\requirements.txt"
    if errorlevel 1 goto failed
)
echo Trinh duyet se mo giao dien Marketing Suite. Giu cua so nay mo de su dung.
".venv\Scripts\python.exe" -B -X utf8 dashboard.py %*
if errorlevel 1 goto failed
exit /b 0

:failed
echo Marketing Suite gap loi khi khoi dong. Xem thong bao o tren.
pause
exit /b 1
