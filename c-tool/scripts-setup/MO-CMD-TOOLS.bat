@echo off
chcp 65001 >nul
title Marketing Suite - Python CLI Tools
cd /d "%~dp0..\marketing-suite-local\marketing-suite" || exit /b 1
echo ============================================================
echo  MARKETING SUITE - BO SCRIPT PYTHON (CHAY TRUC TIEP WINDOWS)
echo ============================================================
echo  Thu muc: %CD%
echo   - python company_crawler.py --help
echo   - python seo_competitor.py --help
echo   - python wp_seo_autofix.py --help
echo   - python backlink_manager.py --help
echo   - python gsheet_sync.py --help
echo   - python acc-manager\acc.py list
echo.
cmd /k
