using System;
using System.Diagnostics;
using System.IO;
using System.Windows.Forms;
using System.Drawing;
using System.Threading.Tasks;

[assembly: System.Reflection.AssemblyTitle("SunTap")]
[assembly: System.Reflection.AssemblyProduct("SunTap")]
static class SunTapLauncher {
    static readonly string Root = AppDomain.CurrentDomain.BaseDirectory;
    static readonly string AppPath = Path.Combine(Root, @"release\SunTap.exe");
    static bool Installed() {
        return File.Exists(AppPath) && File.Exists(Path.Combine(Root, @".venv\Scripts\python.exe"))
            && File.Exists(Path.Combine(Root, @"release\resources\app\dist\ui.js"))
            && File.Exists(Path.Combine(Root, @"release\resources\app\main.cjs"));
    }

    static int Install() {
        var start = new ProcessStartInfo(Path.Combine(Environment.SystemDirectory, @"WindowsPowerShell\v1.0\powershell.exe"),
            "-NoProfile -NonInteractive -ExecutionPolicy RemoteSigned -File .\\install.ps1") {
            WorkingDirectory = Root, UseShellExecute = false, CreateNoWindow = true,
            RedirectStandardOutput = true, RedirectStandardError = true
        };
        using (var log = new StreamWriter(Path.Combine(Root, "install.log"), false))
        using (var process = new Process { StartInfo = start }) {
            log.AutoFlush = true;
            DataReceivedEventHandler write = (s,e) => { if (e.Data != null) lock(log) log.WriteLine(e.Data); };
            process.OutputDataReceived += write;
            process.ErrorDataReceived += write;
            process.Start();
            process.BeginOutputReadLine();
            process.BeginErrorReadLine();
            process.WaitForExit();
            return process.ExitCode;
        }
    }

    [STAThread]
    static int Main(string[] args) {
        if (args.Length == 1 && args[0] == "--check") return Installed() ? 0 : 2;
        Application.EnableVisualStyles();
        try {
            if (!Installed()) {
                if (!File.Exists(Path.Combine(Root,"install.ps1")))
                    throw new Exception("Keep SunTap.exe in the SunTap project folder alongside install.ps1.");
                using (var form = new Form { Text = "SunTap", ClientSize = new Size(450,145),
                    StartPosition = FormStartPosition.CenterScreen, FormBorderStyle = FormBorderStyle.FixedDialog,
                    ControlBox = false, BackColor = Color.White, Font = new Font("Segoe UI",10) }) {
                    form.Controls.Add(new Label { Left=24, Top=20, AutoSize=true, Text="Setting up SunTap", Font=new Font("Segoe UI",16,FontStyle.Bold) });
                    form.Controls.Add(new Label { Left=26, Top=62, AutoSize=true, Text="Downloading components. This may take several minutes." });
                    form.Controls.Add(new ProgressBar { Left=28, Top=102, Width=394, Height=8, Style=ProgressBarStyle.Marquee });
                    Exception failure = null;
                    form.Shown += async (s,e) => {
                        try {
                            if (await Task.Run((Func<int>)Install) != 0 || !Installed())
                                { string log = Path.Combine(Root,"install.log"); string reason = ""; foreach (string line in File.ReadLines(log)) if (line.StartsWith("SunTap setup: ")) reason = line; throw new Exception((reason.Length == 0 ? "Setup failed." : reason) + Environment.NewLine + "See " + log); }
                        } catch (Exception ex) { failure=ex; }
                        form.Close();
                    };
                    Application.Run(form);
                    if (failure != null) throw failure;
                }
            }
            Process.Start(new ProcessStartInfo(AppPath) { WorkingDirectory=Root, UseShellExecute=false });
            return 0;
        } catch (Exception ex) {
            MessageBox.Show(ex.Message,"SunTap",MessageBoxButtons.OK,MessageBoxIcon.Error);
            return 1;
        }
    }
}

