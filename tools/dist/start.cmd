@echo off
cd /d "%~dp0" || exit /b 1
".\xaihi.exe" init
set "result=%errorlevel%"
pause
exit /b %result%
