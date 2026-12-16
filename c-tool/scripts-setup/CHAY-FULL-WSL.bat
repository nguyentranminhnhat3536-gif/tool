@echo off
chcp 65001 >nul
title Marketing Suite FULL (WSL2 Ubuntu - 3462 + 18720)

echo Dang khoi dong Full Marketing Suite ^(3462^) + AI Pool ^(18720^) trong WSL2...
wsl -d Ubuntu -u ethan -- bash -c "bash ~/start-local.sh"
if errorlevel 1 (
    echo [LOI] Khong khoi dong duoc Marketing Suite trong WSL2.
    pause
    exit /b 1
)

for /f "usebackq delims=" %%T in (`wsl -d Ubuntu -u ethan -- cat /home/ethan/marketing-suite/.token`) do set "SUITE_TOKEN=%%T"
if defined SUITE_TOKEN (
    echo.
    echo Dang mo trinh duyet: http://localhost:3462/?token=%SUITE_TOKEN%
    start "" "http://localhost:3462/?token=%SUITE_TOKEN%"
) else (
    start "" "http://localhost:3462/"
)

echo.
echo ============================================================
echo  GIU CUA SO NAY MO TRONG KHI DUNG TOOL ^(de WSL2 khong tu tat^)
echo  Nhan Ctrl+C hoac chay DUNG-FULL-WSL.bat de dung tool.
echo ============================================================
echo.
wsl -d Ubuntu -u ethan -- bash -c "trap 'bash ~/stop-local.sh; exit 0' INT TERM; tail -f ~/marketing-suite/logs/marketing-suite.log ~/marketing-suite/logs/ai-pool.log"
