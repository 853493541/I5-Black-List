# Runs elevated once at the end of Windows setup (install.bat), for the part livehime: installs bilibili's 直播姬 silently
# from the shared folder. setups.ps1 then uses the capture parts of its folder (stream_livehime.py); 直播姬 itself is never
# opened, and a copy its installer opens is closed.
$share = '\\host.lan\Data'
for ($i = 0; $i -lt 60 -and -not (Test-Path $share); $i++) { Start-Sleep 5 }
$setup = 'C:\ProgramData\livehime-setup.exe'
Copy-Item (Join-Path $share 'livehime-setup.exe') $setup
$clock = [Diagnostics.Stopwatch]::StartNew()
$p = Start-Process $setup -PassThru -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/SP-'
$null = $p.Handle  # held, or Windows forgets the exit code with the process
if ($p.WaitForExit(600000)) { $word = "exit $($p.ExitCode)" } else { $p | Stop-Process -Force; $word = 'still up, stopped' }
Get-Process livehime* -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
$found = Get-ChildItem 'C:\Program Files\bililive\livehime' -Recurse -Filter 'obs.dll' -ErrorAction SilentlyContinue | ForEach-Object FullName
"$word after $([math]::Round($clock.Elapsed.TotalSeconds)) s; obs.dll: $found" | Out-File 'C:\ProgramData\livehime-setup.txt' -Encoding UTF8
