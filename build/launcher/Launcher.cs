// 模仿者小工具.exe: starts the app with the Python that ships beside it.
//
// A friend needs nothing installed. The exe sits next to runtime\ and blacklist_detect\,
// and runs runtime\模仿者小工具.exe -m blacklist_detect (runtime\I5黑名单.exe in a folder from
// before the app was renamed, runtime\pythonw.exe in one from before either; a folder from before that exe
// existed still has runtime\pythonw.exe). Arguments are passed on, so the start at sign-in
// can ask for --background. Built by build/build_launcher.py with the C# compiler that
// comes with Windows; .NET Framework 4.8, which it needs, is part of Windows 10 and 11.
//
// Updates: the app unpacks a new version into update.new (see blacklist_detect/updater.py).
// Before starting Python, the launcher lays those files over the folder, moving each file it
// replaces into update.old, and leaves update.check behind. The new version deletes
// update.check once it is running; if the launcher finds update.check still there and no copy
// running, the new version never got that far, and the files in update.old go back. --wait-pid N waits for the
// app that asked for the restart to close first; --apply-only does the update step and stops.

using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Windows.Forms;

static class Launcher
{
    [DllImport("user32.dll")]
    static extern bool SetProcessDPIAware();

    [STAThread]
    static int Main(string[] args)
    {
        string root = AppDomain.CurrentDomain.BaseDirectory.TrimEnd('\\');
        string python = Path.Combine(root, "runtime", "模仿者小工具.exe");
        if (!File.Exists(python))
            python = Path.Combine(root, "runtime", "I5黑名单.exe");
        if (!File.Exists(python))
            python = Path.Combine(root, "runtime", "pythonw.exe");
        var passed = new List<string>();
        int waitPid = 0;
        bool applyOnly = false;
        for (int i = 0; i < args.Length; i++)
        {
            if (args[i] == "--wait-pid" && i + 1 < args.Length)
                int.TryParse(args[++i], out waitPid);
            else if (args[i] == "--apply-only")
                applyOnly = true;
            else
                passed.Add(args[i]);
        }
        if (waitPid > 0)
        {
            try { Process.GetProcessById(waitPid).WaitForExit(30000); }
            catch (ArgumentException) { }
        }
        // One launcher at a time, until the app it starts can be seen (RunningHere): with the icon clicked twice, the
        // second must not lay the same update over again, nor take the first one's app for an update that failed.
        var turn = new Mutex(false, "BlackListDetectLauncher");
        bool mine;
        try { mine = turn.WaitOne(30000); }
        catch (AbandonedMutexException) { mine = true; }
        string news = mine ? Updates.Run(root) : null;
        if (mine && news != null)
        {
            turn.ReleaseMutex();
            mine = false;
        }
        if (news != null && !applyOnly)
            Notice(news, SystemIcons.Warning);
        if (applyOnly)
            return news == null ? 0 : 2;
        if (!File.Exists(python))
        {
            Notice("文件不完整，请先把压缩包全部解压，再打开。", SystemIcons.Error);
            return 1;
        }
        var command = new StringBuilder("-m blacklist_detect");
        foreach (string arg in passed)
            command.Append(' ').Append(Quote(arg));
        var start = new ProcessStartInfo(python, command.ToString())
        {
            UseShellExecute = false,
            WorkingDirectory = root,
        };
        start.EnvironmentVariables["PYTHONPATH"] = root;
        start.EnvironmentVariables["PYTHONNOUSERSITE"] = "1";
        start.EnvironmentVariables["PYTHONUTF8"] = "1";
        start.EnvironmentVariables["QT_QPA_PLATFORM"] = "windows";
        Process.Start(start);
        if (mine)
            turn.ReleaseMutex();
        return 0;
    }

