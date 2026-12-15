using System;
using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Text;
using System.Drawing.Drawing2D;
using System.Windows.Forms;
using Microsoft.Win32;

namespace ScreenGuard
{
    internal static class Native
    {
        [StructLayout(LayoutKind.Sequential)]
        public struct LASTINPUTINFO
        {
            public uint cbSize;
            public uint dwTime;
        }

        [DllImport("user32.dll")]
        public static extern bool GetLastInputInfo(ref LASTINPUTINFO plii);

        [DllImport("kernel32.dll")]
        public static extern uint GetTickCount();

        [DllImport("user32.dll")]
        public static extern bool RegisterHotKey(IntPtr hWnd, int id, uint fsModifiers, uint vk);

        [DllImport("user32.dll")]
        public static extern bool UnregisterHotKey(IntPtr hWnd, int id);

        [DllImport("user32.dll")]
        public static extern bool SetForegroundWindow(IntPtr hWnd);

        [DllImport("user32.dll")]
        public static extern IntPtr GetForegroundWindow();

        public const int WM_HOTKEY = 0x0312;
        public const int WM_CLOSE = 0x0010;
        public const uint MOD_CONTROL = 0x0002;
        public const uint MOD_ALT = 0x0001;
        public const uint VK_L = 0x4C;

        public static uint IdleMilliseconds()
        {
            LASTINPUTINFO lii = new LASTINPUTINFO();
            lii.cbSize = (uint)Marshal.SizeOf(typeof(LASTINPUTINFO));
            if (!GetLastInputInfo(ref lii)) return 0;
            return unchecked(GetTickCount() - lii.dwTime);
        }
    }

    internal sealed class Config
    {
        public int IdleMinutes = 5;
        public int BlurRadius = 5;
        public bool StartWithWindows = true;
        public const string DefaultLockTitle = "Screen locked";
        public const int MaxLockTitleLength = 60;
        public string LockTitle = DefaultLockTitle;
        public byte[] Salt;
        public byte[] Hash;
        public string FilePath;
        public const int Iterations = 20000;

        public static Config Load()
        {
            Config c = new Config();
            string dir = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "ScreenGuard");
            Directory.CreateDirectory(dir);
            c.FilePath = Path.Combine(dir, "config.dat");
            if (!File.Exists(c.FilePath)) return c;

            try
            {
                string[] lines = File.ReadAllLines(c.FilePath);
                for (int i = 0; i < lines.Length; i++)
                {
                    string line = lines[i];
                    int eq = line.IndexOf('=');
                    if (eq < 1) continue;
                    string key = line.Substring(0, eq).Trim();
                    string val = line.Substring(eq + 1).Trim();
                    if (key == "IdleMinutes") c.IdleMinutes = Clamp(int.Parse(val), 1, 120);
                    else if (key == "BlurRadius") c.BlurRadius = Clamp(int.Parse(val), 2, 12);
                    else if (key == "StartWithWindows") c.StartWithWindows = val == "1";
                    else if (key == "LockTitle") c.LockTitle = CleanLockTitle(val);
                    else if (key == "Salt") c.Salt = Convert.FromBase64String(val);
                    else if (key == "Hash") c.Hash = Convert.FromBase64String(val);
                }
            }
            catch (Exception)
            {
                // Corrupt config: start fresh so the user can set a new PIN.
                c.Salt = null;
                c.Hash = null;
            }
            return c;
        }

        // Single line, trimmed, length-capped; falls back to the default when empty.
        public static string CleanLockTitle(string title)
        {
            if (title == null) return DefaultLockTitle;
            string t = title.Replace("\r", " ").Replace("\n", " ").Trim();
            if (t.Length > MaxLockTitleLength) t = t.Substring(0, MaxLockTitleLength).Trim();
            return t.Length == 0 ? DefaultLockTitle : t;
        }

        private static int Clamp(int v, int lo, int hi)
        {
            if (v < lo) return lo;
            if (v > hi) return hi;
            return v;
        }

        public bool HasPin
        {
            get { return Salt != null && Hash != null && Salt.Length > 0 && Hash.Length > 0; }
        }

        public static bool IsPinValid(string pin)
        {
            if (pin == null || pin.Length != 6) return false;
            for (int i = 0; i < pin.Length; i++)
                if (pin[i] < '0' || pin[i] > '9') return false;
            return true;
        }

