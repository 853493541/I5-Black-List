# Runs elevated once at the end of Windows setup (install.bat), for the upgrade check (upgrade.ps1): a Chinese-named folder
# with no 8.3 short name, where v1.0.1 cannot reach its models by an ASCII path and so copies them to AppData\Local, and
# leave for the account's own test to serve the kit's feed on http://localhost:8765/ without elevation.
$base = 'C:\i5old'
$dir = Join-Path $base "$([char]0x6A21)$([char]0x4EFF)$([char]0x8005) $([char]0x65E7)$([char]0x7248)"
New-Item -ItemType Directory -Force $dir | Out-Null
$log = @("as $([Security.Principal.WindowsIdentity]::GetCurrent().Name) $(Get-Date -Format o)")
$log += "8dot3 C: " + ((fsutil 8dot3name query C: 2>&1) -join ' ')
$log += "strip: " + ((fsutil 8dot3name strip /f /s $base 2>&1) -join ' ')
$log += "users: " + ((icacls $base /grant '*S-1-5-32-545:(OI)(CI)F' /T /Q 2>&1) -join ' ')
$log += "feed: " + ((netsh http add urlacl url=http://localhost:8765/ 'sddl=D:(A;;GX;;;WD)' 2>&1) -join ' ')
$log += "short path: " + (New-Object -ComObject Scripting.FileSystemObject).GetFolder($dir).ShortPath
$log | Out-File (Join-Path $base 'setup.txt') -Encoding UTF8
