@echo off
chcp 65001 >nul
echo Dang xuat Bao cao KPI Seeding & Lead B2B HeyBay...
wsl -d Ubuntu -u ethan -- python3 /home/ethan/marketing-suite/heybay_weekly_report.py
echo.
echo Da xuat xong vao thu muc: C:\TOOL\BAO-CAO-HEYBAY\
explorer "C:\TOOL\BAO-CAO-HEYBAY"
pause