        public void SetPin(string pin)
        {
            Salt = new byte[16];
            using (RNGCryptoServiceProvider rng = new RNGCryptoServiceProvider())
                rng.GetBytes(Salt);
            Hash = Derive(pin, Salt);
        }

        private static byte[] Derive(string pin, byte[] salt)
        {
            using (Rfc2898DeriveBytes pbkdf = new Rfc2898DeriveBytes(pin, salt, Iterations))
                return pbkdf.GetBytes(32);
        }

        public bool VerifyPin(string pin)
        {
            if (!HasPin || !IsPinValid(pin)) return false;
            byte[] h = Derive(pin, Salt);
            if (h.Length != Hash.Length) return false;
            int diff = 0;
            for (int i = 0; i < h.Length; i++) diff |= h[i] ^ Hash[i];
            return diff == 0;
        }

        public void Save()
        {
            StringBuilder sb = new StringBuilder();
            sb.Append("IdleMinutes=").Append(IdleMinutes).AppendLine();
            sb.Append("BlurRadius=").Append(BlurRadius).AppendLine();
            sb.Append("StartWithWindows=").Append(StartWithWindows ? "1" : "0").AppendLine();
            sb.Append("LockTitle=").Append(CleanLockTitle(LockTitle)).AppendLine();
            if (HasPin)
            {
                sb.Append("Salt=").Append(Convert.ToBase64String(Salt)).AppendLine();
                sb.Append("Hash=").Append(Convert.ToBase64String(Hash)).AppendLine();
            }
            string tmp = FilePath + ".tmp";
            File.WriteAllText(tmp, sb.ToString());
            if (File.Exists(FilePath)) File.Delete(FilePath);
            File.Move(tmp, FilePath);
        }

