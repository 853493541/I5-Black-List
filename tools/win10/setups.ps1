# The second sign-in of the Windows 10 check (win10-check.yml with setups): the screen at 1920x1080 and 150 %, in an
# account whose name is Chinese. Installs Python from the shared folder, then runs, with the app built with UIAutomation
# (the preview, rust-input's app-a11y-preview):
#   win10_setups.py  the scale, every page dialog inside the work area, pinyin typed with Microsoft Pinyin
#   drive.py         rust-input's real-input checks, here at 150 % on Windows 10
#   marks.py         the marks over a full-screen lobby come down and the window still takes clicks, at 150 %
#   stream.py        直播画面 captured by Windows Graphics Capture (as 直播姬) shows the marks, not a blank picture
# and pictures the shipped app's first window at 150 %. Results go to the shared folder (out\setups-result.json and a
# folder per script).
$share = '\\host.lan\Data'
$out = Join-Path $share 'out'
"setups started $(Get-Date -Format o) as $env:USERNAME" | Out-File (Join-Path $out 'setups-started.txt')
Start-Transcript (Join-Path $out 'setups-transcript.txt') | Out-Null
$r = [ordered]@{}

Add-Type @'
using System;
using System.Runtime.InteropServices;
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
}
'@
[Screen150]::SetProcessDpiAwarenessContext([IntPtr](-4)) | Out-Null  # per-monitor v2: physical pixels
function Screen { "$([Screen150]::GetSystemMetrics(0))x$([Screen150]::GetSystemMetrics(1))" }

function Run($name, $file, $arguments, $minutes) {
  $folder = Join-Path $out $name
  New-Item -ItemType Directory -Force $folder | Out-Null
  $p = Start-Process $file -ArgumentList $arguments -PassThru -RedirectStandardOutput (Join-Path $folder 'stdout.txt') `
    -RedirectStandardError (Join-Path $folder 'stderr.txt') -WorkingDirectory 'C:\i5repo'
  if (-not $p.WaitForExit($minutes * 60000)) { $p | Stop-Process -Force; return "timed out after $minutes min" }
  return "exit $($p.ExitCode)"
}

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
  & $py -m pip install -q --no-index --find-links (Join-Path $share 'py\wheels') uiautomation==2.0.20 pillow 2>&1 | Out-File (Join-Path $out 'pip.txt')
  $r.python = (& $py --version 2>&1) -join ' '
  Copy-Item (Join-Path $share 'repo') 'C:\i5repo' -Recurse -Force
  New-Item -ItemType Directory -Force 'C:\i5a11y' | Out-Null
  Copy-Item (Join-Path $share 'a11y\blacklist-detect.exe') 'C:\i5a11y\blacklist-detect.exe'
  $a11y = 'C:\i5a11y\blacklist-detect.exe'

  # The shipped app (unzipped at the first sign-in) at 150 %: its first window, where it is and a picture.
  $root = Join-Path ([Environment]::GetFolderPath('Desktop')) "$([char]0x6A21)$([char]0x4EFF)$([char]0x8005) $([char]0x65B0)\BlackListDetect"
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
} catch {
  $r.error = "$_ at $($_.InvocationInfo.PositionMessage)"
}
$r | ConvertTo-Json | Out-File (Join-Path $out 'setups-result.json') -Encoding UTF8
Stop-Transcript | Out-Null
"done $(Get-Date -Format o)" | Out-File (Join-Path $out 'done.txt')
