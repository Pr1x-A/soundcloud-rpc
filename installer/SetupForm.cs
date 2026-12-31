using System;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.IO;
using System.Threading;
using System.Windows.Forms;

namespace SoundCloudRpcSetup
{
    internal sealed class SetupForm : Form
    {
        private static readonly Color Accent = Color.FromArgb(255, 85, 0);
        private static readonly Color Ink = Color.FromArgb(32, 32, 32);
        private static readonly Color BodyText = Color.FromArgb(55, 55, 55);
        private static readonly Color Muted = Color.FromArgb(96, 96, 96);
        private static readonly Color Line = Color.FromArgb(220, 220, 220);
        private static readonly Color Success = Color.FromArgb(0, 120, 60);
        private static readonly Color Failure = Color.FromArgb(176, 42, 42);

        private readonly Label locationValue;
        private readonly CheckBox extractCheck;
        private readonly GroupBox stepsGroup;
        private readonly Label stepsLabel;
        private readonly Label statusLabel;
        private readonly ProgressBar progress;
        private readonly Button openFolderButton;
        private readonly Button uninstallButton;
        private readonly Button installButton;
        private readonly Button closeButton;

        private bool busy;

        public SetupForm()
        {
            Text = "SoundCloud Discord RPC Setup " + InstallerCore.Version;
            Font = new Font("Segoe UI", 9.5F, FontStyle.Regular, GraphicsUnit.Point);
            ClientSize = new Size(600, 446);
            FormBorderStyle = FormBorderStyle.FixedSingle;
            MaximizeBox = false;
            StartPosition = FormStartPosition.CenterScreen;
            BackColor = Color.FromArgb(247, 247, 247);
            try
            {
                Icon = Icon.ExtractAssociatedIcon(Application.ExecutablePath);
            }
            catch (Exception)
            {
            }

            Panel header = new Panel();
            header.Dock = DockStyle.Top;
            header.Height = 96;
            header.BackColor = Color.White;
            header.Paint += HeaderPaint;

            Label titleLabel = new Label();
            titleLabel.Text = "SoundCloud Discord RPC";
            titleLabel.Font = new Font("Segoe UI", 17F, FontStyle.Bold, GraphicsUnit.Point);
            titleLabel.ForeColor = Ink;
            titleLabel.BackColor = Color.Transparent;
            titleLabel.Location = new Point(92, 20);
            titleLabel.Size = new Size(484, 36);
            titleLabel.TextAlign = ContentAlignment.MiddleLeft;

            Label subtitleLabel = new Label();
            subtitleLabel.Text = "Companion app and browser extension setup";
            subtitleLabel.Font = new Font("Segoe UI", 9.5F, FontStyle.Regular, GraphicsUnit.Point);
            subtitleLabel.ForeColor = Muted;
            subtitleLabel.BackColor = Color.Transparent;
            subtitleLabel.Location = new Point(94, 57);
            subtitleLabel.Size = new Size(480, 22);

            header.Controls.Add(titleLabel);
            header.Controls.Add(subtitleLabel);

            Label locationLabel = new Label();
            locationLabel.Text = "Install location";
            locationLabel.Font = new Font("Segoe UI", 8.5F, FontStyle.Regular, GraphicsUnit.Point);
            locationLabel.ForeColor = Muted;
            locationLabel.Location = new Point(28, 110);
            locationLabel.Size = new Size(544, 18);

            locationValue = new Label();
            locationValue.Text = @"%LOCALAPPDATA%\SoundCloudDiscordRPC";
            locationValue.BackColor = Color.White;
            locationValue.ForeColor = Ink;
            locationValue.BorderStyle = BorderStyle.FixedSingle;
            locationValue.TextAlign = ContentAlignment.MiddleLeft;
            locationValue.Padding = new Padding(8, 0, 8, 0);
            locationValue.AutoEllipsis = true;
            locationValue.Location = new Point(28, 130);
            locationValue.Size = new Size(544, 28);

            extractCheck = new CheckBox();
            extractCheck.Text = "Also extract the browser extension to the install folder";
            extractCheck.AutoSize = true;
            extractCheck.Checked = true;
            extractCheck.ForeColor = Ink;
            extractCheck.Location = new Point(28, 169);
            extractCheck.CheckedChanged += delegate { UpdateStepsText(); };

            stepsGroup = new GroupBox();
            stepsGroup.Text = "After installation";
            stepsGroup.ForeColor = Ink;
            stepsGroup.Location = new Point(28, 206);
            stepsGroup.Size = new Size(544, 120);

            stepsLabel = new Label();
            stepsLabel.Location = new Point(14, 24);
            stepsLabel.Size = new Size(516, 88);
            stepsLabel.Font = new Font("Segoe UI", 9F, FontStyle.Regular, GraphicsUnit.Point);
            stepsLabel.ForeColor = BodyText;
            stepsGroup.Controls.Add(stepsLabel);

            statusLabel = new Label();
            statusLabel.Text = "Ready to install.";
            statusLabel.ForeColor = Muted;
            statusLabel.Location = new Point(28, 338);
            statusLabel.Size = new Size(544, 20);

            progress = new ProgressBar();
            progress.Location = new Point(28, 360);
            progress.Size = new Size(544, 14);
            progress.Minimum = 0;
            progress.Maximum = 100;
            progress.Style = ProgressBarStyle.Blocks;

            Panel separator = new Panel();
            separator.BackColor = Line;
            separator.Location = new Point(0, 388);
            separator.Size = new Size(600, 1);

            openFolderButton = new Button();
            openFolderButton.Text = "Open folder";
            openFolderButton.FlatStyle = FlatStyle.System;
            openFolderButton.Location = new Point(20, 400);
            openFolderButton.Size = new Size(112, 30);
            openFolderButton.Click += delegate { OpenInstallFolder(); };

            uninstallButton = new Button();
            uninstallButton.Text = "Uninstall";
            uninstallButton.FlatStyle = FlatStyle.System;
            uninstallButton.Location = new Point(244, 400);
            uninstallButton.Size = new Size(100, 30);
            uninstallButton.Click += delegate { StartUninstall(); };

            installButton = new Button();
            installButton.Text = "Install";
            installButton.FlatStyle = FlatStyle.System;
            installButton.Location = new Point(354, 400);
            installButton.Size = new Size(122, 30);
            installButton.Click += delegate { StartInstall(); };

            closeButton = new Button();
            closeButton.Text = "Close";
            closeButton.FlatStyle = FlatStyle.System;
            closeButton.Location = new Point(486, 400);
            closeButton.Size = new Size(90, 30);
            closeButton.Click += delegate { Close(); };

            Controls.Add(header);
            Controls.Add(locationLabel);
            Controls.Add(locationValue);
            Controls.Add(extractCheck);
            Controls.Add(stepsGroup);
            Controls.Add(statusLabel);
            Controls.Add(progress);
            Controls.Add(separator);
            Controls.Add(openFolderButton);
            Controls.Add(uninstallButton);
            Controls.Add(installButton);
            Controls.Add(closeButton);

            AcceptButton = installButton;
            CancelButton = closeButton;

            UpdateStepsText();
            UpdateButtons();
        }

