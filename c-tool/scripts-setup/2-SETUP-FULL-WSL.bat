@echo off
chcp 65001 >nul
title Buoc 2 - Tu dong Setup va Chay Full Marketing Suite trong WSL2

echo ==================================================================
echo  BUOC 2: GIAI NEN, CAI DAT & KHOI DONG FULL MARKETING SUITE (WSL2)
echo ==================================================================
echo.

set "DISTRO="
for /f "usebackq delims=" %%D in (`powershell -NoProfile -Command "(wsl -l -q 2>$null) -replace '\0','' | ForEach-Object { $_.Trim() } | Where-Object { $_ -match '^Ubuntu' } | Select-Object -First 1"`) do set "DISTRO=%%D"

if not defined DISTRO (
    echo Chua thay Ubuntu duoc dang ky trong WSL. Dang thu khoi tao Ubuntu...
    where ubuntu.exe >nul 2>&1
    if not errorlevel 1 (
        ubuntu.exe install --root
    ) else (
        wsl --install -d Ubuntu-24.04 --no-launch
    )
    for /f "usebackq delims=" %%D in (`powershell -NoProfile -Command "(wsl -l -q 2>$null) -replace '\0','' | ForEach-Object { $_.Trim() } | Where-Object { $_ -match '^Ubuntu' } | Select-Object -First 1"`) do set "DISTRO=%%D"
)

if not defined DISTRO (
    echo [LOI] Chua mo duoc WSL2 Ubuntu!
    echo Hay dam bao ban da chon Start -^> Power -^> RESTART ^(khong phai Shut down^) de Windows ap dung xong Virtual Machine Platform.
    pause
    exit /b 1
)

echo Da phat hien WSL distro: %DISTRO%
echo.
echo [1/3] Dang giai nen goi tool vao ~/install-suite trong %DISTRO%...
wsl -d "%DISTRO%" -- bash -lc "set -e; mkdir -p ~/install-suite; rm -rf ~/install-suite/marketing-suite-local; tar -xzf /mnt/c/TOOL/marketing-suite-windows-full-20261130.tar.gz -C ~/install-suite"
if errorlevel 1 (
    echo [LOI] Giai nen that bai!
    pause
    exit /b 1
)

echo.
echo [2/3] Dang chay setup-wsl.sh ^(nhap mat khau sudo Ubuntu neu duoc hoi^)...
wsl -d "%DISTRO%" -- bash -lc "set -e; cd ~/install-suite/marketing-suite-local; bash setup-wsl.sh; sudo apt-get install -y python3-cryptography >/dev/null 2>&1 || true"
if errorlevel 1 (
    echo [LOI] setup-wsl.sh gap su co, vui long xem log phia tren.
    pause
    exit /b 1
)

echo.
echo [3/3] Dang khoi dong Full Marketing Suite ^(3462^) + AI Pool ^(18720^)...
wsl -d "%DISTRO%" -- bash -lc "bash ~/start-local.sh"
if errorlevel 1 (
    echo [LOI] Khong khoi dong duoc Marketing Suite.
    pause
    exit /b 1
)

for /f "usebackq delims=" %%T in (`wsl -d "%DISTRO%" -- bash -lc "cat ~/marketing-suite/.token 2>/dev/null || true"`) do set "SUITE_TOKEN=%%T"
if defined SUITE_TOKEN (
    echo.
    echo Dang mo trinh duyet: http://localhost:3462/?token=%SUITE_TOKEN%
    start "" "http://localhost:3462/?token=%SUITE_TOKEN%"
) else (
    start "" "http://localhost:3462/"
)

echo.
echo ==================================================================
echo  XONG! Lan sau chi can click dup: c:\TOOL\CHAY-FULL-WSL.bat
echo  De dung tool, click dup:         c:\TOOL\DUNG-FULL-WSL.bat
echo ==================================================================
echo.
pause
