# The second sign-in of the Windows 10 check (win10-check.yml with setups): the screen at 1920x1080 and 150 %, in an
# account whose name is Chinese. Installs Python from the shared folder, then runs, with the app built with UIAutomation
# (the preview, rust-input's app-a11y-preview):
#   win10_setups.py  the scale, every page dialog inside the work area, pinyin typed with Microsoft Pinyin
#   drive.py         rust-input's real-input checks, here at 150 % on Windows 10
#   marks.py         the marks over a full-screen lobby come down and the window still takes clicks, at 150 %
#   stream.py        直播画面 captured by Windows Graphics Capture (as 直播姬) shows the marks, not a blank picture
#   stream_obs.py, stream_livehime.py   the same through a real OBS, and through 直播姬's own copies of OBS's parts
#   scene_visible.py   a 嘉宾's scene plays over the lobby, and each way back to the minimised window works
#   check_visible.py   every outcome of a check is told: models missing, a broken or older onnxruntime.dll, inside the zip
#   frames.py          使用声明, 显示说明, 添加嘉宾 and 场景管理 lie frameless over the main window
#   rust_tests.py      the Rust crates' own tests, the Windows-only ones with them
# Before them it looks at what 开机启动 brought up with this sign-in (test.ps1 turned it on before the restart),
# and pictures the shipped app's first window at 150 %. Results go to the shared folder (out\setups-result.json and a
# folder per script).
$share = '\\host.lan\Data'
$out = Join-Path $share 'out'
"setups started $(Get-Date -Format o) as $env:USERNAME" | Out-File (Join-Path $out 'setups-started.txt')
Start-Transcript (Join-Path $out 'setups-transcript.txt') | Out-Null
$r = [ordered]@{}

Add-Type @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
public static class Screen150 {
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr value);
  [DllImport("user32.dll")] public static extern int GetSystemMetrics(int index);
  [DllImport("user32.dll")] public static extern IntPtr GetDC(IntPtr hwnd);
  [DllImport("gdi32.dll")] public static extern int GetDeviceCaps(IntPtr hdc, int index);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hwnd, out RECT rect);
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr hwnd);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
  public struct DEVMODE {
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string dmDeviceName;
    public short dmSpecVersion, dmDriverVersion, dmSize, dmDriverExtra; public int dmFields;
    public int dmPositionX, dmPositionY, dmDisplayOrientation, dmDisplayFixedOutput;
    public short dmColor, dmDuplex, dmYResolution, dmTTOption, dmCollate;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string dmFormName;
    public short dmLogPixels; public int dmBitsPerPel, dmPelsWidth, dmPelsHeight, dmDisplayFlags, dmDisplayFrequency;
    public int dmICMMethod, dmICMIntent, dmMediaType, dmDitherType, dmReserved1, dmReserved2, dmPanningWidth, dmPanningHeight;
  }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int ChangeDisplaySettings(ref DEVMODE mode, int flags);
  public static int To1080() {
    DEVMODE m = new DEVMODE(); m.dmSize = (short)Marshal.SizeOf(typeof(DEVMODE));
    m.dmPelsWidth = 1920; m.dmPelsHeight = 1080; m.dmFields = 0x80000 | 0x100000;
    return ChangeDisplaySettings(ref m, 1);  // CDS_UPDATEREGISTRY
  }

  // One process's windows, and its tray icon as Explorer has it.
  public delegate bool Each(IntPtr hwnd, IntPtr data);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr data);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr hwnd, StringBuilder text, int count);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr hwnd, StringBuilder text, int count);
  [StructLayout(LayoutKind.Sequential)] struct NOTIFYICONIDENTIFIER { public int cbSize; public IntPtr hWnd; public uint uID; public Guid guidItem; }
  [DllImport("shell32.dll")] static extern int Shell_NotifyIconGetRect(ref NOTIFYICONIDENTIFIER id, out RECT rect);
  // The visible windows with a title: the main window or a dialog (the ones without are helpers that show nothing).
  public static string[] Shown(uint pid) {
    List<string> found = new List<string>();
    EnumWindows(delegate(IntPtr hwnd, IntPtr data) {
      uint owner; GetWindowThreadProcessId(hwnd, out owner);
      StringBuilder title = new StringBuilder(256); GetWindowText(hwnd, title, 256);
      if (owner == pid && IsWindowVisible(hwnd) && title.Length > 0) found.Add(title.ToString());
      return true;
    }, IntPtr.Zero);
    return found.ToArray();
  }
  // What Windows answers for icon `id` of the app's tray window: 0 (S_OK) or 1 (S_FALSE) when the notification area has
  // it, an error code when not, -1 without a tray window.
  public static int InTray(uint pid, uint id) {
    int answer = -1;
    EnumWindows(delegate(IntPtr hwnd, IntPtr data) {
      uint owner; GetWindowThreadProcessId(hwnd, out owner);
      StringBuilder name = new StringBuilder(256); GetClassName(hwnd, name, 256);
      if (owner == pid && name.ToString() == "BlacklistDetectTray") {
        NOTIFYICONIDENTIFIER icon = new NOTIFYICONIDENTIFIER(); RECT rect;
        icon.cbSize = Marshal.SizeOf(typeof(NOTIFYICONIDENTIFIER)); icon.hWnd = hwnd; icon.uID = id;
        answer = Shell_NotifyIconGetRect(ref icon, out rect);
      }
      return true;
    }, IntPtr.Zero);
    return answer;
  }
}
'@
[Screen150]::SetProcessDpiAwarenessContext([IntPtr](-4)) | Out-Null  # per-monitor v2: physical pixels
function Screen { "$([Screen150]::GetSystemMetrics(0))x$([Screen150]::GetSystemMetrics(1))" }

