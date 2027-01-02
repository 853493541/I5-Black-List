# The 2.0 full download on a clean Windows 10 (no Visual C++ redistributable): unzip it as a new player does, read the
# sample lobby, start the app, and record what it loaded. Results go to the host's shared folder (out\).
# With setups.txt in the shared folder, the first sign-in ends by setting the screen to 150 % and restarting; the next
# sign-in runs setups.ps1 (pinyin, dialogs and the real-input checks at 150 %).
if ([Security.Principal.WindowsIdentity]::GetCurrent().IsSystem) { exit }
$share = '\\host.lan\Data'
for ($i = 0; $i -lt 60 -and -not (Test-Path $share); $i++) { Start-Sleep 5 }
$out = Join-Path $share 'out'
$setups = Test-Path (Join-Path $share 'setups.txt')
if (Test-Path (Join-Path $out 'done.txt')) { exit }
if ($setups -and (Test-Path (Join-Path $out 'base-done.txt'))) {
  if (Test-Path (Join-Path $out 'setups-started.txt')) { exit }
  Copy-Item (Join-Path $share 'setups.ps1') 'C:\ProgramData\i5setups.ps1' -Force
  & powershell -NoProfile -ExecutionPolicy Bypass -File 'C:\ProgramData\i5setups.ps1'
  exit
}
if (Test-Path (Join-Path $out 'started.txt')) { exit }
New-Item -ItemType Directory -Force $out | Out-Null
"started $(Get-Date -Format o) as $env:USERNAME" | Out-File (Join-Path $out 'started.txt')
Start-Transcript (Join-Path $out 'transcript.txt') | Out-Null
$r = [ordered]@{}
try {
  $cv = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
  $r.windows = "$($cv.ProductName) $($cv.DisplayVersion)$($cv.ReleaseId) build $($cv.CurrentBuild).$($cv.UBR) ($($cv.EditionID))"
  $r.ui_language = (Get-UICulture).Name
  $r.system_locale = (Get-WinSystemLocale).Name
  $r.ansi_code_page = (Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Nls\CodePage').ACP
  $r.scale_dpi = (Get-ItemProperty 'HKCU:\Control Panel\Desktop\WindowMetrics' -ErrorAction SilentlyContinue).AppliedDPI
  $r.system32_msvcp140 = Test-Path "$env:windir\System32\msvcp140.dll"
  $r.system32_vcruntime140 = Test-Path "$env:windir\System32\vcruntime140.dll"
  $r.vc_redist_installed = [bool](Get-ItemProperty 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\VisualStudio\14.0\VC\Runtimes\x64' -ErrorAction SilentlyContinue)
  $r.gpu = (Get-CimInstance Win32_VideoController | ForEach-Object Name) -join '; '
  # The Windows account: a Chinese name puts Chinese in the profile, APPDATA and TEMP paths.
  $r.user_name = $env:USERNAME
  $r.profile = $env:USERPROFILE
  $r.appdata = $env:APPDATA
  $r.temp = $env:TEMP
  $r.profile_has_non_ascii = [bool]($env:USERPROFILE -match '[^\x00-\x7F]')
  $fso = New-Object -ComObject Scripting.FileSystemObject
  $r.profile_short_path = $fso.GetFolder($env:USERPROFILE).ShortPath
  $r.input_methods = ((Get-WinUserLanguageList) | ForEach-Object { "$($_.LanguageTag): $($_.InputMethodTips -join ',')" }) -join '; '
  Add-Type -AssemblyName System.Windows.Forms
  $r.screen = "$([Windows.Forms.Screen]::PrimaryScreen.Bounds.Width)x$([Windows.Forms.Screen]::PrimaryScreen.Bounds.Height)"

  $zip = Get-ChildItem $share -Filter 'BlackListDetect-*-full.zip' | Select-Object -First 1
  $base = Join-Path ([Environment]::GetFolderPath('Desktop')) "$([char]0x6A21)$([char]0x4EFF)$([char]0x8005) $([char]0x65B0)"
  New-Item -ItemType Directory -Force $base | Out-Null
  Add-Type -AssemblyName System.IO.Compression.FileSystem
  [IO.Compression.ZipFile]::ExtractToDirectory($zip.FullName, $base)
  $root = Join-Path $base 'BlackListDetect'
  $r.unzipped_to = $root
  $exe = Get-ChildItem (Join-Path $root 'runtime') -Filter '*.exe' | Select-Object -First 1
  $launcher = Get-ChildItem $root -Filter '*.exe' | Select-Object -First 1
  $r.files_in_release = (Get-ChildItem $root -Recurse -File | Measure-Object).Count

  # 1. The name reader end to end on the sample lobby (made-up names).
  $sample = Join-Path $share 'sample-lobby.jpg'
  $so = Join-Path $out 'check-stdout.txt'; $se = Join-Path $out 'check-stderr.txt'
  $t = Measure-Command { $p = Start-Process $exe.FullName -ArgumentList @('check', "`"$sample`"") -WorkingDirectory $root -RedirectStandardOutput $so -RedirectStandardError $se -PassThru -Wait }
  $r.check_exit = $p.ExitCode
  $r.check_exit_hex = '0x{0:X8}' -f $p.ExitCode  # 0xC0000139: a function this Windows lacks; 0xC0000135: a DLL missing
  $r.check_seconds = [math]::Round($t.TotalSeconds, 1)
  $r.check_seats = @(Get-Content $so -Encoding UTF8 | Where-Object { $_.Length -ge 2 -and $_.Substring(0, 2).Trim() -match '^\d+$' }).Count

  # 2. The app started as a player does: seconds to a window, what it loaded, memory and CPU at rest.
  $sw = [Diagnostics.Stopwatch]::StartNew()
  Start-Process $launcher.FullName -WorkingDirectory $root
  $shown = $null
  while ($sw.Elapsed.TotalSeconds -lt 180) {
    $procs = Get-Process | Where-Object { $_.Path -and $_.Path.StartsWith($root) }
    if ($procs | Where-Object { $_.MainWindowHandle -ne 0 }) { $shown = $sw.Elapsed.TotalSeconds; break }
    Start-Sleep -Milliseconds 250
  }
  $r.window_shown_s = if ($shown) { [math]::Round($shown, 2) } else { $null }
  Start-Sleep 15
  $procs = Get-Process | Where-Object { $_.Path -and $_.Path.StartsWith($root) }
  $r.processes = ($procs | ForEach-Object { "$($_.ProcessName) '$($_.MainWindowTitle)'" }) -join '; '
  $mods = foreach ($p in $procs) { try { $p.Modules } catch {} }
  $want = 'onnxruntime.dll', 'msvcp140.dll', 'vcruntime140.dll', 'vcruntime140_1.dll'
  $r.runtime_dlls = ($mods | Where-Object { $want -contains $_.ModuleName.ToLower() } | ForEach-Object { $_.FileName } | Sort-Object -Unique) -join '; '
  # Only when the running app's DLLs were seen: with no process there is nothing from outside either.
  $r.runtime_from_own_folder = [bool]$mods -and -not ($mods | Where-Object { $want -contains $_.ModuleName.ToLower() -and -not $_.FileName.StartsWith($root) })
  $r.working_set_mb = [math]::Round((($procs | Measure-Object WorkingSet64 -Sum).Sum) / 1MB, 1)
  $cpu0 = ($procs | Measure-Object CPU -Sum).Sum; Start-Sleep 20; $cpu1 = (Get-Process -Id $procs.Id -ErrorAction SilentlyContinue | Measure-Object CPU -Sum).Sum
  $r.idle_cpu_percent = [math]::Round(($cpu1 - $cpu0) / 20 / [Environment]::ProcessorCount * 100, 2)

  # A picture of the desktop with the app's first window on it.
  Add-Type -AssemblyName System.Windows.Forms, System.Drawing
  $b = [Windows.Forms.SystemInformation]::VirtualScreen
  $bmp = New-Object Drawing.Bitmap $b.Width, $b.Height
  [Drawing.Graphics]::FromImage($bmp).CopyFromScreen($b.Location, [Drawing.Point]::Empty, $b.Size)
  $bmp.Save((Join-Path $out 'desktop.png'), [Drawing.Imaging.ImageFormat]::Png)

  # The app's data folder under the account's APPDATA (Chinese when the account name is): written, and its log clean.
  $data = Join-Path $env:APPDATA 'BlackListDetect'
  $r.data_folder = $data
  $r.data_files = (Get-ChildItem $data -ErrorAction SilentlyContinue | ForEach-Object Name) -join ', '
  $r.settings_written = Test-Path (Join-Path $data 'settings.json')
  $applog = Join-Path $data 'logs\app.log'
  $r.app_log_written = Test-Path $applog
  if ($r.app_log_written) {
    $lines = Get-Content $applog -Encoding UTF8
    $start = $lines | Select-String '==== Start (\S+) \(Rust' | Select-Object -Last 1
    if ($start) { $r.app_version = $start.Matches[0].Groups[1].Value }
    $r.app_log_problem_lines = @($lines | Where-Object { $_ -match 'ERROR|WARN|panic|failed|失败' }) | Select-Object -First 12
  }
  $logs = Get-ChildItem $env:APPDATA -Recurse -Filter '*.log' -ErrorAction SilentlyContinue | Select-Object -First 5
  foreach ($l in $logs) { Copy-Item $l.FullName (Join-Path $out ("app-" + $l.Name)) -ErrorAction SilentlyContinue }
} catch {
  $r.error = "$_ at $($_.InvocationInfo.PositionMessage)"
}
# What Windows itself logged about a program that would not start (a missing function or DLL, a crash).
$r.windows_errors = @(Get-WinEvent -FilterHashtable @{ LogName = 'Application'; Level = 1, 2; StartTime = (Get-Date).AddMinutes(-30) } -ErrorAction SilentlyContinue |
  Select-Object -First 8 | ForEach-Object { "$($_.ProviderName): $($_.Message -replace '\s+', ' ')".Substring(0, [math]::Min(400, "$($_.ProviderName): $($_.Message -replace '\s+', ' ')".Length)) })
$r | ConvertTo-Json | Out-File (Join-Path $out 'result.json') -Encoding UTF8
Stop-Transcript | Out-Null
if (Test-Path (Join-Path $share 'upgrade.ps1')) {
  # Then the update from v1.0.1 in a Chinese-named folder to 2.0 through the private kit's feed (upgrade.ps1).
  Get-Process | Where-Object { $_.Path -and $_.Path.StartsWith($root) } | Stop-Process -Force -ErrorAction SilentlyContinue
  Copy-Item (Join-Path $share 'upgrade.ps1') 'C:\ProgramData\i5upgrade.ps1' -Force
  & powershell -NoProfile -ExecutionPolicy Bypass -File 'C:\ProgramData\i5upgrade.ps1'
}
if (Test-Path (Join-Path $share 'upgrade.txt')) {
  # The 1.0.1 -> 2.0 update with the private test kit, here on Windows 10 as the signed-in account (not elevated), as a
  # player opens the kit: tools/upgrade_check.py --kit runs v1.0.1 filled with data, and again with the three extreme
  # 批量导入 lists pasted in by v1.0.1's own code, and with a big 嘉宾 list (read back by 2.0's own store code too, store_dump.exe),
  # and the README's steps with the kit's .bat files, has its updater fetch 2.0 from the kit's own feed (serve.ps1), starts 2.0
  # and reads the data back with v1.0.1's code. Results in out\upgrade\.
  $u = [ordered]@{}
  $up = Join-Path $out 'upgrade'
  New-Item -ItemType Directory -Force $up | Out-Null
  try {
    Get-Process | Where-Object { $_.Path -and $root -and $_.Path.StartsWith($root) } | Stop-Process -Force -ErrorAction SilentlyContinue
    $py = 'C:\i5py\python.exe'
    Copy-Item (Join-Path $share 'py\python-installer.exe') "$env:TEMP\python-installer.exe"
    $setup = Start-Process "$env:TEMP\python-installer.exe" -PassThru -ArgumentList '/quiet', 'InstallAllUsers=0', 'TargetDir=C:\i5py',
      'Include_launcher=0', 'Include_test=0', 'Include_doc=0', 'Shortcuts=0', 'PrependPath=0'
    if (-not $setup.WaitForExit(600000)) { $setup | Stop-Process -Force; throw 'the Python installer did not finish in 10 minutes' }
    & $py -m pip install -q --no-index --find-links (Join-Path $share 'py\wheels') psutil 2>&1 | Out-File (Join-Path $up 'pip.txt')
    $u.python = (& $py --version 2>&1) -join ' '
    Copy-Item (Join-Path $share 'upgrade-repo') 'C:\i5upgrade-repo' -Recurse -Force
    # The kit where a player puts it: on the desktop, in a folder with Chinese and a space.
    $kit = Join-Path ([Environment]::GetFolderPath('Desktop')) "$([char]0x5347)$([char]0x7EA7) $([char]0x6D4B)$([char]0x8BD5)"
    Copy-Item (Join-Path $share 'kit') $kit -Recurse -Force
    $u.kit = $kit
    $u.kit_files = (Get-ChildItem $kit | ForEach-Object Name) -join ', '
    $work = Join-Path $env:USERPROFILE "i5 $([char]0x5347)$([char]0x7EA7)"
    $t = Measure-Command {
      $pyargs = @('-I', '-X', 'utf8', 'tools\upgrade_check.py', '--kit', "`"$kit`"", '--extreme', 'tests\fixtures\extreme', '--out', "`"$work`"")
      if (Test-Path 'C:\i5upgrade-repo\tools\store_dump.exe') { $pyargs += @('--store-dump', 'tools\store_dump.exe') }
      $p = Start-Process $py -PassThru -WorkingDirectory 'C:\i5upgrade-repo' -RedirectStandardOutput (Join-Path $up 'stdout.txt') `
        -RedirectStandardError (Join-Path $up 'stderr.txt') -ArgumentList $pyargs
      if (-not $p.WaitForExit(90 * 60000)) { $p | Stop-Process -Force; $u.timed_out = $true }
    }
    $u.exit = $p.ExitCode
    $u.minutes = [math]::Round($t.TotalMinutes, 1)
    foreach ($f in 'report.json', 'report.md') { Copy-Item (Join-Path $work $f) $up -ErrorAction SilentlyContinue }
  } catch {
    $u.error = "$_ at $($_.InvocationInfo.PositionMessage)"
  }
  $u | ConvertTo-Json | Out-File (Join-Path $up 'result.json') -Encoding UTF8
}
if ($setups) {
  # 150 % (the custom scale Windows applies at the next sign-in), 1920x1080 kept, then a restart; the account signs in
  # again by itself and the Startup entry runs setups.ps1.
  Get-Process | Where-Object { $_.Path -and $_.Path.StartsWith($root) } | Stop-Process -Force -ErrorAction SilentlyContinue
  # 开机启动 as a player who turned it on has it, for the sign-in after this restart (setups.ps1 looks at what came up).
  # The app writes the Run entry itself: at start it points an entry that is there at its own launcher (autostart.rs,
  # refresh), so it is given the entry of a copy in another folder. 使用声明 agreed and 环境测试 done for this version:
  # without them the first start shows its window, 开机启动 or not (life.rs, start_quiet). The account's own APPDATA,
  # as a sign-in start has no other; its settings are put back by setups.ps1.
  $auto = Join-Path $out 'autostart'
  New-Item -ItemType Directory -Force $auto | Out-Null
  try {
    if (-not $r.app_version) { throw 'the app''s version is not in its log (==== Start)' }
    $settings = Join-Path $env:APPDATA 'BlackListDetect\settings.json'
    if (Test-Path $settings) { Copy-Item $settings 'C:\ProgramData\i5settings-before.json' -Force }
    $agreed = @{ disclaimer_accepted = $true; env_checked = $r.app_version; welcomed = $true } | ConvertTo-Json
    [IO.File]::WriteAllText($settings, $agreed)  # without a BOM
    $run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
    if (-not (Test-Path $run)) { New-Item $run -Force | Out-Null }
    Set-ItemProperty $run -Name BlackListDetect -Value "`"C:\i5old\$($launcher.Name)`" --background"
    $wanted = "`"$($launcher.FullName)`" --background"
    Start-Process $launcher.FullName -ArgumentList '--background' -WorkingDirectory $root
    for ($i = 0; $i -lt 60 -and (Get-ItemProperty $run).BlackListDetect -ne $wanted; $i++) { Start-Sleep 1 }
    $entry = (Get-ItemProperty $run).BlackListDetect
    $word = if ($entry -eq $wanted) { 'PASS' } else { 'FAIL' }
    $line = "$word the app writes its own 开机启动 entry: wanted $wanted, after $i s it is $entry"
    Set-ItemProperty $run -Name BlackListDetect -Value $wanted  # the sign-in is tried either way
    Start-Sleep 3
  } catch { $line = "FAIL 开机启动 could not be set up: $_ at $($_.InvocationInfo.PositionMessage -replace '\s+', ' ')" }
  [IO.File]::WriteAllText((Join-Path $auto 'stdout.txt'), "$line`n")
  Get-Process | Where-Object { $_.Path -and $_.Path.StartsWith($root) } | Stop-Process -Force -ErrorAction SilentlyContinue
  Set-ItemProperty 'HKCU:\Control Panel\Desktop' -Name LogPixels -Value 144 -Type DWord
  Set-ItemProperty 'HKCU:\Control Panel\Desktop' -Name Win8DpiScaling -Value 1 -Type DWord
  "base done $(Get-Date -Format o)" | Out-File (Join-Path $out 'base-done.txt')
  shutdown /r /t 5 /f
} else {
  "done $(Get-Date -Format o)" | Out-File (Join-Path $out 'done.txt')
}