        private void HeaderPaint(object sender, PaintEventArgs e)
        {
            Panel panel = (Panel)sender;
            Graphics g = e.Graphics;
            g.SmoothingMode = SmoothingMode.AntiAlias;

            int x = 24;
            int y = 22;
            int s = 52;
            using (GraphicsPath path = RoundedRect(new Rectangle(x, y, s, s), 12))
            using (SolidBrush brush = new SolidBrush(Accent))
            {
                g.FillPath(brush, path);
            }

            using (Pen pen = new Pen(Color.White, 3.5F))
            {
                pen.StartCap = LineCap.Round;
                pen.EndCap = LineCap.Round;
                float cx = x + s / 2F;
                int[] offsets = new int[] { -14, -7, 0, 7, 14 };
                int[] heights = new int[] { 10, 18, 26, 20, 12 };
                for (int i = 0; i < offsets.Length; i++)
                {
                    float px = cx + offsets[i];
                    float top = y + s / 2F - heights[i] / 2F;
                    float bottom = y + s / 2F + heights[i] / 2F;
                    g.DrawLine(pen, px, top, px, bottom);
                }
            }

            using (Pen line = new Pen(Line))
            {
                g.DrawLine(line, 0, panel.Height - 1, panel.Width, panel.Height - 1);
            }
        }

        private static GraphicsPath RoundedRect(Rectangle bounds, int radius)
        {
            int d = radius * 2;
            GraphicsPath path = new GraphicsPath();
            path.AddArc(bounds.X, bounds.Y, d, d, 180, 90);
            path.AddArc(bounds.Right - d, bounds.Y, d, d, 270, 90);
            path.AddArc(bounds.Right - d, bounds.Bottom - d, d, d, 0, 90);
            path.AddArc(bounds.X, bounds.Bottom - d, d, d, 90, 90);
            path.CloseFigure();
            return path;
        }

        private void UpdateStepsText()
        {
            if (extractCheck.Checked)
            {
                stepsLabel.Text =
                    "1. Open chrome://extensions (or edge://extensions) and enable Developer mode.\r\n"
                        + "2. Click \"Load unpacked\" and select the extension folder from the install folder.\r\n"
                        + "3. Restart the browser and keep Discord running.";
            }
            else
            {
                stepsLabel.Text =
                    "1. Open chrome://extensions (or edge://extensions) and enable Developer mode.\r\n"
                        + "2. Download the extension zip from the release, unzip it and click \"Load unpacked\".\r\n"
                        + "3. Restart the browser and keep Discord running.";
            }
        }

