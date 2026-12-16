@echo off
setlocal
cd /d "%~dp0"

if exist ".venv\Scripts\activate.bat" (
    call ".venv\Scripts\activate.bat"
)

where python >nul 2>nul
if errorlevel 1 (
    echo Python not found. Install Python 3.10+ and enable PATH.
    pause
    exit /b 1
)

echo Starting Nuoi Kenh Facebook Pro v3 ...
echo Open http://localhost:8501
echo Default: Graph API only. Read POLICY.md
echo.
python -m streamlit run app.py --server.headless true
pause
