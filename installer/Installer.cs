using System;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.IO.Compression;
using System.Reflection;
using System.Security;
using System.Windows.Forms;
using Microsoft.Win32;

namespace SoundCloudRpcSetup
{
    internal sealed class InstallerException : Exception
    {
        public InstallerException(string message) : base(message)
        {
        }
    }

    internal static class Texts
    {
        public static readonly bool Russian =
            CultureInfo.CurrentUICulture.TwoLetterISOLanguageName == "ru";

        public static string L(string english, string russian)
        {
            return Russian ? russian : english;
        }
    }

    internal static class InstallerCore
    {
        public const string HostName = "com.soundcloud.discord_rpc";
        public const string ExtensionId = "gbbbfhhkckcooibnhkliankhikholbib";
        public const string HostFileName = "soundcloud-rpc.exe";

        private static readonly string[] BrowserKeys = new string[]
        {
            @"Software\Google\Chrome\NativeMessagingHosts",
            @"Software\Microsoft\Edge\NativeMessagingHosts",
            @"Software\BraveSoftware\Brave-Browser\NativeMessagingHosts",
            @"Software\Chromium\NativeMessagingHosts",
            @"Software\Yandex\YandexBrowser\NativeMessagingHosts",
        };

        public static string InstallDir
        {
            get
            {
                return Path.Combine(
                    Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
                    "SoundCloudDiscordRPC");
            }
        }

        public static string HostPath
        {
            get { return Path.Combine(InstallDir, HostFileName); }
        }

        public static string ExtensionDir
        {
            get { return Path.Combine(InstallDir, "extension"); }
        }

        public static bool IsInstalled()
        {
            if (File.Exists(HostPath) || File.Exists(Path.Combine(InstallDir, HostName + ".json")))
            {
                return true;
            }
            foreach (string baseKey in BrowserKeys)
            {
                using (RegistryKey key = Registry.CurrentUser.OpenSubKey(baseKey + "\\" + HostName))
                {
                    if (key != null)
                    {
                        return true;
                    }
                }
            }
            return false;
        }

        public static void Install(bool extractExtension)
        {
            string dir = InstallDir;
            string temp = HostPath + ".new";
            try
            {
                Directory.CreateDirectory(dir);
                using (Stream payload = OpenPayload("payload.host.exe"))
                using (FileStream file = new FileStream(temp, FileMode.Create, FileAccess.Write, FileShare.None))
                {
                    payload.CopyTo(file);
                }
                CopyHost(temp);
                if (extractExtension)
                {
                    ExtractExtension();
                }
                RunHost("--install --quiet");
            }
            catch (InstallerException)
            {
                throw;
            }
            catch (Exception ex)
            {
                throw new InstallerException(Texts.L(
                    "Could not install SoundCloud Discord RPC.\n\n" + ex.Message,
                    "Не удалось установить SoundCloud Discord RPC.\n\n" + ex.Message));
            }
            finally
            {
                TryDelete(temp);
            }
        }

        public static void Uninstall()
        {
            string dir = InstallDir;
            StopRunningHost();

            if (File.Exists(HostPath))
            {
                try
                {
                    RunHost("--uninstall --quiet");
                }
                catch (InstallerException)
                {
                    // Registration is removed below even if the companion could not run.
                }
            }

            RemoveRegistryKeys();
            try
            {
                if (Directory.Exists(dir))
                {
                    Directory.Delete(dir, true);
                }
            }
            catch (Exception ex)
            {
                throw new InstallerException(Texts.L(
                    "The registration was removed, but some files could not be deleted. Close the browser and delete the folder %LOCALAPPDATA%\\SoundCloudDiscordRPC manually.\n\n"
                        + ex.Message,
                    "Регистрация удалена, но некоторые файлы удалить не удалось. Закройте браузер и удалите папку %LOCALAPPDATA%\\SoundCloudDiscordRPC вручную.\n\n"
                        + ex.Message));
            }
        }

        private static Stream OpenPayload(string name)
        {
            Stream stream = Assembly.GetExecutingAssembly().GetManifestResourceStream(name);
            if (stream == null)
            {
                throw new InstallerException("Missing installer payload: " + name);
            }
            return stream;
        }

        private static void CopyHost(string temp)
        {
            try
            {
                File.Copy(temp, HostPath, true);
                return;
            }
            catch (IOException)
            {
            }
            catch (UnauthorizedAccessException)
            {
            }

            StopRunningHost();
            try
            {
                File.Copy(temp, HostPath, true);
            }
            catch (Exception ex)
            {
                throw new InstallerException(Texts.L(
                    "Could not replace %LOCALAPPDATA%\\SoundCloudDiscordRPC\\soundcloud-rpc.exe. Close all browser windows and try again.\n\n"
                        + ex.Message,
                    "Не удалось заменить %LOCALAPPDATA%\\SoundCloudDiscordRPC\\soundcloud-rpc.exe. Закройте все окна браузера и повторите попытку.\n\n"
                        + ex.Message));
            }
        }