        private void UpdateButtons()
        {
            bool installed = InstallerCore.IsInstalled();
            installButton.Enabled = !busy;
            installButton.Text = installed ? "Reinstall" : "Install";
            uninstallButton.Enabled = !busy && installed;
            closeButton.Enabled = !busy;
            openFolderButton.Enabled = !busy && Directory.Exists(InstallerCore.InstallDir);
            extractCheck.Enabled = !busy;
        }

        private void SetBusy(bool value, string status)
        {
            busy = value;
            statusLabel.ForeColor = Muted;
            statusLabel.Text = status;
            if (value)
            {
                progress.Style = ProgressBarStyle.Marquee;
                progress.MarqueeAnimationSpeed = 30;
            }
            else
            {
                progress.MarqueeAnimationSpeed = 0;
                progress.Style = ProgressBarStyle.Blocks;
            }
            UpdateButtons();
        }

        private void StartInstall()
        {
            if (busy)
            {
                return;
            }
            bool extract = extractCheck.Checked;
            SetBusy(true, "Installing...");
            Thread thread = new Thread(delegate()
            {
                Exception error = null;
                try
                {
                    InstallerCore.Install(extract);
                }
                catch (Exception ex)
                {
                    error = ex;
                }
                Notify(delegate { FinishInstall(error); });
            });
            thread.IsBackground = true;
            thread.Start();
        }

        private void FinishInstall(Exception error)
        {
            SetBusy(false, "Installing...");
            if (error != null)
            {
                progress.Value = 0;
                statusLabel.ForeColor = Failure;
                statusLabel.Text = "Installation failed.";
                UpdateButtons();
                UiDialog.ShowError(this, Text + " - Error", error.Message);
                return;
            }

            progress.Value = 100;
            statusLabel.ForeColor = Success;
            bool extensionReady = File.Exists(Path.Combine(InstallerCore.ExtensionDir, "manifest.json"));
            statusLabel.Text = extensionReady
                ? "Installed. The browser extension is ready to load."
                : "Companion installed.";
            UpdateButtons();
            UpdateStepsText();

            string message;
            if (extensionReady)
            {
                message =
                    "Installation complete.\n\n"
                        + "The companion is installed for the current user. The browser extension was extracted to the extension folder (use \"Open folder\" to open the install folder).\n\n"
                        + "1. Open chrome://extensions and enable Developer mode.\n"
                        + "2. Click \"Load unpacked\" and select the extension folder.\n"
                        + "3. Restart the browser and keep Discord running.";
            }
            else
            {
                message =
                    "Installation complete.\n\n"
                        + "The companion is installed for the current user. Download the extension zip from the release and load it in chrome://extensions.";
            }
            UiDialog.ShowInfo(this, "Installation complete", message);
        }

        private void StartUninstall()
        {
            if (busy)
            {
                return;
            }
            string question =
                "Remove SoundCloud Discord RPC from this computer?\n\n"
                    + "This deletes the companion files and registration. The browser extension must be removed manually on the extensions page.";
            if (!UiDialog.Confirm(this, Text, question))
            {
                return;
            }

            SetBusy(true, "Uninstalling...");
            Thread thread = new Thread(delegate()
            {
                Exception error = null;
                try
                {
                    InstallerCore.Uninstall();
                }
                catch (Exception ex)
                {
                    error = ex;
                }
                Notify(delegate { FinishUninstall(error); });
            });
            thread.IsBackground = true;
            thread.Start();
        }

        private void FinishUninstall(Exception error)
        {
            SetBusy(false, "Uninstalling...");
            progress.Value = 0;
            if (error != null)
            {
                statusLabel.ForeColor = Failure;
                statusLabel.Text = "Uninstall failed.";
                UpdateButtons();
                UiDialog.ShowError(this, Text + " - Error", error.Message);
                return;
            }

            statusLabel.ForeColor = Success;
            statusLabel.Text = "Uninstalled.";
            UpdateButtons();
            UpdateStepsText();
            UiDialog.ShowInfo(
                this,
                "Uninstall complete",
                "SoundCloud Discord RPC was removed from this computer.\n\nIf the extension is still loaded, remove it manually on chrome://extensions.");
        }

        private void Notify(Action callback)
        {
            try
            {
                if (!IsDisposed && IsHandleCreated)
                {
                    BeginInvoke(callback);
                }
            }
            catch (InvalidOperationException)
            {
            }
        }

        private void OpenInstallFolder()
        {
            string dir = InstallerCore.InstallDir;
            if (!Directory.Exists(dir))
            {
                return;
            }
            try
            {
                Process.Start("explorer.exe", "\"" + dir + "\"");
            }
            catch (Exception ex)
            {
                UiDialog.ShowError(this, Text + " - Error", ex.Message);
            }
        }

        protected override void OnFormClosing(FormClosingEventArgs e)
        {
            if (busy)
            {
                e.Cancel = true;
                return;
            }
            base.OnFormClosing(e);
        }
    }
}
