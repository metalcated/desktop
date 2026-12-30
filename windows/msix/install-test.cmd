@echo off
rem Installs the package beside this file for testing. install-test.ps1 says what it does.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0install-test.ps1" %*
echo.
pause