    // A message in a window of its own, sized for Chinese text: the system message box is
    // cramped. The text beside an icon, 确定 in a gray band along the bottom, as in Windows 11.
    static void Notice(string text, Icon icon)
    {
        SetProcessDPIAware();
        Application.EnableVisualStyles();
        using (var form = new Form())
        {
            // Sizes are in 96-DPI pixels, scaled here by the screen's DPI; the font scales by itself.
            float k;
            using (Graphics screen = form.CreateGraphics())
                k = screen.DpiX / 96F;
            Func<int, int> px = v => (int)Math.Round(v * k);
            form.AutoScaleMode = AutoScaleMode.None;
            form.Text = "模仿者小工具";
            form.Font = new Font("Microsoft YaHei UI", 10.5F);
            form.FormBorderStyle = FormBorderStyle.FixedDialog;
            form.MaximizeBox = false;
            form.MinimizeBox = false;
            form.ShowInTaskbar = true;
            form.TopMost = true;
            form.StartPosition = FormStartPosition.CenterScreen;
            form.BackColor = Color.White;
            form.ClientSize = new Size(px(460), px(176));
            try { form.Icon = Icon.ExtractAssociatedIcon(Application.ExecutablePath); } catch (Exception) { }
            var picture = new PictureBox
            {
                Image = new Icon(icon, px(32), px(32)).ToBitmap(),
                SizeMode = PictureBoxSizeMode.Zoom,
                Location = new Point(px(28), px(36)),
                Size = new Size(px(32), px(32)),
            };
            var words = new Label
            {
                Text = text,
                Location = new Point(px(76), px(24)),
                Size = new Size(px(360), px(60)),
                TextAlign = ContentAlignment.MiddleLeft,
            };
            var band = new Panel { Dock = DockStyle.Bottom, Height = px(64), BackColor = Color.FromArgb(243, 243, 243) };
            var ok = new Button
            {
                Text = "确定",
                DialogResult = DialogResult.OK,
                Size = new Size(px(108), px(36)),
                Location = new Point(px(460 - 24 - 108), px(14)),
                FlatStyle = FlatStyle.System,
            };
            band.Controls.Add(ok);
            form.Controls.Add(picture);
            form.Controls.Add(words);
            form.Controls.Add(band);
            form.AcceptButton = ok;
            form.CancelButton = ok;
            form.ShowDialog();
        }
    }

    // One argument, quoted the way Windows splits a command line back into arguments.
    static string Quote(string arg)
    {
        if (arg.Length > 0 && arg.IndexOfAny(new[] { ' ', '\t', '"' }) < 0)
            return arg;
        var quoted = new StringBuilder("\"");
        int slashes = 0;
        foreach (char c in arg)
        {
            if (c == '\\') { slashes++; continue; }
            if (c == '"') quoted.Append('\\', slashes * 2 + 1);
            else quoted.Append('\\', slashes);
            slashes = 0;
            quoted.Append(c);
        }
        quoted.Append('\\', slashes * 2).Append('"');
        return quoted.ToString();
    }
}

static class Updates
{
    const string Staged = "update.new";
    const string Backup = "update.old";
    const string Pending = "update.check";
    // Files the update added, which a roll back removes.
    const string Added = ".added";
    // A line on what happened, for the app to put in its log at its next start.
    const string Result = "update.result";

    static void Say(string root, string text)
    {
        try { File.WriteAllText(Path.Combine(root, Result), DateTime.Now.ToString("yyyy-MM-dd HH:mm:ss ") + text); }
        catch (Exception) { }
    }