# The scripts to run, by name; an empty setups.txt: all. 开机启动 is looked at each time.
$only = @("$(Get-Content (Join-Path $share 'setups.txt') -ErrorAction SilentlyContinue)" -split '\s+' | Where-Object { $_ })

function Run($name, $file, $arguments, $minutes) {
  if ($only -and $only -notcontains $name) { return 'left out' }
  $folder = Join-Path $out $name
  New-Item -ItemType Directory -Force $folder | Out-Null
  $p = Start-Process $file -ArgumentList $arguments -PassThru -RedirectStandardOutput (Join-Path $folder 'stdout.txt') `
    -RedirectStandardError (Join-Path $folder 'stderr.txt') -WorkingDirectory 'C:\i5repo'
  $null = $p.Handle  # held, or Windows forgets the exit code with the process
  if (-not $p.WaitForExit($minutes * 60000)) {
    $p | Stop-Process -Force
    # What the script left open would lie over the next one's windows.
    Get-Process blacklist-detect, notepad -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    return "timed out after $minutes min"
  }
  return "exit $($p.ExitCode)"
}

# 开机启动: the shipped app came up with this sign-in by itself, in the tray, with no window. Returns "exit <fails>".
function Autostart($root) {
  $lines = @()
  $app = $null
  $clock = [Diagnostics.Stopwatch]::StartNew()
  while (-not $app -and $clock.Elapsed.TotalSeconds -lt 120) {
    $app = Get-CimInstance Win32_Process | Where-Object { $_.ExecutablePath -and $_.ExecutablePath.StartsWith("$root\runtime\") } | Select-Object -First 1
    if (-not $app) { Start-Sleep 1 }
  }
  $entry = (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run').BlackListDetect
  $log = Join-Path $env:APPDATA 'BlackListDetect\logs\app.log'
  if (-not $app) {
    $lines += "FAIL Windows starts the app at sign-in: no process from $root\runtime within 120 s; the entry: $entry; log: $((Get-Content $log -Tail 5 -Encoding UTF8 -ErrorAction SilentlyContinue) -join ' / ')"
  } else {
    $id = [uint32]$app.ProcessId
    $lines += "PASS Windows starts the app at sign-in: seen $([math]::Round($clock.Elapsed.TotalSeconds)) s after this script began"
    $word = if ($app.CommandLine -match '--background') { 'PASS' } else { 'FAIL' }
    $lines += "$word it is started for the tray: $($app.CommandLine)"
    # main.rs says so once it has decided; then the icon, which waits for the taskbar.
    $said = $false
    $tray = $false
    for ($i = 0; $i -lt 60 -and -not ($said -and $tray); $i++) {
      Start-Sleep 1
      $text = "$(Get-Content $log -Raw -Encoding UTF8 -ErrorAction SilentlyContinue)"
      $said = $text.Substring([math]::Max($text.LastIndexOf('==== Start '), 0)).Contains('Started with Windows; staying in the tray.')
      $answer = [Screen150]::InTray($id, 1)  # shell.rs, ICON_ID
      $tray = $answer -eq 0 -or $answer -eq 1
    }
    $word = if ($said) { 'PASS' } else { 'FAIL' }
    $lines += "$word the log says it stays in the tray: $((Get-Content $log -Tail 5 -Encoding UTF8 -ErrorAction SilentlyContinue) -join ' / ')"
    # An icon it does not have must be refused, or the answer means nothing.
    $other = [Screen150]::InTray($id, 77)
    $word = if ($tray -and $other -ne 0 -and $other -ne 1) { 'PASS' } else { 'FAIL' }
    $lines += "$word its icon is in the tray: $tray after $i s (0x$($answer.ToString('x8'))); an icon it does not have: 0x$($other.ToString('x8'))"
    $seen = @()
    for ($i = 0; $i -lt 20; $i++) { $seen += [Screen150]::Shown($id); Start-Sleep -Milliseconds 500 }
    $running = [bool](Get-Process -Id $id -ErrorAction SilentlyContinue)
    $word = if ($running -and -not $seen) { 'PASS' } else { 'FAIL' }
    $lines += "$word no window of it shows for 10 s: windows '$(($seen | Select-Object -Unique) -join "', '")'; still running: $running"
    # The same look finds the window once the player opens the app: it could have seen one before.
    Start-Process (Get-ChildItem $root -Filter '*.exe' | Select-Object -First 1).FullName -WorkingDirectory $root
    for ($i = 0; $i -lt 30 -and -not [Screen150]::Shown($id); $i++) { Start-Sleep 1 }
    $shown = [Screen150]::Shown($id)
    $word = if ($shown) { 'PASS' } else { 'FAIL' }
    $lines += "$word opening the app brings that copy's window up: '$($shown -join "', '")' after $i s"
  }
  Get-Process | Where-Object { $_.Path -and $_.Path.StartsWith($root) } | Stop-Process -Force -ErrorAction SilentlyContinue
  Start-Sleep 1
  Remove-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name BlackListDetect -ErrorAction SilentlyContinue
  # The settings as they were before test.ps1 turned 开机启动 on: the next start is a first one again.
  $settings = Join-Path $env:APPDATA 'BlackListDetect\settings.json'
  if (Test-Path 'C:\ProgramData\i5settings-before.json') { Copy-Item 'C:\ProgramData\i5settings-before.json' $settings -Force } else { Remove-Item $settings -ErrorAction SilentlyContinue }
  # test.ps1's line first. Written without a BOM, so the workflow finds a FAIL on the first line too.
  $folder = Join-Path $out 'autostart'
  New-Item -ItemType Directory -Force $folder | Out-Null
  $before = Get-Content (Join-Path $folder 'stdout.txt') -Encoding UTF8 -ErrorAction SilentlyContinue
  if (-not $before) { $before = 'FAIL 开机启动 was not turned on before the restart' }
  $lines = @($before) + $lines
  $failed = @($lines | Where-Object { $_ -like 'FAIL*' })
  [IO.File]::WriteAllText((Join-Path $folder 'stdout.txt'), ($lines -join "`n") + "`n")
  [IO.File]::WriteAllText((Join-Path $folder 'failures.txt'), ((@("$($lines.Count - $failed.Count) passed, $($failed.Count) failed") + $failed) -join "`n") + "`n")
  return "exit $($failed.Count)"
}

$root = Join-Path ([Environment]::GetFolderPath('Desktop')) "$([char]0x6A21)$([char]0x4EFF)$([char]0x8005) $([char]0x65B0)\BlackListDetect"
try { $r.autostart = Autostart $root } catch { $r.autostart = "stopped: $_ at $($_.InvocationInfo.PositionMessage)" }
try {
  $r.screen_before = Screen
  if ($r.screen_before -ne '1920x1080') { $r.change_to_1080 = [Screen150]::To1080(); Start-Sleep 3 }
  $r.screen = Screen
  $r.log_pixels = (Get-ItemProperty 'HKCU:\Control Panel\Desktop').LogPixels
  $r.applied_dpi = (Get-ItemProperty 'HKCU:\Control Panel\Desktop\WindowMetrics' -ErrorAction SilentlyContinue).AppliedDPI
  $r.system_dpi = [Screen150]::GetDeviceCaps([Screen150]::GetDC([IntPtr]::Zero), 88)
  $r.user_name = $env:USERNAME
  $r.profile = $env:USERPROFILE

  # Python and the driver's packages, from the host (no download inside Windows).
  $py = 'C:\i5py\python.exe'
  # Copied first: started from \\host.lan (a dotted name, so the Internet zone) Windows holds it at a security prompt.
  Copy-Item (Join-Path $share 'py\python-installer.exe') "$env:TEMP\python-installer.exe"
  $setup = Start-Process "$env:TEMP\python-installer.exe" -PassThru -ArgumentList '/quiet', 'InstallAllUsers=0', 'TargetDir=C:\i5py',
    'Include_launcher=0', 'Include_test=0', 'Include_doc=0', 'Shortcuts=0', 'PrependPath=0'
  if (-not $setup.WaitForExit(600000)) { $setup | Stop-Process -Force; throw 'the Python installer did not finish in 10 minutes' }
  & $py -m pip install -q --no-index --find-links (Join-Path $share 'py\wheels') uiautomation==2.0.20 pillow pefile websocket-client 2>&1 | Out-File (Join-Path $out 'pip.txt')
  $r.python = (& $py --version 2>&1) -join ' '
  Copy-Item (Join-Path $share 'repo') 'C:\i5repo' -Recurse -Force
  New-Item -ItemType Directory -Force 'C:\i5a11y' | Out-Null
  Copy-Item (Join-Path $share 'a11y\blacklist-detect.exe') 'C:\i5a11y\blacklist-detect.exe'
  $a11y = 'C:\i5a11y\blacklist-detect.exe'

  # The shipped app (unzipped at the first sign-in) at 150 %: its first window, where it is and a picture.
  $launcher = Get-ChildItem $root -Filter '*.exe' | Select-Object -First 1
  Start-Process $launcher.FullName -WorkingDirectory $root
  $window = $null
  for ($i = 0; $i -lt 120 -and -not $window; $i++) {
    Start-Sleep 1
    $window = Get-Process | Where-Object { $_.Path -and $_.Path.StartsWith($root) -and $_.MainWindowHandle -ne 0 } | Select-Object -First 1
  }
  if ($window) {
    Start-Sleep 5
    $rect = New-Object Screen150+RECT
    [Screen150]::GetWindowRect($window.MainWindowHandle, [ref]$rect) | Out-Null
    $r.shipped_window = "$($window.MainWindowTitle): ($($rect.Left),$($rect.Top),$($rect.Right),$($rect.Bottom)) $($rect.Right - $rect.Left)x$($rect.Bottom - $rect.Top), DPI $([Screen150]::GetDpiForWindow($window.MainWindowHandle))"
    Add-Type -AssemblyName System.Windows.Forms, System.Drawing
    $bmp = New-Object Drawing.Bitmap 1920, 1080
    [Drawing.Graphics]::FromImage($bmp).CopyFromScreen(0, 0, 0, 0, $bmp.Size)
    $bmp.Save((Join-Path $out 'desktop-150.png'), [Drawing.Imaging.ImageFormat]::Png)
  } else { $r.shipped_window = 'no window within 120 s' }
  Get-Process | Where-Object { $_.Path -and $_.Path.StartsWith($root) } | Stop-Process -Force -ErrorAction SilentlyContinue
  $applog = Join-Path $env:APPDATA 'BlackListDetect\logs\app.log'
  if (Test-Path $applog) { Copy-Item $applog (Join-Path $out 'app-150.log') }

  # The release's own pictures and tunes beside the UIAutomation build, where a preview build looks for them, so its
  # previews show what a player's install shows (and nothing from this repo's copy).
  $shipped = Join-Path $root 'blacklist_detect\assets'
  $r.release_assets = (Test-Path (Join-Path $shipped 'posters\lyre.jpg')) -and (Test-Path (Join-Path $shipped 'sample-lobby.jpg'))
  if (Test-Path $shipped) { Copy-Item $shipped 'C:\i5a11y\assets' -Recurse -Force }

  # The UIAutomation build's homes sit under the Chinese-named profile.
  $home150 = Join-Path $env:USERPROFILE 'i5 测试'
  $tests = 'C:\i5repo\rust\app\input_test'
  $r.win10_setups = Run 'setups' $py @('-I', "$tests\win10_setups.py", $a11y, "`"$home150\setups`"", "`"$out\setups`"") 15
  $r.drive = Run 'drive' $py @('-I', "$tests\drive.py", $a11y, "`"$home150\drive`"", "`"$out\drive`"") 30

  # marks.py: the exe beside onnxruntime.dll (with its Visual C++ DLLs), the models and the assets, as rust-input lays out.
  $flat = 'C:\i5marks'
  New-Item -ItemType Directory -Force $flat | Out-Null
  Copy-Item $a11y (Join-Path $flat 'blacklist-detect.exe')
  Get-ChildItem (Join-Path $root 'blacklist_detect') -Filter '*.dll' | Copy-Item -Destination $flat
  Copy-Item (Join-Path $root 'blacklist_detect\ocr') (Join-Path $flat 'models') -Recurse
  Copy-Item 'C:\i5repo\blacklist_detect\assets' (Join-Path $flat 'assets') -Recurse
  $r.marks = Run 'marks' $py @('-I', "$tests\marks.py", $flat, 'blacklist-detect', "`"$home150\marks`"", "`"$out\marks`"") 20
  $r.stream = Run 'stream' $py @('-I', "$tests\stream.py", $flat, 'blacklist-detect', "`"$home150\stream`"", "`"$out\stream`"") 15
  # What viewers get, from a real OBS (portable, no account).
  $r.viewers = Run 'viewers' $py @('-I', "$tests\stream_obs.py", $flat, 'blacklist-detect', (Join-Path $share 'obs.zip'), 'C:\i5obs', "`"$out\viewers`"") 15
  # What 直播姬 gets, from its own copies of OBS's parts (installed by livehime.ps1; 直播姬 itself stays closed).
  $livehime = Get-ChildItem 'C:\Program Files\bililive\livehime' -Recurse -Filter 'obs.dll' -ErrorAction SilentlyContinue | Select-Object -First 1
  if (Test-Path 'C:\ProgramData\livehime-setup.txt') { $r.livehime_setup = "$(Get-Content 'C:\ProgramData\livehime-setup.txt' -Encoding UTF8)" }
  $r.livehime = Run 'livehime' $py @('-I', "$tests\stream_livehime.py", $flat, 'blacklist-detect', "`"$($livehime.DirectoryName)`"", 'C:\i5livehime', "`"$out\livehime`"") 20
  $r.scene = Run 'scene' $py @('-I', "$tests\scene_visible.py", $flat, 'blacklist-detect', "`"$home150\scene`"", "`"$out\scene`"") 15
  # No internet here: the older ONNX Runtime comes as a wheel from the host.
  Copy-Item (Join-Path $share 'py\old-ort') 'C:\i5old-ort' -Recurse -Force
  $r.visible = Run 'visible' $py @('-I', "$tests\check_visible.py", $flat, 'blacklist-detect', "`"$home150\visible`"", "`"$out\visible`"", 'C:\i5old-ort') 25
  $r.frames = Run 'frames' $py @('-I', "$tests\frames.py", $a11y, "`"$home150\frames`"", "`"$out\frames`"", '--a11y') 10
  # Last: the scene tests cover the whole screen.
  Copy-Item (Join-Path $share 'windows-tests') 'C:\i5windows-tests' -Recurse -Force
  $r.rust = Run 'rust' $py @('-I', 'C:\i5repo\tools\win10\rust_tests.py', 'C:\i5windows-tests', "`"$out\rust`"") 40
} catch {
  $r.error = "$_ at $($_.InvocationInfo.PositionMessage)"
}
$r | ConvertTo-Json | Out-File (Join-Path $out 'setups-result.json') -Encoding UTF8
Stop-Transcript | Out-Null
"done $(Get-Date -Format o)" | Out-File (Join-Path $out 'done.txt')
