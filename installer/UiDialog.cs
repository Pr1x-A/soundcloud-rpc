using System;
using System.Drawing;
using System.Windows.Forms;

namespace SoundCloudRpcSetup
{
    internal static class UiDialog
    {
        public static void ShowInfo(IWin32Window owner, string title, string text)
        {
            Show(owner, title, text, false);
        }

        public static void ShowError(IWin32Window owner, string title, string text)
        {
            Show(owner, title, text, false);
        }

        public static bool Confirm(IWin32Window owner, string title, string text)
        {
            return Show(owner, title, text, true);
        }

        private static bool Show(IWin32Window owner, string title, string text, bool confirm)
        {
            using (Form form = new Form())
            {
                form.Text = title;
                form.Font = new Font("Segoe UI", 9.5F, FontStyle.Regular, GraphicsUnit.Point);
                form.FormBorderStyle = FormBorderStyle.FixedDialog;
                form.MaximizeBox = false;
                form.MinimizeBox = false;
                form.ShowInTaskbar = false;
                form.StartPosition = owner == null ? FormStartPosition.CenterScreen : FormStartPosition.CenterParent;
                form.BackColor = Color.FromArgb(247, 247, 247);
                form.ClientSize = new Size(430, 160);

                Label body = new Label();
                body.Text = text;
                body.ForeColor = Color.FromArgb(32, 32, 32);
                body.BackColor = Color.Transparent;
                body.AutoSize = false;
                body.Location = new Point(20, 18);
                body.Size = new Size(390, 80);

                int textHeight = TextRenderer.MeasureText(
                    text,
                    body.Font,
                    new Size(390, int.MaxValue),
                    TextFormatFlags.WordBreak | TextFormatFlags.TextBoxControl).Height;
                int contentHeight = Math.Max(80, textHeight);
                int buttonTop = 18 + contentHeight + 20;
                form.ClientSize = new Size(430, buttonTop + 30 + 18);

                form.Controls.Add(body);
                body.Size = new Size(390, contentHeight);

                Button defaultButton;
                if (confirm)
                {
                    Button yesButton = new Button();
                    yesButton.Text = "Yes";
                    yesButton.FlatStyle = FlatStyle.System;
                    yesButton.Location = new Point(232, buttonTop);
                    yesButton.Size = new Size(84, 30);
                    yesButton.DialogResult = DialogResult.Yes;

                    Button noButton = new Button();
                    noButton.Text = "No";
                    noButton.FlatStyle = FlatStyle.System;
                    noButton.Location = new Point(324, buttonTop);
                    noButton.Size = new Size(84, 30);
                    noButton.DialogResult = DialogResult.No;

                    form.Controls.Add(yesButton);
                    form.Controls.Add(noButton);
                    form.AcceptButton = yesButton;
                    form.CancelButton = noButton;
                    defaultButton = noButton;
                }
                else
                {
                    Button okButton = new Button();
                    okButton.Text = "OK";
                    okButton.FlatStyle = FlatStyle.System;
                    okButton.Location = new Point(324, buttonTop);
                    okButton.Size = new Size(84, 30);
                    okButton.DialogResult = DialogResult.OK;

                    form.Controls.Add(okButton);
                    form.AcceptButton = okButton;
                    form.CancelButton = okButton;
                    defaultButton = okButton;
                }

                form.Shown += delegate { defaultButton.Focus(); };
                return form.ShowDialog(owner) == DialogResult.Yes;
            }
        }
    }
}
