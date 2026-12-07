# The 2.0 full download on a clean Windows 10 (no Visual C++ redistributable): unzip it as a new player does, read the
# sample lobby, start the app, and record what it loaded. Results go to the host's shared folder (out\).
if ([Security.Principal.WindowsIdentity]::GetCurrent().IsSystem) { exit }
$share = '\\host.lan\Data'
for ($i = 0; $i -lt 60 -and -not (Test-Path $share); $i++) { Start-Sleep 5 }
$out = Join-Path $share 'out'
if (Test-Path (Join-Path $out 'started.txt')) { exit }
New-Item -ItemType Directory -Force $out | Out-Null
"started $(Get-Date -Format o) as $env:USERNAME" | Out-File (Join-Path $out 'started.txt')
Start-Transcript (Join-Path $out 'transcript.txt') | Out-Null
$r = [ordered]@{}
try {
  $cv = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
  $r.windows = "$($cv.ProductName) $($cv.DisplayVersion) build $($cv.CurrentBuild).$($cv.UBR) ($($cv.EditionID))"
  $r.ui_language = (Get-UICulture).Name
  $r.system_locale = (Get-WinSystemLocale).Name
  $r.ansi_code_page = (Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Nls\CodePage').ACP
  $r.scale_dpi = (Get-ItemProperty 'HKCU:\Control Panel\Desktop\WindowMetrics' -ErrorAction SilentlyContinue).AppliedDPI
  $r.system32_msvcp140 = Test-Path "$env:windir\System32\msvcp140.dll"
  $r.system32_vcruntime140 = Test-Path "$env:windir\System32\vcruntime140.dll"
  $r.vc_redist_installed = [bool](Get-ItemProperty 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\VisualStudio\14.0\VC\Runtimes\x64' -ErrorAction SilentlyContinue)
  $r.gpu = (Get-CimInstance Win32_VideoController | ForEach-Object Name) -join '; '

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
  $r.runtime_from_own_folder = -not ($mods | Where-Object { $want -contains $_.ModuleName.ToLower() -and -not $_.FileName.StartsWith($root) })
  $r.working_set_mb = [math]::Round((($procs | Measure-Object WorkingSet64 -Sum).Sum) / 1MB, 1)
  $cpu0 = ($procs | Measure-Object CPU -Sum).Sum; Start-Sleep 20; $cpu1 = (Get-Process -Id $procs.Id -ErrorAction SilentlyContinue | Measure-Object CPU -Sum).Sum
  $r.idle_cpu_percent = [math]::Round(($cpu1 - $cpu0) / 20 / [Environment]::ProcessorCount * 100, 2)

  # A picture of the desktop with the app's first window on it.
  Add-Type -AssemblyName System.Windows.Forms, System.Drawing
  $b = [Windows.Forms.SystemInformation]::VirtualScreen
  $bmp = New-Object Drawing.Bitmap $b.Width, $b.Height
  [Drawing.Graphics]::FromImage($bmp).CopyFromScreen($b.Location, [Drawing.Point]::Empty, $b.Size)
  $bmp.Save((Join-Path $out 'desktop.png'), [Drawing.Imaging.ImageFormat]::Png)

  $data = Join-Path $env:APPDATA 'BlackListDetect'
  $logs = Get-ChildItem $env:APPDATA -Recurse -Filter '*.log' -ErrorAction SilentlyContinue | Select-Object -First 5
  foreach ($l in $logs) { Copy-Item $l.FullName (Join-Path $out ("app-" + $l.Name)) -ErrorAction SilentlyContinue }
} catch {
  $r.error = "$_ at $($_.InvocationInfo.PositionMessage)"
}
$r | ConvertTo-Json | Out-File (Join-Path $out 'result.json') -Encoding UTF8
Stop-Transcript | Out-Null
"done $(Get-Date -Format o)" | Out-File (Join-Path $out 'done.txt')
