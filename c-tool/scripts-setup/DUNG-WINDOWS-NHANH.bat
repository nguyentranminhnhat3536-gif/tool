@echo off
chcp 65001 >nul
echo Dang dung Acc Manager PC (3470) va AI Pool Router (18720)...
powershell -NoProfile -Command "foreach ($p in @(3470, 18720)) { Get-NetTCPConnection -LocalPort $p -State Listen -ErrorAction SilentlyContinue | Select-Object -ExpandProperty OwningProcess -Unique | ForEach-Object { Stop-Process -Id $_ -Force -ErrorAction SilentlyContinue; Write-Host \"[STOP] Port $p (PID $_)\" } }; Start-Sleep -Seconds 1"
echo Da dung xong.
