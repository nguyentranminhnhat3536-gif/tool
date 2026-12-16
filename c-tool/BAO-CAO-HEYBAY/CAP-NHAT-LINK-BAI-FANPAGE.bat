@echo off
chcp 65001 >nul
wsl.exe -d Ubuntu -u ethan -- python3 -B /mnt/c/TOOL/marketing-suite-local/marketing-suite/heybay_post_queue.py
if errorlevel 1 (
  pause
  exit /b 1
)
start "" "https://docs.google.com/spreadsheets/d/1DT45HpW8VspdNwib25Owlmg2N69yLr1K1kfmOicT5II/edit?gid=1575264085#gid=1575264085"
pause
