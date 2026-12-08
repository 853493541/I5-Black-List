# The update from v1.0.1 installed in a Chinese-named folder with no ASCII short name (C:\i5old\模仿者 旧版, made at
# setup by oldfolder.ps1), as on a player's PC: v1.0.1's name reader cannot open its models there, so it copies them to
# %LOCALAPPDATA%\BlackListDetect\models, or %PROGRAMDATA%\BlackListDetect\models when the account's own folder has
# Chinese characters and no short name either (about 99 MB). Then v1.0.1's own updater takes 2.0 from the private test kit's
# feed (the upgrade-check run's kit, in the shared folder), the launcher lays it over and starts 2.0, and the check is
# that 2.0 deleted the copy and kept the data. The data folder is this test's own, under the Chinese-named profile.
# Results: out\upgrade-result.json.
$share = '\\host.lan\Data'
$out = Join-Path $share 'out'
Start-Transcript (Join-Path $out 'upgrade-transcript.txt') | Out-Null
$r = [ordered]@{}
$app = "$([char]0x6A21)$([char]0x4EFF)$([char]0x8005)$([char]0x5C0F)$([char]0x5DE5)$([char]0x5177).exe"  # 模仿者小工具.exe

function Size($path) {
  if (-not (Test-Path -LiteralPath $path)) { return $null }
  $files = @(Get-ChildItem -LiteralPath $path -Recurse -File -Force -ErrorAction SilentlyContinue)
  [ordered]@{ files = $files.Count; mb = [math]::Round((($files | Measure-Object Length -Sum).Sum) / 1MB, 1) }
}
function AppProcs($root) { @(Get-Process | Where-Object { $_.Path -and $_.Path.StartsWith($root) }) }
function StopApp($root) { AppProcs $root | Stop-Process -Force -ErrorAction SilentlyContinue; Start-Sleep 3 }
function WaitFor([scriptblock]$condition, $seconds) {
  $sw = [Diagnostics.Stopwatch]::StartNew()
  while ($sw.Elapsed.TotalSeconds -lt $seconds) { if (& $condition) { return [math]::Round($sw.Elapsed.TotalSeconds, 1) }; Start-Sleep 2 }
  return $null
}
function Started($root) {
  Start-Process (Join-Path $root $app) -WorkingDirectory $root
  WaitFor { AppProcs $root | Where-Object { $_.MainWindowHandle -ne 0 } } 240
}
# A step run by v1.0.1's own runtime (tools/upgrade_v1_script.py), from the release folder $from.
function V1($what, $from, [string[]]$extra) {
  $result = "C:\i5kit\v1-$what-$([guid]::NewGuid().ToString('N')).json"
  $env:PYTHONPATH = $from; $env:PYTHONNOUSERSITE = '1'; $env:PYTHONUTF8 = '1'; $env:PYTHONDONTWRITEBYTECODE = '1'
  $arguments = @('"C:\i5kit\v1_script.py"', $what, "`"$result`"") + @($extra | ForEach-Object { "`"$_`"" })
  $p = Start-Process (Join-Path $from "runtime\$app") -ArgumentList $arguments -WorkingDirectory $from -PassThru -Wait
  Remove-Item Env:PYTHONPATH, Env:PYTHONNOUSERSITE, Env:PYTHONDONTWRITEBYTECODE -ErrorAction SilentlyContinue
  if (Test-Path $result) { return Get-Content $result -Raw -Encoding UTF8 | ConvertFrom-Json }
  return [pscustomobject]@{ error = "no result, exit $($p.ExitCode)" }
}
function Hashes($folder) {
  $map = @{}
  Get-ChildItem -LiteralPath $folder -Recurse -File -ErrorAction SilentlyContinue | ForEach-Object {
    $map[$_.FullName.Substring($folder.Length + 1)] = (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash
  }
  return $map
}
function Lists($dump) { ($dump | Select-Object entries, likes, combos, me, scans, settings | ConvertTo-Json -Depth 20 -Compress) }

try {
  $cn = "$([char]0x6A21)$([char]0x4EFF)$([char]0x8005) $([char]0x65E7)$([char]0x7248)"  # 模仿者 旧版
  $parent = Join-Path 'C:\i5old' $cn
  $r.setup = [string[]]@(Get-Content 'C:\i5old\setup.txt' -Encoding UTF8 -ErrorAction SilentlyContinue)
  $kit = 'C:\i5kit'
  robocopy (Join-Path $share 'kit') $kit /E /NFL /NDL /NJH /NJS /NP | Out-Null
  Copy-Item (Join-Path $share 'upgrade_v1_script.py') (Join-Path $kit 'v1_script.py') -Force
  $root = Join-Path $parent 'BlackListDetect'
  robocopy (Join-Path $kit 'BlackListDetect') $root /E /NFL /NDL /NJH /NJS /NP | Out-Null
  $fso = New-Object -ComObject Scripting.FileSystemObject
  $r.install_folder = $root
  $r.install_short_path = $fso.GetFolder($root).ShortPath
  $r.short_path_has_chinese = [bool]($r.install_short_path -match '[^\x00-\x7F]')
  $r.local_app_data = $env:LOCALAPPDATA
  $r.local_app_data_short = $fso.GetFolder($env:LOCALAPPDATA).ShortPath
  # Where v1.0.1 puts the copy: the first of these whose short path is ASCII (ocr_engine._ascii_cache_roots).
  $places = @((Join-Path $env:LOCALAPPDATA 'BlackListDetect'), (Join-Path $env:ProgramData 'BlackListDetect'))
  $r.copy_before_v1 = @($places | ForEach-Object { Size (Join-Path $_ 'models') })

  # This test's own data folder, under the Chinese-named profile; every program started from here on gets it.
  $appdata = Join-Path $env:USERPROFILE "i5 $cn\AppData\Roaming"
  $data = Join-Path $appdata 'BlackListDetect'
  New-Item -ItemType Directory -Force $data | Out-Null
  $env:APPDATA = $appdata
  $r.data_folder = $data
  $r.fill = V1 'fill' "$kit\BlackListDetect" @($data)
  $r.guests = V1 'guests' "$kit\BlackListDetect" @($data)  # a big 嘉宾 list too: 400 嘉宾, 80 组合, songs
  $before = V1 'dump' "$kit\BlackListDetect" @($data)
  $r.data_entries = @($before.entries).Count
  $r.data_likes = @($before.likes).Count

  # v1.0.1 started as a player does: its name reader warms up and makes the copy.
  $r.v1_window_s = Started $root
  $made = { $places | Where-Object { $s = Size (Join-Path $_ 'models'); $s -and $s.mb -ge 50 -and @(Get-ChildItem (Join-Path $_ 'models') -Directory).Count -ge 2 } | Select-Object -First 1 }
  $r.copy_made_s = WaitFor { & $made } 300
  Start-Sleep 10
  StopApp $root
  $r.copy_made_by = if ($r.copy_made_s -ne $null) { 'v1.0.1 start' } else { $null }
  if (-not $r.copy_made_by) {
    $r.models_step = V1 'models' $root @()
    if (& $made) { $r.copy_made_by = "v1.0.1's model code" }
  }
  $local = & $made
  if (-not $local) { $local = $places[0] }
  $copy = Join-Path $local 'models'
  $r.copy_place = $local
  $r.copy_before_update = Size $copy
  $r.copy_folders = [string[]]@(Get-ChildItem $copy -Directory -ErrorAction SilentlyContinue | ForEach-Object Name)
  $dataBefore = Hashes $data

  # v1.0.1's own updater takes 2.0 from the kit's feed (as 更新 does); a zip on this PC if the feed cannot be served.
  $feed = Start-Process powershell -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "$kit\serve.ps1" -WindowStyle Hidden -PassThru
  $r.feed_s = WaitFor { try { Invoke-WebRequest 'http://localhost:8765/853493541/I5-Black-List/releases/latest/download/version.json' -UseBasicParsing -TimeoutSec 3 | Out-Null; $true } catch { $false } } 40
  if ($r.feed_s -ne $null) {
    $r.update = V1 'update' $root @($root, "$kit\downloads")
  } else {
    $zip = Get-ChildItem "$kit\feed" -Recurse -Filter '*-update.zip' | Select-Object -First 1
    $r.update = V1 'stage' $root @($root, $zip.FullName, 'v2.0.0')
  }
  $feed | Stop-Process -Force -ErrorAction SilentlyContinue
  Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" | Where-Object { $_.CommandLine -like '*serve.ps1*' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }

  # The launcher lays 2.0 over and starts it; 2.0 confirms itself and cleans up after its first good start.
  $r.v2_window_s = Started $root
  $r.v2_title = (AppProcs $root | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1).MainWindowTitle
  $r.cleaned_s = WaitFor { -not (Test-Path -LiteralPath $copy) -and -not (Test-Path (Join-Path $root 'update.check')) } 180
  Start-Sleep 5
  $r.runtime_files = @(Get-ChildItem (Join-Path $root 'runtime') -Recurse -File | ForEach-Object Name)
  $r.copy_after_2_0 = Size $copy
  $r.local_folder_left = Test-Path -LiteralPath $local
  $r.both_places_after_2_0 = @($places | ForEach-Object { "$_ $(if (Test-Path -LiteralPath $_) { 'left' } else { 'gone' })" })
  $applog = Join-Path $data 'logs\app.log'
  $r.after_start_log = [string[]]@(Get-Content $applog -Encoding UTF8 -ErrorAction SilentlyContinue | Where-Object { $_ -match 'After start' })
  StopApp $root
  if (Test-Path $applog) { Copy-Item $applog (Join-Path $out 'upgrade-app.log') }

  $dataAfter = Hashes $data
  $r.data_files_removed = @($dataBefore.Keys | Where-Object { -not $dataAfter.ContainsKey($_) })
  $r.data_files_changed = @($dataBefore.Keys | Where-Object { $dataAfter.ContainsKey($_) -and $dataAfter[$_] -ne $dataBefore[$_] })
  $after = V1 'dump' "$kit\BlackListDetect" @($data)
  $r.data_reads_back_the_same = (Lists $before) -eq (Lists $after)

  $r.checks = [ordered]@{
    v1_in_a_chinese_folder_without_short_name = $r.short_path_has_chinese
    v1_copied_its_models = [bool]($r.copy_before_update -and $r.copy_before_update.mb -gt 0)
    v2_started_after_update = $r.v2_window_s -ne $null
    v2_deleted_the_copy = $r.cleaned_s -ne $null -and -not $r.local_folder_left
    no_data_file_removed = $r.data_files_removed.Count -eq 0
    data_reads_back_the_same = $r.data_reads_back_the_same
    big_guest_list_in = @($before.likes).Count -eq 425 -and @($before.combos).Count -eq 82
  }
  $r.pass = -not ($r.checks.Values -contains $false)
} catch {
  $r.error = "$_ at $($_.InvocationInfo.PositionMessage)"
  $r.pass = $false
}
$r | ConvertTo-Json -Depth 6 | Out-File (Join-Path $out 'upgrade-result.json') -Encoding UTF8
Stop-Transcript | Out-Null
