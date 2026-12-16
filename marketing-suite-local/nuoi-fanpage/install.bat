@echo off
setlocal
cd /d "%~dp0"

echo ============================================
echo  Nuoi Kenh Facebook Pro v3 - installer
echo  Compliance-first (Graph API default)
echo ============================================
echo.

where python >nul 2>nul
if errorlevel 1 (
    echo [ERROR] Python not found. Install Python 3.10+ and add to PATH.
    pause
    exit /b 1
)

echo [1/3] Creating virtual environment .venv ...
if not exist ".venv" (
    python -m venv .venv
)
call ".venv\Scripts\activate.bat"

echo [2/3] Upgrading pip ...
python -m pip install --upgrade pip

echo [3/3] Installing Python packages ...
pip install -r requirements.txt
if errorlevel 1 (
    echo [ERROR] pip install failed.
    pause
    exit /b 1
)

echo.
echo Playwright browsers are OPTIONAL (only if you enable browser mode).
echo To install later:  playwright install chromium
echo.
echo Done!
echo Next: run.bat
echo Then open http://localhost:8501
echo Read POLICY.md before enabling browser automation.
echo.
pause