    // Lay a waiting update over the folder, or put the old files back after a failed one.
    // Returns a message for the player, or null when there is nothing to say.
    public static string Run(string root)
    {
        string staged = Path.Combine(root, Staged);
        string backup = Path.Combine(root, Backup);
        string pending = Path.Combine(root, Pending);
        try
        {
            if (Directory.Exists(staged))
            {
                // Never under a copy running from this folder: it holds its files open. A copy that was
                // just asked to close can take a few seconds; past that, the next start does it.
                for (int i = 0; i < 75 && RunningHere(root); i++)
                    Thread.Sleep(200);
                if (RunningHere(root))
                {
                    Say(root, "update waiting: the app was still open, it goes in at the next start");
                    return null;
                }
                Apply(root, staged, backup, pending);
                Say(root, "update installed");
                return null;
            }
            if (File.Exists(pending))
            {
                // Opened twice right after an update: the new version is still starting, not failed.
                if (RunningHere(root))
                    return null;
                Restore(root, backup, pending);
                Say(root, "新版本启动失败，已恢复到之前的版本 (the new version never confirmed it started)");
                return "新版本打不开，已换回之前的版本。";
            }
        }
        catch (Exception error)
        {
            try { Restore(root, backup, pending); } catch (Exception) { }
            try { Directory.Delete(staged, true); } catch (Exception) { }
            Say(root, "更新未完成，已保留当前版本: " + error.GetType().Name + ": " + error.Message);
            return "更新没装上，还是原来的版本。";
        }
        return null;
    }

    static bool RunningHere(string root)
    {
        string runtime = Path.GetFullPath(Path.Combine(root, "runtime"));
        foreach (string name in new[] { "模仿者小工具", "I5黑名单" })
        {
            foreach (Process process in Process.GetProcessesByName(name))
            {
                try
                {
                    string folder = Path.GetDirectoryName(Path.GetFullPath(process.MainModule.FileName));
                    if (string.Equals(folder, runtime, StringComparison.OrdinalIgnoreCase))
                        return true;
                }
                catch (Exception) { }
            }
        }
        return false;
    }

    static void Apply(string root, string staged, string backup, string pending)
    {
        // The app always stages .version: once it is gone, an earlier start was cut off below (the power went). That one's
        // update.old holds files of the old version that are nowhere else, so this start goes on with it.
        string marker = Path.Combine(staged, ".version");
        if (File.Exists(marker))
        {
            if (Directory.Exists(backup))
                Directory.Delete(backup, true);
            Directory.CreateDirectory(backup);
            // update.check first: whatever moves after it can be put back.
            File.WriteAllText(pending, File.ReadAllText(marker).Trim());
            File.Delete(marker);
        }
        Directory.CreateDirectory(backup);
        foreach (string file in Directory.GetFiles(staged, "*", SearchOption.AllDirectories))
        {
            string rel = file.Substring(staged.Length + 1);
            string target = Path.Combine(root, rel);
            Directory.CreateDirectory(Path.GetDirectoryName(target));
            if (File.Exists(target))
            {
                string kept = Path.Combine(backup, rel);
                Directory.CreateDirectory(Path.GetDirectoryName(kept));
                // A running exe can be renamed, so the launcher can move itself aside too.
                File.Move(target, kept);
            }
            else if (!File.Exists(Path.Combine(backup, rel)))
            {
                // A line of its own, even after one that was cut off.
                File.AppendAllText(Path.Combine(backup, Added), Environment.NewLine + rel + Environment.NewLine);
            }
            File.Move(file, target);
        }
        Directory.Delete(staged, true);
    }

    static void Restore(string root, string backup, string pending)
    {
        if (Directory.Exists(backup))
        {
            string addedList = Path.Combine(backup, Added);
            if (File.Exists(addedList))
            {
                foreach (string rel in File.ReadAllLines(addedList))
                {
                    string extra = Path.Combine(root, rel.Trim());
                    if (rel.Trim().Length > 0 && File.Exists(extra))
                        File.Delete(extra);
                }
                File.Delete(addedList);
            }
            foreach (string file in Directory.GetFiles(backup, "*", SearchOption.AllDirectories))
            {
                string rel = file.Substring(backup.Length + 1);
                string target = Path.Combine(root, rel);
                Directory.CreateDirectory(Path.GetDirectoryName(target));
                if (File.Exists(target))
                {
                    // The launcher itself is running: move the new one aside instead of deleting it.
                    string aside = target + ".failed";
                    if (File.Exists(aside))
                        File.Delete(aside);
                    File.Move(target, aside);
                }
                File.Move(file, target);
            }
            Directory.Delete(backup, true);
        }
        if (File.Exists(pending))
            File.Delete(pending);
    }
}