        public void ApplyStartup()
        {
            try
            {
                using (RegistryKey key = Registry.CurrentUser.OpenSubKey(@"SOFTWARE\Microsoft\Windows\CurrentVersion\Run", true))
                {
                    if (key == null) return;
                    if (StartWithWindows)
                        key.SetValue("ScreenGuard", "\"" + Application.ExecutablePath + "\"");
                    else
                        key.DeleteValue("ScreenGuard", false);
                }
            }
            catch (Exception)
            {
                // Startup registration is optional.
            }
        }
    }

    internal sealed class HotkeyWindow : NativeWindow
    {
        public event Action Hotkey;

        public HotkeyWindow()
        {
            CreateParams cp = new CreateParams();
            cp.Caption = "ScreenGuardHotkeyHost";
            CreateHandle(cp);
        }

        public bool Register()
        {
            return Native.RegisterHotKey(Handle, 1, Native.MOD_CONTROL | Native.MOD_ALT, Native.VK_L);
        }

        protected override void WndProc(ref Message m)
        {
            if (m.Msg == Native.WM_HOTKEY && m.WParam.ToInt32() == 1)
            {
                if (Hotkey != null) Hotkey();
            }
            base.WndProc(ref m);
        }
    }

    internal sealed class TrayApp : ApplicationContext
    {
        private readonly Config cfg;
        private readonly NotifyIcon tray;
        private readonly Timer idleTimer;
        private readonly HotkeyWindow hotkeyWindow;
        private LockForm lockForm;

        public TrayApp(Config config)
        {
            cfg = config;
            cfg.ApplyStartup();

            tray = new NotifyIcon();
            Icon appIcon = null;
            try { appIcon = Icon.ExtractAssociatedIcon(Application.ExecutablePath); } catch { }
            tray.Icon = appIcon ?? SystemIcons.Application;
            tray.Text = "ScreenGuard - privacy screen";
            tray.Visible = true;
            tray.ContextMenuStrip = BuildMenu();
            tray.DoubleClick += delegate(object s, EventArgs e) { LockNow(); };

            idleTimer = new Timer();
            idleTimer.Interval = 1000;
            idleTimer.Tick += delegate(object s, EventArgs e) { CheckIdle(); };
            idleTimer.Start();

            hotkeyWindow = new HotkeyWindow();
            hotkeyWindow.Hotkey += delegate() { LockNow(); };
            hotkeyWindow.Register();
        }

        private ContextMenuStrip BuildMenu()
        {
            ContextMenuStrip menu = new ContextMenuStrip();
            menu.Items.Add("Lock screen now (Ctrl+Alt+L)", null, delegate(object s, EventArgs e) { LockNow(); });
            menu.Items.Add("Settings...", null, delegate(object s, EventArgs e) { ShowSettings(); });
            menu.Items.Add("Change PIN...", null, delegate(object s, EventArgs e) { ShowChangePin(); });
            menu.Items.Add(new ToolStripSeparator());
            menu.Items.Add("Exit", null, delegate(object s, EventArgs e) { ExitApp(); });
            return menu;
        }

        private void CheckIdle()
        {
            if (lockForm != null) return;
            uint idle = Native.IdleMilliseconds();
            if (idle >= (uint)(cfg.IdleMinutes * 60 * 1000)) LockNow();
        }

        private void LockNow()
        {
            if (lockForm != null) return;
            try
            {
                lockForm = new LockForm(cfg);
                lockForm.FormClosed += delegate(object s, FormClosedEventArgs e)
                {
                    lockForm = null;
                };
                lockForm.Show();
            }
            catch (Exception ex)
            {
                MessageBox.Show("Could not lock the screen: " + ex.Message, "ScreenGuard", MessageBoxButtons.OK, MessageBoxIcon.Error);
            }
        }

        private void ShowSettings()
        {
            using (SettingsForm f = new SettingsForm(cfg))
            {
                if (f.ShowDialog() == DialogResult.OK)
                {
                    cfg.Save();
                    cfg.ApplyStartup();
                }
            }
        }

        private void ShowChangePin()
        {
            using (ChangePinForm f = new ChangePinForm(cfg))
            {
                if (f.ShowDialog() == DialogResult.OK)
                {
                    cfg.SetPin(f.NewPin);
                    cfg.Save();
                    MessageBox.Show("PIN changed successfully.", "ScreenGuard");
                }
            }
        }

        private void ExitApp()
        {
            using (PinPromptForm f = new PinPromptForm("Enter your password to exit ScreenGuard:"))
            {
                if (f.ShowDialog() != DialogResult.OK) return;
                if (!cfg.VerifyPin(f.Pin))
                {
                    MessageBox.Show("Incorrect PIN.", "ScreenGuard", MessageBoxButtons.OK, MessageBoxIcon.Warning);
                    return;
                }
            }
            idleTimer.Stop();
            tray.Visible = false;
            ExitThread();
        }

        protected override void Dispose(bool disposing)
        {
            if (disposing)
            {
                if (idleTimer != null) idleTimer.Dispose();
                if (tray != null) { tray.Visible = false; tray.Dispose(); }
                if (hotkeyWindow != null)
                {
                    Native.UnregisterHotKey(hotkeyWindow.Handle, 1);
                    hotkeyWindow.DestroyHandle();
                }
            }
            base.Dispose(disposing);
        }
    }

    internal sealed class LockForm : Form
    {
        private readonly Config cfg;
        private readonly Bitmap background;
        private readonly TextBox pinBox;
        private readonly Label messageLabel;
        private readonly Button unlockButton;
        private readonly Timer focusTimer;
        private readonly Timer cooldownTimer;
        private int failures;
        private DateTime cooldownUntil = DateTime.MinValue;
        private bool allowClose;

        public LockForm(Config config)
        {
            cfg = config;
            Rectangle vs = SystemInformation.VirtualScreen;

            this.Text = "Screen locked";
            this.FormBorderStyle = FormBorderStyle.None;
            this.StartPosition = FormStartPosition.Manual;
            this.Bounds = vs;
            this.TopMost = true;
            this.ShowInTaskbar = false;
            this.ControlBox = false;
            this.KeyPreview = true;
            this.BackColor = Color.Black;

            background = CaptureAndBlur(vs);
            this.BackgroundImage = background;
            this.BackgroundImageLayout = ImageLayout.Stretch;

            Panel dim = new Panel();
            dim.Dock = DockStyle.Fill;
            dim.BackColor = Color.FromArgb(75, 0, 0, 0);
            this.Controls.Add(dim);

            Panel card = new Panel();
            card.Width = 380;
            card.Height = 250;
            card.BackColor = Color.FromArgb(240, 18, 20, 28);
            card.Location = new Point((vs.Width - card.Width) / 2, (vs.Height - card.Height) / 2);

            Label title = new Label();
            title.Text = Config.CleanLockTitle(cfg.LockTitle);
            title.AutoEllipsis = true;
            title.UseMnemonic = false;
            title.ForeColor = Color.White;
            title.Font = new Font("Segoe UI", 18f, FontStyle.Bold);
            title.TextAlign = ContentAlignment.MiddleCenter;
            title.Dock = DockStyle.Top;
            title.Height = 55;
            card.Controls.Add(title);

            messageLabel = new Label();
            messageLabel.Text = "Enter your password";
            messageLabel.ForeColor = Color.FromArgb(210, 220, 230);
            messageLabel.Font = new Font("Segoe UI", 10f);
            messageLabel.TextAlign = ContentAlignment.MiddleCenter;
            messageLabel.Dock = DockStyle.Top;
            messageLabel.Height = 32;
            card.Controls.Add(messageLabel);

            pinBox = new TextBox();
            pinBox.Width = 220;
            pinBox.Height = 40;
            pinBox.Left = (card.Width - pinBox.Width) / 2;
            pinBox.Top = 95;
            pinBox.PasswordChar = '*';
            pinBox.MaxLength = 6;
            pinBox.Font = new Font("Segoe UI", 20f, FontStyle.Bold);
            pinBox.TextAlign = HorizontalAlignment.Center;
            pinBox.KeyPress += delegate(object s, KeyPressEventArgs e)
            {
                if (!char.IsControl(e.KeyChar) && (e.KeyChar < '0' || e.KeyChar > '9')) e.Handled = true;
            };
            pinBox.KeyDown += delegate(object s, KeyEventArgs e)
            {
                if (e.KeyCode == Keys.Enter) { TryUnlock(); e.Handled = true; e.SuppressKeyPress = true; }
            };
            card.Controls.Add(pinBox);

            unlockButton = new Button();
            unlockButton.Text = "Unlock";
            unlockButton.Width = 140;
            unlockButton.Height = 36;
            unlockButton.Left = (card.Width - unlockButton.Width) / 2;
            unlockButton.Top = 155;
            unlockButton.FlatStyle = FlatStyle.Flat;
            unlockButton.BackColor = Color.FromArgb(45, 120, 200);
            unlockButton.ForeColor = Color.White;
            unlockButton.Click += delegate(object s, EventArgs e) { TryUnlock(); };
            card.Controls.Add(unlockButton);

            dim.Controls.Add(card);

            focusTimer = new Timer();
            focusTimer.Interval = 250;
            focusTimer.Tick += delegate(object s, EventArgs e)
            {
                if (!allowClose)
                {
                    if (Native.GetForegroundWindow() != this.Handle) Native.SetForegroundWindow(this.Handle);
                    if (pinBox.Enabled && !pinBox.Focused) pinBox.Focus();
                }
            };
            focusTimer.Start();

            cooldownTimer = new Timer();
            cooldownTimer.Interval = 500;
            cooldownTimer.Tick += delegate(object s, EventArgs e)
            {
                if (DateTime.Now >= cooldownUntil)
                {
                    cooldownTimer.Stop();
                    pinBox.Enabled = true;
                    unlockButton.Enabled = true;
                    messageLabel.Text = "Enter your password";
                    pinBox.Focus();
                }
            };

            this.Load += delegate(object s, EventArgs e) { pinBox.Focus(); };
        }

        private static Bitmap CaptureAndBlur(Rectangle vs)
        {
            Bitmap src = new Bitmap(vs.Width, vs.Height, PixelFormat.Format32bppArgb);
            using (Graphics g = Graphics.FromImage(src))
                g.CopyFromScreen(vs.Left, vs.Top, 0, 0, new Size(vs.Width, vs.Height));

            int factor = Math.Max(2, cfgStaticBlur);
            Bitmap small = new Bitmap(Math.Max(1, vs.Width / factor), Math.Max(1, vs.Height / factor), PixelFormat.Format32bppArgb);
            using (Graphics g = Graphics.FromImage(small))
            {
                g.InterpolationMode = InterpolationMode.HighQualityBicubic;
                g.PixelOffsetMode = PixelOffsetMode.HighQuality;
                g.DrawImage(src, new Rectangle(0, 0, small.Width, small.Height));
            }

            Bitmap result = new Bitmap(vs.Width, vs.Height, PixelFormat.Format32bppArgb);
            using (Graphics g = Graphics.FromImage(result))
            {
                g.InterpolationMode = InterpolationMode.HighQualityBicubic;
                g.PixelOffsetMode = PixelOffsetMode.HighQuality;
                g.DrawImage(small, new Rectangle(0, 0, vs.Width, vs.Height));
            }

            src.Dispose();
            small.Dispose();
            return result;
        }

        private static int cfgStaticBlur = 5;

        public static void SetBlurFactor(int factor)
        {
            cfgStaticBlur = factor;
        }

        private void TryUnlock()
        {
            if (DateTime.Now < cooldownUntil) return;
            if (cfg.VerifyPin(pinBox.Text))
            {
                allowClose = true;
                this.DialogResult = DialogResult.OK;
                this.Close();
                return;
            }

            failures++;
            pinBox.Clear();
            if (failures >= 5)
            {
                failures = 0;
                cooldownUntil = DateTime.Now.AddSeconds(30);
                pinBox.Enabled = false;
                unlockButton.Enabled = false;
                messageLabel.Text = "Too many attempts. Try again in 30 seconds.";
                cooldownTimer.Start();
            }
            else
            {
                messageLabel.Text = "Incorrect PIN. " + (5 - failures).ToString() + " attempts left.";
            }
            pinBox.Focus();
        }

        protected override void WndProc(ref Message m)
        {
            if (m.Msg == Native.WM_CLOSE && !allowClose) return;
            base.WndProc(ref m);
        }

        protected override void Dispose(bool disposing)
        {
            if (disposing)
            {
                focusTimer.Stop();
                focusTimer.Dispose();
                cooldownTimer.Dispose();
                if (background != null) background.Dispose();
            }
            base.Dispose(disposing);
        }
    }

    internal static class PinUi
    {
        public static void DigitsOnly(object sender, KeyPressEventArgs e)
        {
            if (!char.IsControl(e.KeyChar) && (e.KeyChar < '0' || e.KeyChar > '9')) e.Handled = true;
        }

        public static TextBox MakePinBox(int left, int top)
        {
            TextBox box = new TextBox();
            box.Width = 220;
            box.Height = 34;
            box.Left = left;
            box.Top = top;
            box.PasswordChar = '*';
            box.MaxLength = 6;
            box.Font = new Font("Segoe UI", 16f);
            box.TextAlign = HorizontalAlignment.Center;
            box.KeyPress += DigitsOnly;
            return box;
        }
    }

    internal sealed class SetupForm : Form
    {
        private readonly TextBox first;
        private readonly TextBox second;

        public string Pin { get; private set; }

        public SetupForm()
        {
            this.Text = "ScreenGuard - set your PIN";
            this.FormBorderStyle = FormBorderStyle.FixedDialog;
            this.StartPosition = FormStartPosition.CenterScreen;
            this.MaximizeBox = false;
            this.MinimizeBox = false;
            this.ClientSize = new Size(340, 175);

            Label l1 = new Label(); l1.Text = "Create a 6-digit PIN:"; l1.Left = 25; l1.Top = 20; l1.Width = 280;
            this.Controls.Add(l1);
            first = PinUi.MakePinBox(60, 45); this.Controls.Add(first);

            Label l2 = new Label(); l2.Text = "Confirm PIN:"; l2.Left = 25; l2.Top = 90; l2.Width = 280;
            this.Controls.Add(l2);
            second = PinUi.MakePinBox(60, 112); this.Controls.Add(second);

            Button ok = new Button(); ok.Text = "OK"; ok.DialogResult = DialogResult.OK; ok.Width = 90; ok.Left = 75; ok.Top = 145;
            ok.Click += delegate(object s, EventArgs e)
            {
                if (!Config.IsPinValid(first.Text)) { MessageBox.Show("PIN must be exactly 6 digits.", "ScreenGuard"); this.DialogResult = DialogResult.None; return; }
                if (first.Text != second.Text) { MessageBox.Show("PINs do not match.", "ScreenGuard"); this.DialogResult = DialogResult.None; return; }
                Pin = first.Text;
            };
            this.Controls.Add(ok);

            Button cancel = new Button(); cancel.Text = "Cancel"; cancel.DialogResult = DialogResult.Cancel; cancel.Width = 90; cancel.Left = 180; cancel.Top = 145;
            this.Controls.Add(cancel);
            this.AcceptButton = ok;
            this.CancelButton = cancel;
        }
    }

    internal sealed class PinPromptForm : Form
    {
        private readonly TextBox box;

        public string Pin { get; private set; }

        public PinPromptForm(string prompt)
        {
            this.Text = "ScreenGuard";
            this.FormBorderStyle = FormBorderStyle.FixedDialog;
            this.StartPosition = FormStartPosition.CenterScreen;
            this.MaximizeBox = false;
            this.MinimizeBox = false;
            this.ClientSize = new Size(340, 150);

            Label label = new Label(); label.Text = prompt; label.Left = 25; label.Top = 20; label.Width = 290;
            this.Controls.Add(label);
            box = PinUi.MakePinBox(60, 50); this.Controls.Add(box);

            Button ok = new Button(); ok.Text = "OK"; ok.DialogResult = DialogResult.OK; ok.Width = 90; ok.Left = 75; ok.Top = 100;
            ok.Click += delegate(object s, EventArgs e) { Pin = box.Text; };
            this.Controls.Add(ok);
            Button cancel = new Button(); cancel.Text = "Cancel"; cancel.DialogResult = DialogResult.Cancel; cancel.Width = 90; cancel.Left = 180; cancel.Top = 100;
            this.Controls.Add(cancel);
            this.AcceptButton = ok;
            this.CancelButton = cancel;
        }
    }

    internal sealed class ChangePinForm : Form
    {
        private readonly Config cfg;
        private readonly TextBox current;
        private readonly TextBox next;
        private readonly TextBox confirm;

        public string NewPin { get; private set; }

        public ChangePinForm(Config config)
        {
            cfg = config;
            this.Text = "ScreenGuard - change PIN";
            this.FormBorderStyle = FormBorderStyle.FixedDialog;
            this.StartPosition = FormStartPosition.CenterScreen;
            this.MaximizeBox = false;
            this.MinimizeBox = false;
            this.ClientSize = new Size(340, 210);

            Label l0 = new Label(); l0.Text = "Current PIN:"; l0.Left = 25; l0.Top = 15; l0.Width = 280;
            this.Controls.Add(l0);
            current = PinUi.MakePinBox(60, 35); this.Controls.Add(current);

            Label l1 = new Label(); l1.Text = "New PIN (6 digits):"; l1.Left = 25; l1.Top = 75; l1.Width = 280;
            this.Controls.Add(l1);
            next = PinUi.MakePinBox(60, 95); this.Controls.Add(next);

            Label l2 = new Label(); l2.Text = "Confirm new PIN:"; l2.Left = 25; l2.Top = 135; l2.Width = 280;
            this.Controls.Add(l2);
            confirm = PinUi.MakePinBox(60, 155); this.Controls.Add(confirm);

            Button ok = new Button(); ok.Text = "Change"; ok.Width = 90; ok.Left = 75; ok.Top = 185;
            ok.Click += delegate(object s, EventArgs e)
            {
                if (!cfg.VerifyPin(current.Text)) { MessageBox.Show("Current PIN is incorrect.", "ScreenGuard"); this.DialogResult = DialogResult.None; return; }
                if (!Config.IsPinValid(next.Text)) { MessageBox.Show("New PIN must be exactly 6 digits.", "ScreenGuard"); this.DialogResult = DialogResult.None; return; }
                if (next.Text != confirm.Text) { MessageBox.Show("New PINs do not match.", "ScreenGuard"); this.DialogResult = DialogResult.None; return; }
                NewPin = next.Text;
                this.DialogResult = DialogResult.OK;
            };
            this.Controls.Add(ok);

            Button cancel = new Button(); cancel.Text = "Cancel"; cancel.DialogResult = DialogResult.Cancel; cancel.Width = 90; cancel.Left = 180; cancel.Top = 185;
            this.Controls.Add(cancel);
            this.CancelButton = cancel;
        }
    }

    internal sealed class SettingsForm : Form
    {
        private readonly Config cfg;
        private readonly NumericUpDown idle;
        private readonly TrackBar blur;
        private readonly CheckBox startWithWindows;
        private readonly TextBox lockTitle;

        public SettingsForm(Config config)
        {
            cfg = config;
            this.Text = "ScreenGuard - settings";
            this.FormBorderStyle = FormBorderStyle.FixedDialog;
            this.StartPosition = FormStartPosition.CenterScreen;
            this.MaximizeBox = false;
            this.MinimizeBox = false;
            this.ClientSize = new Size(350, 300);

            Label l1 = new Label(); l1.Text = "Lock after inactivity (minutes):"; l1.Left = 25; l1.Top = 20; l1.Width = 300;
            this.Controls.Add(l1);
            idle = new NumericUpDown(); idle.Minimum = 1; idle.Maximum = 120; idle.Value = cfg.IdleMinutes; idle.Left = 25; idle.Top = 45; idle.Width = 120;
            this.Controls.Add(idle);

            Label lt = new Label(); lt.Text = "Lock screen title:"; lt.Left = 25; lt.Top = 85; lt.Width = 300;
            this.Controls.Add(lt);
            lockTitle = new TextBox(); lockTitle.MaxLength = Config.MaxLockTitleLength; lockTitle.Text = Config.CleanLockTitle(cfg.LockTitle); lockTitle.Left = 25; lockTitle.Top = 108; lockTitle.Width = 290;
            this.Controls.Add(lockTitle);

            Label l2 = new Label(); l2.Text = "Blur strength: " + cfg.BlurRadius.ToString(); l2.Left = 25; l2.Top = 145; l2.Width = 300;
            l2.Name = "blurLabel";
            this.Controls.Add(l2);
            blur = new TrackBar(); blur.Minimum = 2; blur.Maximum = 12; blur.Value = cfg.BlurRadius; blur.Left = 25; blur.Top = 170; blur.Width = 290;
            blur.ValueChanged += delegate(object s, EventArgs e) { l2.Text = "Blur strength: " + blur.Value.ToString(); };
            this.Controls.Add(blur);

            startWithWindows = new CheckBox(); startWithWindows.Text = "Start with Windows"; startWithWindows.Checked = cfg.StartWithWindows; startWithWindows.Left = 25; startWithWindows.Top = 215; startWithWindows.Width = 280;
            this.Controls.Add(startWithWindows);

            Button ok = new Button(); ok.Text = "Save"; ok.Width = 90; ok.Left = 75; ok.Top = 255;
            ok.Click += delegate(object s, EventArgs e)
            {
                cfg.IdleMinutes = (int)idle.Value;
                cfg.BlurRadius = blur.Value;
                cfg.StartWithWindows = startWithWindows.Checked;
                cfg.LockTitle = Config.CleanLockTitle(lockTitle.Text);
                LockForm.SetBlurFactor(cfg.BlurRadius);
                this.DialogResult = DialogResult.OK;
            };
            this.Controls.Add(ok);

            Button cancel = new Button(); cancel.Text = "Cancel"; cancel.DialogResult = DialogResult.Cancel; cancel.Width = 90; cancel.Left = 180; cancel.Top = 255;
            this.Controls.Add(cancel);
            this.CancelButton = cancel;
        }
    }

    internal static class Program
    {
        [STAThread]
        private static void Main()
        {
            bool createdNew;
            using (System.Threading.Mutex singleInstance = new System.Threading.Mutex(true, @"Local\ScreenGuard_SingleInstance", out createdNew))
            {
                if (!createdNew)
                {
                    MessageBox.Show("ScreenGuard is already running. Look for its icon in the system tray.",
                        "ScreenGuard", MessageBoxButtons.OK, MessageBoxIcon.Information);
                    return;
                }

                Application.EnableVisualStyles();
                Application.SetCompatibleTextRenderingDefault(false);

                Config cfg = Config.Load();
                LockForm.SetBlurFactor(cfg.BlurRadius);

                if (!cfg.HasPin)
                {
                    using (SetupForm setup = new SetupForm())
                    {
                        if (setup.ShowDialog() != DialogResult.OK) return;
                        cfg.SetPin(setup.Pin);
                        cfg.Save();
                    }
                }

                Application.Run(new TrayApp(cfg));
                singleInstance.ReleaseMutex();
            }
        }
    }
}
