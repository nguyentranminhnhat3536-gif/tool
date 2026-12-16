@echo off
chcp 65001 >nul
title HeyBay Marketing Suite — Windows Local Browser (0%% Ubuntu/WSL)
cd /d "C:\TOOL\marketing-suite-local\marketing-suite"
python -u "C:\TOOL\marketing-suite-local\marketing-suite\start_windows_suite.py" --open
pause
