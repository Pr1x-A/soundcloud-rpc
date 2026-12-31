using System;
using System.Reflection;
using System.Windows.Forms;

[assembly: AssemblyTitle("SoundCloud Discord RPC Setup")]
[assembly: AssemblyDescription("Installer for the SoundCloud Discord RPC companion")]
[assembly: AssemblyProduct("SoundCloud Discord RPC")]
[assembly: AssemblyCompany("Pr1x-A")]
[assembly: AssemblyVersion("1.0.0.0")]
[assembly: AssemblyFileVersion("1.0.0.0")]

namespace SoundCloudRpcSetup
{
    internal static class Program
    {
        [STAThread]
        private static int Main(string[] args)
        {
            bool quiet = HasArg(args, "--quiet") || HasArg(args, "--silent") || HasArg(args, "/S");

            if (HasArg(args, "--install"))
            {
                try
                {
                    InstallerCore.Install(true);
                    return 0;
                }
                catch (Exception ex)
                {
                    if (!quiet)
                    {
                        MessageBox.Show(ex.Message, Texts.L("SoundCloud Discord RPC Setup", "Установка SoundCloud Discord RPC"), MessageBoxButtons.OK, MessageBoxIcon.Error);
                    }
                    return 1;
                }
            }

            if (HasArg(args, "--uninstall"))
            {
                try
                {
                    InstallerCore.Uninstall();
                    return 0;
                }
                catch (Exception ex)
                {
                    if (!quiet)
                    {
                        MessageBox.Show(ex.Message, Texts.L("SoundCloud Discord RPC Setup", "Установка SoundCloud Discord RPC"), MessageBoxButtons.OK, MessageBoxIcon.Error);
                    }
                    return 1;
                }
            }

            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            Application.Run(new SetupForm());
            return 0;
        }

        private static bool HasArg(string[] args, string value)
        {
            foreach (string arg in args)
            {
                if (string.Equals(arg, value, StringComparison.OrdinalIgnoreCase))
                {
                    return true;
                }
            }
            return false;
        }
    }
}
