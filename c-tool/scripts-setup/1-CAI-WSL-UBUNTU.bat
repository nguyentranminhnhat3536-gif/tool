@echo off
chcp 65001 >nul
title Buoc 1 - Cai dat WSL2 + Ubuntu 24.04 cho Marketing Suite

:: Tu dong xin quyen Administrator (UAC) neu chua co
net session >nul 2>&1
if not %errorlevel%==0 (
    echo Dang xin quyen Administrator de bat WSL2 va cai Ubuntu 24.04...
    powershell -NoProfile -Command "Start-Process -FilePath '%~f0' -Verb RunAs"
    exit /b
)

set "LOG=%~dp0wsl-install.log"
echo === BAT DAU CAI WSL2 (%DATE% %TIME%) === > "%LOG%"

echo ==================================================================
echo  BUOC 1: BAT WSL2 + CAI UBUNTU 24.04 CHO FULL MARKETING SUITE
echo ==================================================================
echo.

echo [1/4] Dang bat Microsoft-Windows-Subsystem-Linux...
dism.exe /online /enable-feature /featurename:Microsoft-Windows-Subsystem-Linux /all /norestart
set "RC1=%errorlevel%"
echo [1/4] WSL feature exit=%RC1% >> "%LOG%"

echo.
echo [2/4] Dang bat VirtualMachinePlatform...
dism.exe /online /enable-feature /featurename:VirtualMachinePlatform /all /norestart
set "RC2=%errorlevel%"
echo [2/4] VMP feature exit=%RC2% >> "%LOG%"

echo.
echo [3/4] Dang dat mac dinh WSL 2 va cap nhat WSL...
wsl --set-default-version 2
wsl --update
echo [3/4] wsl update exit=%errorlevel% >> "%LOG%"

echo.
echo [4/4] Dang tai va cai dat Ubuntu 24.04 (co the mat 1-3 phut)...
wsl --install -d Ubuntu-24.04 --no-launch
set "RC4=%errorlevel%"
echo [4/4] ubuntu install exit=%RC4% >> "%LOG%"

echo === HOAN TAT (%DATE% %TIME%) RC1=%RC1% RC2=%RC2% RC4=%RC4% === >> "%LOG%"
echo.
echo ==================================================================
echo  HOAN TAT BUOC 1! (Ma ket qua: WSL=%RC1%, VMP=%RC2%, Ubuntu=%RC4%)
echo  (Ma 0 hoac 3010 = THANH CONG, 3010 nghia la can Restart may)
echo.
echo  VIEC CAN LAM TIEP THEO:
echo   1. KHOI DONG LAI MAY TINH (Restart) 1 lan.
echo   2. Sau khi vao lai Windows, mo "Ubuntu 24.04" trong Start Menu
echo      (neu hoi tao username va mat khau thi nhap vao).
echo   3. Click dup file: c:\TOOL\2-SETUP-FULL-WSL.bat
echo      (hoac nhan lai cho AI de minh tu chay tiep Buoc 2).
echo ==================================================================
echo.
pause
