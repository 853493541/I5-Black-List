@echo off
rem Runs once at the end of Windows setup (dockur/windows OEM hook). The test runs in the signed-in desktop.
rem The upgrade check's Chinese-named folder without a short name, and its feed's address (elevated only here).
if exist "%~dp0oldfolder.ps1" powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0oldfolder.ps1"
rem The part livehime: 1 to 2 minutes, before the first check.
if exist "%~dp0livehime.ps1" powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0livehime.ps1"
copy /y "%~dp0test.ps1" "C:\ProgramData\i5test.ps1"
> "C:\ProgramData\Microsoft\Windows\Start Menu\Programs\StartUp\i5test.bat" echo powershell -NoProfile -ExecutionPolicy Bypass -File C:\ProgramData\i5test.ps1
start "" powershell -NoProfile -ExecutionPolicy Bypass -File C:\ProgramData\i5test.ps1
