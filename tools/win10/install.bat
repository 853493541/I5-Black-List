@echo off
rem Runs once at the end of Windows setup (dockur/windows OEM hook). The test runs in the signed-in desktop.
copy /y "%~dp0test.ps1" "C:\ProgramData\i5test.ps1"
> "C:\ProgramData\Microsoft\Windows\Start Menu\Programs\StartUp\i5test.bat" echo powershell -NoProfile -ExecutionPolicy Bypass -File C:\ProgramData\i5test.ps1
start "" powershell -NoProfile -ExecutionPolicy Bypass -File C:\ProgramData\i5test.ps1