        private static void ExtractExtension()
        {
            string extDir = ExtensionDir;
            try
            {
                if (Directory.Exists(extDir))
                {
                    Directory.Delete(extDir, true);
                }
                Directory.CreateDirectory(extDir);
                string root = Path.GetFullPath(extDir) + Path.DirectorySeparatorChar;

                using (Stream payload = OpenPayload("payload.extension.zip"))
                using (ZipArchive archive = new ZipArchive(payload, ZipArchiveMode.Read))
                {
                    foreach (ZipArchiveEntry entry in archive.Entries)
                    {
                        string relative = entry.FullName.Replace('/', Path.DirectorySeparatorChar);
                        string destination = Path.GetFullPath(Path.Combine(extDir, relative));
                        if (!destination.StartsWith(root, StringComparison.OrdinalIgnoreCase))
                        {
                            throw new InstallerException("Invalid extension archive entry.");
                        }
                        if (relative.EndsWith(Path.DirectorySeparatorChar.ToString()))
                        {
                            Directory.CreateDirectory(destination);
                            continue;
                        }
                        Directory.CreateDirectory(Path.GetDirectoryName(destination));
                        using (Stream source = entry.Open())
                        using (FileStream target = new FileStream(destination, FileMode.Create, FileAccess.Write, FileShare.None))
                        {
                            source.CopyTo(target);
                        }
                    }
                }
            }
            catch (InstallerException)
            {
                throw;
            }
            catch (Exception ex)
            {
                throw new InstallerException(Texts.L(
                    "The companion was copied, but the browser extension could not be extracted.\n\n" + ex.Message,
                    "Companion скопирован, но расширение для браузера распаковать не удалось.\n\n" + ex.Message));
            }
        }

        private static void RunHost(string arguments)
        {
            ProcessStartInfo info = new ProcessStartInfo(HostPath, arguments);
            info.UseShellExecute = false;
            info.CreateNoWindow = true;
            info.WorkingDirectory = InstallDir;
            try
            {
                using (Process process = Process.Start(info))
                {
                    if (process == null)
                    {
                        throw new InstallerException("Could not start the companion.");
                    }
                    if (!process.WaitForExit(30000))
                    {
                        try
                        {
                            process.Kill();
                        }
                        catch (Exception)
                        {
                        }
                        throw new InstallerException(Texts.L(
                            "The companion did not finish in time.",
                            "Companion не завершил работу вовремя."));
                    }
                    if (process.ExitCode != 0)
                    {
                        throw new InstallerException(Texts.L(
                            "Could not register the native messaging host. See %LOCALAPPDATA%\\SoundCloudDiscordRPC\\host.log for details.",
                            "Не удалось зарегистрировать native messaging host. Подробности в %LOCALAPPDATA%\\SoundCloudDiscordRPC\\host.log."));
                    }
                }
            }
            catch (InstallerException)
            {
                throw;
            }
            catch (Exception ex)
            {
                throw new InstallerException(Texts.L(
                    "Could not start the companion.\n\n" + ex.Message,
                    "Не удалось запустить companion.\n\n" + ex.Message));
            }
        }

        private static void StopRunningHost()
        {
            try
            {
                foreach (Process process in Process.GetProcessesByName("soundcloud-rpc"))
                {
                    try
                    {
                        string runningPath = process.MainModule.FileName;
                        if (string.Equals(Path.GetFullPath(runningPath), Path.GetFullPath(HostPath), StringComparison.OrdinalIgnoreCase))
                        {
                            process.Kill();
                            process.WaitForExit(3000);
                        }
                    }
                    catch (Exception)
                    {
                    }
                    finally
                    {
                        process.Dispose();
                    }
                }
            }
            catch (Exception)
            {
            }
        }

        private static void RemoveRegistryKeys()
        {
            foreach (string baseKey in BrowserKeys)
            {
                try
                {
                    Registry.CurrentUser.DeleteSubKeyTree(baseKey + "\\" + HostName, false);
                }
                catch (ArgumentException)
                {
                }
                catch (SecurityException)
                {
                }
                catch (UnauthorizedAccessException)
                {
                }
            }
        }

        private static void TryDelete(string path)
        {
            try
            {
                if (File.Exists(path))
                {
                    File.Delete(path);
                }
            }
            catch (Exception)
            {
            }
        }
    }
}
