using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;
using System.Windows.Forms;

namespace LowVramLauncher
{
    static class Program
    {
        [STAThread]
        static void Main()
        {
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            Application.Run(new LauncherForm());
        }
    }

    public class LauncherForm : Form
    {
        private readonly string baseDir;
        private readonly string binDir;
        private readonly string dataDir;
        private readonly string settingsIniPath;
        private readonly string menuIniPath;
        private readonly string controlsIniPath;
        private readonly string optionsIniPath;
        private readonly string playLogPath;
        private readonly string gameDirFile;
        private readonly string trainerPathFile;

        // Vice Carbon + Neon Cyan/Magenta/Gold palette
        private readonly Color BgDark = Color.FromArgb(9, 13, 22);
        private readonly Color PanelBg = Color.FromArgb(16, 23, 38);
        private readonly Color CardBg = Color.FromArgb(24, 34, 56);
        private readonly Color CardBorder = Color.FromArgb(42, 58, 90);
        private readonly Color AccentCyan = Color.FromArgb(0, 229, 255);
        private readonly Color AccentMagenta = Color.FromArgb(255, 62, 157);
        private readonly Color AccentGold = Color.FromArgb(255, 209, 102);
        private readonly Color AccentGreen = Color.FromArgb(46, 213, 115);
        private readonly Color TextWhite = Color.FromArgb(245, 248, 252);
        private readonly Color TextDim = Color.FromArgb(148, 165, 192);

        // Tab buttons & containers
        private PremiumButton tabBtnMain, tabBtnGfx, tabBtnPaths;
        private Panel tabPageMain, tabPageGfx, tabPagePaths;

        // Mode & Graphics controls
        private PremiumSelect cbMode, cbResolution, cbUpscaler, cbScale, cbSharp, cbFg, cbFgGen;
        private PremiumSelect cbGi, cbShadows, cbLighting, cbReflect, cbVolum, cbWater, cbTexDetail;
        private PremiumSelect cbTaa, cbAsync, cbFpsCap, cbStreamBudget, cbCardBudget;
        private PremiumSelect cbDisplayMode, cbPrompts, cbControlsMode, cbLang;
        private CheckBox chkKbDriving, chkInvertY, chkSkipIntro, chkSeriesS, chkPanelShown, chkRtDyn, chkRtHost, chkGovernor;

        // Portable Paths controls
        private TextBox txtGameDir, txtTrainerPath;
        private Label lblCheckLarp, lblCheckGame, lblCheckTrainer, lblCheckCache;

        // Telemetry labels & progress bars
        private Label lblFps, lblFrametime, lblGpuBusy, lblBottleneck, lblVram, lblRam, lblRtState, lblGpuUpload, lblStatus;
        private NeonBar barGpu, barVram, barRam, barLaunch;
        private bool _isLoading = false;
        private Timer refreshTimer, launchAnimTimer;
        private int launchAnimStep = 0;
        private PremiumButton btnLaunch, btnSaveOnly, btnTrainer;

        class PremiumButton : Control
        {
            public Color Bg1 { get; set; }
            public Color Bg2 { get; set; }
            public Color BorderCol { get; set; }
            public Color HoverBorder { get; set; }
            public int Radius { get; set; }
            public bool IsActive { get; set; }
            private bool _hover = false;
            private bool _down = false;

            public PremiumButton()
            {
                SetStyle(ControlStyles.AllPaintingInWmPaint | ControlStyles.UserPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);
                Cursor = Cursors.Hand;
                Radius = 8;
                Bg1 = Color.FromArgb(24, 34, 56);
                Bg2 = Color.FromArgb(18, 26, 44);
                BorderCol = Color.FromArgb(46, 64, 98);
                HoverBorder = Color.FromArgb(0, 229, 255);
                ForeColor = Color.White;
                Font = new Font("Segoe UI", 9.2f, FontStyle.Bold);
            }

            protected override void OnMouseEnter(EventArgs e) { _hover = true; Invalidate(); base.OnMouseEnter(e); }
            protected override void OnMouseLeave(EventArgs e) { _hover = false; _down = false; Invalidate(); base.OnMouseLeave(e); }
            protected override void OnMouseDown(MouseEventArgs e) { _down = true; Invalidate(); base.OnMouseDown(e); }
            protected override void OnMouseUp(MouseEventArgs e) { _down = false; Invalidate(); base.OnMouseUp(e); }

            protected override void OnPaint(PaintEventArgs e)
            {
                var g = e.Graphics;
                g.SmoothingMode = SmoothingMode.AntiAlias;
                var rc = new Rectangle(0, 0, Width - 1, Height - 1);
                using (var path = RoundRect(rc, Radius))
                {
                    Color c1 = _down ? ControlPaint.Dark(Bg1, 0.1f) : (_hover ? ControlPaint.Light(Bg1, 0.08f) : Bg1);
                    Color c2 = _down ? ControlPaint.Dark(Bg2, 0.1f) : (_hover ? ControlPaint.Light(Bg2, 0.08f) : Bg2);
                    using (var br = new LinearGradientBrush(rc, c1, c2, 15f))
                        g.FillPath(br, path);
                    using (var pen = new Pen(IsActive || _hover ? HoverBorder : BorderCol, IsActive ? 1.5f : 1f))
                        g.DrawPath(pen, path);
                }
                TextRenderer.DrawText(g, Text, Font, rc, ForeColor,
                    TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.EndEllipsis);
            }

            private static GraphicsPath RoundRect(Rectangle r, int rad)
            {
                var p = new GraphicsPath();
                int d = rad * 2;
                p.AddArc(r.X, r.Y, d, d, 180, 90);
                p.AddArc(r.Right - d, r.Y, d, d, 270, 90);
                p.AddArc(r.Right - d, r.Bottom - d, d, d, 0, 90);
                p.AddArc(r.X, r.Bottom - d, d, d, 90, 90);
                p.CloseFigure();
                return p;
            }
        }

        class NeonBar : Control
        {
            public float ValueRatio { get; set; }
            public Color BarColor1 { get; set; }
            public Color BarColor2 { get; set; }
            public Color TrackColor { get; set; }
            public NeonBar()
            {
                SetStyle(ControlStyles.AllPaintingInWmPaint | ControlStyles.UserPaint | ControlStyles.OptimizedDoubleBuffer, true);
                Height = 6;
                BarColor1 = Color.FromArgb(0, 229, 255);
                BarColor2 = Color.FromArgb(255, 62, 157);
                TrackColor = Color.FromArgb(14, 20, 34);
            }
            protected override void OnPaint(PaintEventArgs e)
            {
                var g = e.Graphics;
                g.SmoothingMode = SmoothingMode.AntiAlias;
                var rc = ClientRectangle;
                using (var tr = new SolidBrush(TrackColor))
                    g.FillRectangle(tr, rc);
                float r = Math.Max(0f, Math.Min(1f, ValueRatio));
                int w = (int)(rc.Width * r);
                if (w > 1)
                {
                    using (var br = new LinearGradientBrush(new Rectangle(0, 0, Math.Max(2, w), rc.Height), BarColor1, BarColor2, 0f))
                        g.FillRectangle(br, 0, 0, w, rc.Height);
                }
            }
        }

        class PremiumSelect : Control
        {
            public class ItemList : List<object>
            {
                public void AddRange(string[] arr) { foreach (var s in arr) Add(s); }
            }
            public ItemList Items { get; private set; }
            private int _selectedIndex = -1;
            private bool _hover = false;
            private bool _open = false;
            private ToolStripDropDown _drop;
            public event EventHandler SelectedIndexChanged;

            public int SelectedIndex
            {
                get { return _selectedIndex; }
                set
                {
                    if (value < -1 || value >= Items.Count) return;
                    if (_selectedIndex != value)
                    {
                        _selectedIndex = value;
                        Invalidate();
                        if (SelectedIndexChanged != null) SelectedIndexChanged(this, EventArgs.Empty);
                    }
                }
            }
            public object SelectedItem
            {
                get { return (_selectedIndex >= 0 && _selectedIndex < Items.Count) ? Items[_selectedIndex] : null; }
            }

            public PremiumSelect()
            {
                Items = new ItemList();
                SetStyle(ControlStyles.AllPaintingInWmPaint | ControlStyles.UserPaint | ControlStyles.OptimizedDoubleBuffer, true);
                Size = new Size(355, 28);
                Cursor = Cursors.Hand;
                Font = new Font("Segoe UI", 9.2f);
            }

            protected override void OnMouseEnter(EventArgs e) { _hover = true; Invalidate(); base.OnMouseEnter(e); }
            protected override void OnMouseLeave(EventArgs e) { _hover = false; Invalidate(); base.OnMouseLeave(e); }
            protected override void OnClick(EventArgs e) { OpenDropDown(); base.OnClick(e); }

            private void OpenDropDown()
            {
                if (Items.Count == 0) return;
                if (_drop != null && _drop.Visible) { _drop.Close(); return; }
                _open = true;
                Invalidate();

                var listPanel = new Panel
                {
                    BackColor = Color.FromArgb(16, 23, 38),
                    Width = Width,
                    AutoScroll = Items.Count > 10,
                    Height = Math.Min(Items.Count, 10) * 28 + 4
                };
                listPanel.Paint += (s, pe) =>
                {
                    using (var pen = new Pen(Color.FromArgb(0, 229, 255), 1))
                        pe.Graphics.DrawRectangle(pen, 0, 0, listPanel.Width - 1, listPanel.Height - 1);
                };

                for (int i = 0; i < Items.Count; i++)
                {
                    int idx = i;
                    string txt = Items[i].ToString();
                    bool isSel = (i == _selectedIndex);
                    var row = new Label
                    {
                        Text = "  " + txt,
                        Location = new Point(2, 2 + i * 28),
                        Size = new Size(listPanel.Width - (Items.Count > 10 ? 20 : 4), 26),
                        BackColor = isSel ? Color.FromArgb(28, 44, 74) : Color.FromArgb(16, 23, 38),
                        ForeColor = isSel ? Color.FromArgb(0, 229, 255) : Color.FromArgb(235, 242, 252),
                        Font = new Font("Segoe UI", 9f, isSel ? FontStyle.Bold : FontStyle.Regular),
                        TextAlign = ContentAlignment.MiddleLeft,
                        Cursor = Cursors.Hand
                    };
                    row.MouseEnter += (s, ev) => { row.BackColor = Color.FromArgb(34, 54, 90); row.ForeColor = Color.White; };
                    row.MouseLeave += (s, ev) => { row.BackColor = isSel ? Color.FromArgb(28, 44, 74) : Color.FromArgb(16, 23, 38); row.ForeColor = isSel ? Color.FromArgb(0, 229, 255) : Color.FromArgb(235, 242, 252); };
                    row.Click += (s, ev) =>
                    {
                        SelectedIndex = idx;
                        if (_drop != null) _drop.Close();
                    };
                    listPanel.Controls.Add(row);
                }

                var host = new ToolStripControlHost(listPanel) { Margin = Padding.Empty, Padding = Padding.Empty, AutoSize = false, Size = listPanel.Size };
                _drop = new ToolStripDropDown { Padding = Padding.Empty, Margin = Padding.Empty, BackColor = Color.FromArgb(16, 23, 38), DropShadowEnabled = true };
                _drop.Items.Add(host);
                _drop.Closed += (s, ev) => { _open = false; Invalidate(); };
                _drop.Show(this, 0, Height + 2);
            }

            protected override void OnPaint(PaintEventArgs e)
            {
                var g = e.Graphics;
                g.SmoothingMode = SmoothingMode.AntiAlias;
                var rc = new Rectangle(0, 0, Width - 1, Height - 1);
                using (var path = RoundRect(rc, 5))
                {
                    using (var bg = new SolidBrush(_hover || _open ? Color.FromArgb(24, 35, 58) : Color.FromArgb(18, 27, 46)))
                        g.FillPath(bg, path);
                    using (var pen = new Pen(_open ? Color.FromArgb(0, 229, 255) : (_hover ? Color.FromArgb(0, 195, 230) : Color.FromArgb(46, 64, 98)), 1))
                        g.DrawPath(pen, path);
                }
                string text = SelectedItem != null ? SelectedItem.ToString() : "";
                TextRenderer.DrawText(g, text, Font, new Rectangle(10, 0, Width - 34, Height),
                    Color.FromArgb(245, 248, 252), TextFormatFlags.VerticalCenter | TextFormatFlags.Left | TextFormatFlags.EndEllipsis);

                // Custom dark chevron arrow (no ugly white Windows button)
                int cx = Width - 18;
                int cy = Height / 2 - 2;
                using (var p = new Pen(_hover || _open ? Color.FromArgb(0, 229, 255) : Color.FromArgb(148, 165, 192), 1.8f))
                {
                    p.StartCap = LineCap.Round;
                    p.EndCap = LineCap.Round;
                    g.DrawLine(p, cx - 4, cy, cx, cy + 4);
                    g.DrawLine(p, cx, cy + 4, cx + 4, cy);
                }
            }

            private static GraphicsPath RoundRect(Rectangle r, int rad)
            {
                var p = new GraphicsPath();
                int d = rad * 2;
                p.AddArc(r.X, r.Y, d, d, 180, 90);
                p.AddArc(r.Right - d, r.Y, d, d, 270, 90);
                p.AddArc(r.Right - d, r.Bottom - d, d, d, 0, 90);
                p.AddArc(r.X, r.Bottom - d, d, d, 90, 90);
                p.CloseFigure();
                return p;
            }
        }

        class NeonToggle : CheckBox
        {
            public Color OnColor1 { get; set; }
            public Color OnColor2 { get; set; }
            public NeonToggle()
            {
                SetStyle(ControlStyles.AllPaintingInWmPaint | ControlStyles.UserPaint | ControlStyles.OptimizedDoubleBuffer, true);
                AutoSize = false;
                Height = 26;
                Width = 520;
                Cursor = Cursors.Hand;
                OnColor1 = Color.FromArgb(0, 229, 255);
                OnColor2 = Color.FromArgb(46, 213, 115);
            }
            protected override void OnPaint(PaintEventArgs e)
            {
                var g = e.Graphics;
                g.SmoothingMode = SmoothingMode.AntiAlias;
                g.Clear(Parent != null ? Parent.BackColor : Color.FromArgb(16, 23, 38));
                var pill = new Rectangle(2, 4, 38, 18);
                using (var path = RoundRect(pill, 9))
                {
                    if (Checked)
                    {
                        using (var br = new LinearGradientBrush(pill, OnColor1, OnColor2, 0f))
                            g.FillPath(br, path);
                    }
                    else
                    {
                        using (var br = new SolidBrush(Color.FromArgb(34, 46, 72)))
                            g.FillPath(br, path);
                        using (var pen = new Pen(Color.FromArgb(64, 84, 120), 1))
                            g.DrawPath(pen, path);
                    }
                }
                int knobX = Checked ? pill.Right - 16 : pill.X + 2;
                using (var kb = new SolidBrush(Color.White))
                    g.FillEllipse(kb, knobX, pill.Y + 2, 14, 14);
                TextRenderer.DrawText(g, Text, Font, new Rectangle(48, 0, Width - 50, Height),
                    Checked ? Color.FromArgb(245, 248, 252) : Color.FromArgb(160, 178, 206),
                    TextFormatFlags.VerticalCenter | TextFormatFlags.Left);
            }
            private static GraphicsPath RoundRect(Rectangle r, int rad)
            {
                var p = new GraphicsPath();
                int d = rad * 2;
                p.AddArc(r.X, r.Y, d, d, 180, 90);
                p.AddArc(r.Right - d, r.Y, d, d, 270, 90);
                p.AddArc(r.Right - d, r.Bottom - d, d, d, 0, 90);
                p.AddArc(r.X, r.Bottom - d, d, d, 90, 90);
                p.CloseFigure();
                return p;
            }
        }

        public LauncherForm()
        {
            baseDir = AppDomain.CurrentDomain.BaseDirectory.TrimEnd('\\');
            binDir = Path.Combine(baseDir, "bin");
            dataDir = Path.Combine(baseDir, "data", "7952987A");
            settingsIniPath = Path.Combine(dataDir, "settings.ini");
            menuIniPath = Path.Combine(dataDir, "menu.ini");
            controlsIniPath = Path.Combine(dataDir, "controls.ini");
            optionsIniPath = Path.Combine(baseDir, "options.ini");
            playLogPath = Path.Combine(baseDir, "logs", "play.log");
            gameDirFile = Path.Combine(baseDir, "game-dir.txt");
            trainerPathFile = Path.Combine(baseDir, "trainer-path.txt");

            Text = "VICE CORE  //  GTA VI Launcher";
            Size = new Size(1060, 720);
            MinimumSize = new Size(1000, 680);
            StartPosition = FormStartPosition.CenterScreen;
            BackColor = BgDark;
            ForeColor = TextWhite;
            Font = new Font("Segoe UI", 9.5f, FontStyle.Regular);
            DoubleBuffered = true;
            try
            {
                using (var s = System.Reflection.Assembly.GetExecutingAssembly().GetManifestResourceStream("LowVRAM_Launcher.ico"))
                    if (s != null) Icon = new Icon(s);
            }
            catch { }

            BuildUi();
            AutoDetectPaths();
            LoadCurrentSettings();
            CheckPortableHealth();
            RefreshTelemetry();

            refreshTimer = new Timer { Interval = 2000 };
            refreshTimer.Tick += (s, e) => RefreshTelemetry();
            refreshTimer.Start();
        }

        private void BuildUi()
        {
            // Custom Painted Gradient Header
            var header = new Panel { Dock = DockStyle.Top, Height = 82, BackColor = PanelBg };
            header.Paint += (s, e) =>
            {
                using (var br = new LinearGradientBrush(header.ClientRectangle,
                    Color.FromArgb(14, 22, 40), Color.FromArgb(26, 18, 46), 15f))
                {
                    e.Graphics.FillRectangle(br, header.ClientRectangle);
                }
                using (var accent = new LinearGradientBrush(new Rectangle(0, header.Height - 3, header.Width, 3),
                    AccentCyan, AccentMagenta, 0f))
                {
                    e.Graphics.FillRectangle(accent, 0, header.Height - 3, header.Width, 3);
                }
            };

            var lblTitle = new Label
            {
                Text = "VICE CORE  //  GTA VI LAUNCHER",
                Font = new Font("Segoe UI", 16f, FontStyle.Bold),
                ForeColor = AccentCyan,
                BackColor = Color.Transparent,
                AutoSize = true,
                Location = new Point(22, 12)
            };
            var lblSub = new Label
            {
                Text = "Motor DX12 GPU_UPLOAD · Perfiles 6 / 8 / 12 GB VRAM · Rutas Multi-PC · Telemetría",
                Font = new Font("Segoe UI", 9.2f),
                ForeColor = TextDim,
                BackColor = Color.Transparent,
                AutoSize = true,
                Location = new Point(24, 44)
            };
            header.Controls.Add(lblTitle);
            header.Controls.Add(lblSub);

            // Navigation Tabs inside Header right (clean, no clipping, rounded pills)
            tabBtnMain = MakeTabButton("Inicio & Modos", 568, 146, true);
            tabBtnGfx = MakeTabButton("Gráficos & Controles", 722, 168, false);
            tabBtnPaths = MakeTabButton("Rutas & Logs", 898, 134, false);
            tabBtnMain.Click += (s, e) => SwitchTab(0);
            tabBtnGfx.Click += (s, e) => SwitchTab(1);
            tabBtnPaths.Click += (s, e) => SwitchTab(2);
            header.Controls.AddRange(new Control[] { tabBtnMain, tabBtnGfx, tabBtnPaths });
            Controls.Add(header);

            // Bottom Footer Action Bar
            var footer = new Panel { Dock = DockStyle.Bottom, Height = 74, BackColor = PanelBg };
            footer.Paint += (s, e) =>
            {
                using (var p = new Pen(CardBorder, 1))
                    e.Graphics.DrawLine(p, 0, 0, footer.Width, 0);
            };
            barLaunch = new NeonBar { Location = new Point(0, 1), Size = new Size(1060, 4), ValueRatio = 0f, Visible = false };
            footer.Controls.Add(barLaunch);

            btnLaunch = new PremiumButton
            {
                Text = "INICIAR GTA VI",
                Location = new Point(20, 15),
                Size = new Size(235, 44),
                Bg1 = Color.FromArgb(16, 185, 129),
                Bg2 = Color.FromArgb(6, 182, 212),
                BorderCol = Color.FromArgb(52, 211, 153),
                HoverBorder = Color.White,
                ForeColor = Color.FromArgb(6, 12, 20),
                Font = new Font("Segoe UI", 10.5f, FontStyle.Bold)
            };
            btnLaunch.Click += (s, e) => SaveAndLaunch(true);

            btnSaveOnly = new PremiumButton
            {
                Text = "Guardar Config",
                Location = new Point(267, 15),
                Size = new Size(150, 44),
                Bg1 = Color.FromArgb(24, 38, 66),
                Bg2 = Color.FromArgb(16, 26, 46),
                BorderCol = AccentCyan,
                HoverBorder = Color.White,
                ForeColor = AccentCyan,
                Font = new Font("Segoe UI", 9.5f, FontStyle.Bold)
            };
            btnSaveOnly.Click += (s, e) => SaveAndLaunch(false);

            btnTrainer = new PremiumButton
            {
                Text = "ViceTrainer Mod Menu",
                Location = new Point(429, 15),
                Size = new Size(185, 44),
                Bg1 = Color.FromArgb(46, 22, 58),
                Bg2 = Color.FromArgb(24, 20, 44),
                BorderCol = AccentMagenta,
                HoverBorder = Color.White,
                ForeColor = Color.FromArgb(255, 148, 204),
                Font = new Font("Segoe UI", 9.5f, FontStyle.Bold)
            };
            btnTrainer.Click += (s, e) => LaunchTrainer();

            var btnFolder = new PremiumButton
            {
                Text = "Carpeta Juego",
                Location = new Point(626, 15),
                Size = new Size(140, 44),
                Bg1 = Color.FromArgb(24, 34, 56),
                Bg2 = Color.FromArgb(16, 23, 38),
                BorderCol = CardBorder,
                HoverBorder = AccentCyan,
                ForeColor = TextWhite,
                Font = new Font("Segoe UI", 9.2f, FontStyle.Bold)
            };
            btnFolder.Click += (s, e) => { if (Directory.Exists(baseDir)) Process.Start("explorer.exe", baseDir); };

            lblStatus = new Label
            {
                Text = "Listo para iniciar.",
                ForeColor = AccentGold,
                Font = new Font("Segoe UI", 9.5f, FontStyle.Bold),
                AutoSize = false,
                Size = new Size(210, 40),
                Location = new Point(825, 14),
                TextAlign = ContentAlignment.MiddleRight
            };
            footer.Controls.AddRange(new Control[] { btnLaunch, btnSaveOnly, btnTrainer, btnFolder, lblStatus });
            Controls.Add(footer);

            // Body Split: Left (Pages) + Right (Live Telemetry)
            var body = new TableLayoutPanel
            {
                Dock = DockStyle.Fill,
                ColumnCount = 2,
                RowCount = 1,
                Padding = new Padding(14),
                BackColor = BgDark
            };
            body.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 64f));
            body.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 36f));

            var leftHost = new Panel { Dock = DockStyle.Fill, BackColor = PanelBg, Margin = new Padding(0, 0, 12, 0) };
            tabPageMain = new Panel { Dock = DockStyle.Fill, BackColor = PanelBg, Padding = new Padding(16), AutoScroll = true };
            tabPageGfx = new Panel { Dock = DockStyle.Fill, BackColor = PanelBg, Padding = new Padding(16), AutoScroll = true, Visible = false };
            tabPagePaths = new Panel { Dock = DockStyle.Fill, BackColor = PanelBg, Padding = new Padding(16), AutoScroll = true, Visible = false };

            BuildMainPage(tabPageMain);
            BuildGraphicsPage(tabPageGfx);
            BuildPathsPage(tabPagePaths);

            leftHost.Controls.AddRange(new Control[] { tabPageMain, tabPageGfx, tabPagePaths });
            body.Controls.Add(leftHost, 0, 0);

            var rightPanel = new Panel { Dock = DockStyle.Fill, BackColor = PanelBg, Padding = new Padding(14) };
            BuildTelemetryColumn(rightPanel);
            body.Controls.Add(rightPanel, 1, 0);

            Controls.Add(body);
            body.BringToFront();
        }

        private void BuildMainPage(Panel p)
        {
            int y = 12;
            AddSectionHeader(p, "PERFIL DE RENDIMIENTO (GPU / VRAM)", AccentGold, ref y);

            cbMode = AddRowCombo(p, "Modo Principal:", ref y, new[]
            {
                "8g — 8 GB VRAM (FSR 0.67 @ 1664x936 · Alto FPS estable)",
                "6g — 6 GB VRAM (FSR 0.67 @ 1280x720 · Meta 30+ FPS)",
                "high — 12 GB VRAM (1920x1080 · Calidad/FPS)",
                "custom — Personalizado"
            });
            cbMode.SelectedIndexChanged += (s, e) => { if (!_isLoading) ApplyModePresetToUi(); };

            y += 6;
            AddSectionHeader(p, "PANTALLA, FPS Y SISTEMA", AccentCyan, ref y);
            cbResolution = AddRowCombo(p, "Resolución Salida:", ref y, new[] { "1664x936 (~1580p Opt)", "1920x1080 (Full HD)", "1280x720 (HD 6GB)", "2560x1440 (2K)", "3440x1440 (Ultrawide)" });
            cbDisplayMode = AddRowCombo(p, "Modo de Ventana:", ref y, new[] { "borderless (Sin bordes)", "windowed (Ventana)" });
            cbFpsCap = AddRowCombo(p, "Límite FPS:", ref y, new[] { "60", "30", "40", "120", "240" });
            cbStreamBudget = AddRowCombo(p, "Stream Budget (MB):", ref y, new[] { "3072 (8GB Estable)", "2400 (6GB Estable)", "3584 (12GB)", "3900", "4000" });
            cbCardBudget = AddRowCombo(p, "Límite VRAM (MB):", ref y, new[] { "8192 (8 GB · Recomendado 8GB)", "7168 (7 GB)", "5120 (5 GB · 6GB)", "10240 (10 GB · 12GB+)", "auto (Sin tope)" });
            cbLang = AddRowCombo(p, "Idioma Menú F10:", ref y, new[] { "es", "en" });

            y += 6;
            AddSectionHeader(p, "OPCIONES RÁPIDAS", AccentCyan, ref y);
            chkSkipIntro = AddCheck(p, "Saltar video de intro (-skipToIIS)", true, ref y);
            chkSeriesS = AddCheck(p, "Perfil Xbox Series S (Solo para 6 GB VRAM)", false, ref y);
            chkPanelShown = AddCheck(p, "Mostrar overlay F9 al iniciar (FPS / VRAM / RAM)", true, ref y);
            chkRtHost = AddCheck(p, "Ray Tracing Host activo (Requerido para iluminación normal)", true, ref y);
            chkGovernor = AddCheck(p, "Auto-Optimización Dinámica (Governor FPS/VRAM)", true, ref y);
            var btnOptimal = MakeButton("⚡ Aplicar Preset Óptimo", CardBg, AccentGold, 220, 34);
            btnOptimal.Location = new Point(22, y + 6);
            btnOptimal.Click += (s, e) => { ApplyModePresetToUi(); SaveAndLaunch(false); lblStatus.Text = "Preset óptimo aplicado!"; };
            p.Controls.Add(btnOptimal);
            y += 46;
        }

        private void BuildGraphicsPage(Panel p)
        {
            int y = 12;
            AddSectionHeader(p, "ESCALADO Y FRAME GENERATION", AccentGold, ref y);
            cbUpscaler = AddRowCombo(p, "Escalador:", ref y, new[] { "fsr (AMD FSR 3.1 Recomendado)", "dlss (NVIDIA DLSS)", "ditto (DittoSR)", "off (Nativo Sin Escalador)" });
            cbScale = AddRowCombo(p, "Escala Interna:", ref y, new[] { "0.6667 (Calidad +FPS)", "0.58 (Balanceado +FPS)", "0.79 (Alta Nitidez)", "0.50 (Rendimiento)", "1.00 (100% Nativo)" });
            cbSharp = AddRowCombo(p, "Nitidez Escalador:", ref y, new[] { "0.3", "0.5", "0.7", "0.2", "0.0" });
            cbFg = AddRowCombo(p, "Frame Generation:", ref y, new[] { "off (FPS reales sin FG)", "2x (Duplicar FPS)", "3x (MVFG)", "4x (MVFG)" });
            cbFgGen = AddRowCombo(p, "Generador FG:", ref y, new[] { "fsr (AMD FSR 3.1)", "dlss (NVIDIA)", "mvfg (Universal)", "ditto" });

            y += 6;
            AddSectionHeader(p, "CALIDAD GRÁFICA REAL (settings.ini)", AccentCyan, ref y);
            cbTexDetail = AddRowCombo(p, "Detalle Texturas:", ref y, new[] { "full (Nítido completo)", "1 level down (-VRAM)", "2 levels down (Mín VRAM)" });
            cbTaa = AddRowCombo(p, "TAA (Cabello/Bordes):", ref y, new[] { "2 (Suave, elimina punteado)", "1", "0 (Desactivado)" });
            cbGi = AddRowCombo(p, "Iluminación Global (GI):", ref y, new[] { "low (+FPS)", "medium (Equilibrado)", "high" });
            cbShadows = AddRowCombo(p, "Sombras del Sol:", ref y, new[] { "medium (Sin artefactos)", "low (+FPS)", "high" });
            cbLighting = AddRowCombo(p, "Luces / Sombras Loc.:", ref y, new[] { "low (+FPS)", "medium", "high" });
            cbReflect = AddRowCombo(p, "Reflejos:", ref y, new[] { "low (+FPS)", "medium", "high" });
            cbVolum = AddRowCombo(p, "Volumetría / Niebla:", ref y, new[] { "low (+FPS)", "medium", "high" });
            cbWater = AddRowCombo(p, "Calidad del Agua:", ref y, new[] { "low (+FPS)", "medium", "high" });
            cbAsync = AddRowCombo(p, "Async Compute GPU:", ref y, new[] { "on", "off" });
            chkRtDyn = AddCheck(p, "Sombras Dinámicas RT (Evita sombras pegadas)", true, ref y);

            y += 6;
            AddSectionHeader(p, "CONTROLES Y TECLADO", AccentCyan, ref y);
            cbControlsMode = AddRowCombo(p, "Modo de Entrada:", ref y, new[] { "auto (Mando + Teclado)", "mnk (Solo Teclado/Ratón)", "pad (Solo Mando)" });
            cbPrompts = AddRowCombo(p, "Iconos de Botones:", ref y, new[] { "auto (Detecta en vivo)", "xbox", "playstation", "keys (Teclado)" });
            chkKbDriving = AddCheck(p, "Conducción con Teclado y Ratón (WASD + Ratón)", true, ref y);
            chkInvertY = AddCheck(p, "Invertir Eje Y del Ratón", false, ref y);
        }

        private void BuildPathsPage(Panel p)
        {
            int y = 12;
            AddSectionHeader(p, "CONFIGURACIÓN PORTABLE (OTRAS COMPUTADORAS)", AccentGold, ref y);

            var lblInfo = new Label
            {
                Text = "Si copias esta carpeta a otra PC, selecciona aquí dónde está GTA VI y el Mod Menu:",
                ForeColor = TextDim,
                Location = new Point(14, y),
                Size = new Size(560, 22)
            };
            p.Controls.Add(lblInfo);
            y += 28;

            // Game Dir picker
            p.Controls.Add(new Label { Text = "Carpeta del Juego (game_scarlett_master.exe):", ForeColor = TextWhite, Location = new Point(14, y), AutoSize = true });
            y += 22;
            txtGameDir = AddStyledTextBox(p, 14, y, 430);
            var btnBrowseGame = MakeButton("📁 Buscar...", AccentCyan, Color.Black, 110, 28);
            btnBrowseGame.Location = new Point(452, y);
            btnBrowseGame.Click += (s, e) => BrowseGameFolder();
            p.Controls.Add(btnBrowseGame);
            y += 38;

            // Trainer path picker
            p.Controls.Add(new Label { Text = "Ejecutable del Mod Menu (ViceTrainer.exe):", ForeColor = TextWhite, Location = new Point(14, y), AutoSize = true });
            y += 22;
            txtTrainerPath = AddStyledTextBox(p, 14, y, 430);
            var btnBrowseTrainer = MakeButton("📁 Buscar...", AccentGold, Color.Black, 110, 28);
            btnBrowseTrainer.Location = new Point(452, y);
            btnBrowseTrainer.Click += (s, e) => BrowseTrainerExe();
            p.Controls.Add(btnBrowseTrainer);
            y += 38;

            var btnAuto = MakeButton("🔍 Auto-Detectar Rutas en esta PC", CardBg, AccentCyan, 270, 34);
            btnAuto.Location = new Point(14, y);
            btnAuto.Click += (s, e) => { AutoDetectPaths(true); CheckPortableHealth(); };
            p.Controls.Add(btnAuto);
            y += 48;

            AddSectionHeader(p, "DIAGNÓSTICO DE ARCHIVOS PORTABLES", AccentCyan, ref y);
            lblCheckLarp = AddHealthLabel(p, ref y);
            lblCheckGame = AddHealthLabel(p, ref y);
            lblCheckTrainer = AddHealthLabel(p, ref y);
            lblCheckCache = AddHealthLabel(p, ref y);

            y += 10;
            var btnOpenLog = MakeButton("📄 Abrir play.log", CardBg, TextWhite, 165, 34);
            btnOpenLog.Location = new Point(14, y);
            btnOpenLog.Click += (s, e) => { if (File.Exists(playLogPath)) Process.Start("notepad.exe", playLogPath); };

            var btnOpenIni = MakeButton("⚙ Abrir settings.ini", CardBg, TextWhite, 165, 34);
            btnOpenIni.Location = new Point(190, y);
            btnOpenIni.Click += (s, e) => { if (File.Exists(settingsIniPath)) Process.Start("notepad.exe", settingsIniPath); };
            p.Controls.AddRange(new Control[] { btnOpenLog, btnOpenIni });
        }

        private void BuildTelemetryColumn(Panel p)
        {
            int y = 10;
            var sec = new Label { Text = "TELEMETRÍA EN VIVO (play.log)", Font = new Font("Segoe UI", 10.5f, FontStyle.Bold), ForeColor = AccentGold, Location = new Point(12, y), AutoSize = true };
            p.Controls.Add(sec);
            y += 32;

            NeonBar unusedBar;
            lblFps = AddTelemetryCard(p, "FPS ACTUAL / PROMEDIO", "-- fps", AccentGreen, ref y, out unusedBar);
            lblFrametime = AddTelemetryCard(p, "FRAMETIME / CPU PREP", "-- ms  |  -- ms", AccentCyan, ref y, out unusedBar);
            lblGpuBusy = AddTelemetryCard(p, "USO DE GPU / DRAWS", "-- %  |  -- draws", TextWhite, ref y, out barGpu, AccentGreen, AccentMagenta);
            lblBottleneck = AddTelemetryCard(p, "CUELLO DE BOTELLA", "Esperando sesión...", AccentGold, ref y, out unusedBar);
            lblVram = AddTelemetryCard(p, "VRAM EN USO", "-- MB", AccentCyan, ref y, out barVram, AccentCyan, AccentMagenta);
            lblRam = AddTelemetryCard(p, "RAM DEL PROCESO", "-- MB", TextWhite, ref y, out barRam, AccentCyan, AccentGold);
            lblRtState = AddTelemetryCard(p, "RAY TRACING & PERFIL", "--", AccentGold, ref y, out unusedBar);
            lblGpuUpload = AddTelemetryCard(p, "MOTOR DE SUBIDA", "--", AccentGreen, ref y, out unusedBar);

            var btnRefresh = MakeButton("↻  Actualizar Telemetría", CardBg, AccentCyan, 320, 34);
            btnRefresh.Location = new Point(12, y + 6);
            btnRefresh.Click += (s, e) => RefreshTelemetry();
            p.Controls.Add(btnRefresh);
        }

        private void SwitchTab(int idx)
        {
            tabPageMain.Visible = idx == 0;
            tabPageGfx.Visible = idx == 1;
            tabPagePaths.Visible = idx == 2;

            StyleTabButton(tabBtnMain, idx == 0);
            StyleTabButton(tabBtnGfx, idx == 1);
            StyleTabButton(tabBtnPaths, idx == 2);
        }

        private PremiumButton MakeTabButton(string text, int x, int w, bool active)
        {
            var b = new PremiumButton
            {
                Text = text,
                Location = new Point(x, 22),
                Size = new Size(w, 36),
                Radius = 8,
                Font = new Font("Segoe UI", 9f, FontStyle.Bold)
            };
            StyleTabButton(b, active);
            return b;
        }

        private void StyleTabButton(PremiumButton b, bool active)
        {
            b.IsActive = active;
            b.Bg1 = active ? Color.FromArgb(28, 44, 74) : Color.FromArgb(14, 20, 34);
            b.Bg2 = active ? Color.FromArgb(18, 28, 50) : Color.FromArgb(10, 15, 26);
            b.ForeColor = active ? AccentCyan : TextDim;
            b.BorderCol = active ? AccentCyan : CardBorder;
            b.Invalidate();
        }

        private void AddSectionHeader(Panel p, string title, Color c, ref int y)
        {
            var lbl = new Label { Text = title, Font = new Font("Segoe UI", 9.8f, FontStyle.Bold), ForeColor = c, Location = new Point(14, y), AutoSize = true };
            p.Controls.Add(lbl);
            y += 26;
        }

        private TextBox AddStyledTextBox(Panel p, int x, int y, int w)
        {
            var wrap = new Panel { Location = new Point(x, y), Size = new Size(w, 28), BackColor = Color.FromArgb(20, 29, 48), Padding = new Padding(8, 5, 8, 4) };
            bool focused = false;
            wrap.Paint += (s, e) =>
            {
                using (var pen = new Pen(focused ? AccentCyan : CardBorder, 1))
                    e.Graphics.DrawRectangle(pen, 0, 0, wrap.Width - 1, wrap.Height - 1);
            };
            var tb = new TextBox
            {
                Dock = DockStyle.Fill,
                BackColor = Color.FromArgb(20, 29, 48),
                ForeColor = TextWhite,
                BorderStyle = BorderStyle.None,
                Font = new Font("Segoe UI", 9.2f)
            };
            tb.GotFocus += (s, e) => { focused = true; wrap.Invalidate(); };
            tb.LostFocus += (s, e) => { focused = false; wrap.Invalidate(); };
            wrap.Controls.Add(tb);
            p.Controls.Add(wrap);
            return tb;
        }

        private PremiumSelect AddRowCombo(Panel p, string label, ref int y, string[] items)
        {
            var lbl = new Label { Text = label, ForeColor = TextDim, Location = new Point(16, y + 5), Size = new Size(185, 22) };
            var cb = new PremiumSelect { Location = new Point(208, y), Size = new Size(355, 28) };
            cb.Items.AddRange(items);
            cb.SelectedIndex = 0;
            p.Controls.Add(lbl);
            p.Controls.Add(cb);
            y += 33;
            return cb;
        }

        private CheckBox AddCheck(Panel p, string text, bool checkedVal, ref int y)
        {
            var chk = new NeonToggle { Text = text, Location = new Point(16, y), Checked = checkedVal };
            p.Controls.Add(chk);
            y += 28;
            return chk;
        }

        private Label AddHealthLabel(Panel p, ref int y)
        {
            var l = new Label { Text = "...", ForeColor = TextDim, Location = new Point(16, y), Size = new Size(550, 22) };
            p.Controls.Add(l);
            y += 24;
            return l;
        }

        private Label AddTelemetryCard(Panel p, string title, string initialVal, Color valColor, ref int y, out NeonBar bar, Color? barC1 = null, Color? barC2 = null)
        {
            bool hasBar = barC1.HasValue;
            int h = hasBar ? 58 : 50;
            var card = new Panel { Location = new Point(12, y), Size = new Size(320, h), BackColor = CardBg };
            card.Paint += (s, e) =>
            {
                using (var pen = new Pen(CardBorder, 1))
                    e.Graphics.DrawRectangle(pen, 0, 0, card.Width - 1, card.Height - 1);
                using (var top = new SolidBrush(Color.FromArgb(60, valColor)))
                    e.Graphics.FillRectangle(top, 1, 1, 3, card.Height - 2);
            };
            var t = new Label { Text = title, Font = new Font("Segoe UI", 7.6f, FontStyle.Bold), ForeColor = TextDim, Location = new Point(12, 5), AutoSize = true };
            var v = new Label { Text = initialVal, Font = new Font("Segoe UI", 10.5f, FontStyle.Bold), ForeColor = valColor, Location = new Point(12, 22), Size = new Size(298, 22) };
            card.Controls.Add(t);
            card.Controls.Add(v);
            if (hasBar)
            {
                bar = new NeonBar { Location = new Point(12, h - 10), Size = new Size(296, 5), BarColor1 = barC1.Value, BarColor2 = barC2.Value, ValueRatio = 0f };
                card.Controls.Add(bar);
            }
            else
            {
                bar = null;
            }
            p.Controls.Add(card);
            y += h + 5;
            return v;
        }

        private PremiumButton MakeButton(string text, Color bg, Color fg, int w, int h)
        {
            return new PremiumButton
            {
                Text = text,
                Bg1 = bg,
                Bg2 = ControlPaint.Dark(bg, 0.15f),
                ForeColor = fg,
                Size = new Size(w, h),
                BorderCol = CardBorder,
                HoverBorder = AccentCyan
            };
        }

        private void ApplyModePresetToUi()
        {
            string m = FirstToken((cbMode.SelectedItem ?? "8g").ToString());
            if (m == "6g")
            {
                SelectStartsWith(cbResolution, "1280x720");
                SelectStartsWith(cbUpscaler, "fsr");
                SelectStartsWith(cbScale, "0.6667");
                SelectStartsWith(cbSharp, "0.2");
                SelectStartsWith(cbFg, "off");
                SelectStartsWith(cbGi, "medium");
                SelectStartsWith(cbShadows, "medium");
                SelectStartsWith(cbLighting, "medium");
                SelectStartsWith(cbReflect, "medium");
                SelectStartsWith(cbVolum, "low");
                SelectStartsWith(cbWater, "low");
                SelectStartsWith(cbTexDetail, "1 level down");
                SelectStartsWith(cbFpsCap, "30");
                SelectStartsWith(cbStreamBudget, "2400");
                SelectStartsWith(cbCardBudget, "5120");
            }
            else if (m == "8g")
            {
                SelectStartsWith(cbResolution, "1664x936");
                SelectStartsWith(cbUpscaler, "fsr");
                SelectStartsWith(cbScale, "0.6667");
                SelectStartsWith(cbSharp, "0.2");
                SelectStartsWith(cbFg, "off");
                SelectStartsWith(cbGi, "medium");
                SelectStartsWith(cbShadows, "medium");
                SelectStartsWith(cbLighting, "medium");
                SelectStartsWith(cbReflect, "medium");
                SelectStartsWith(cbVolum, "low");
                SelectStartsWith(cbWater, "low");
                SelectStartsWith(cbTexDetail, "full");
                SelectStartsWith(cbFpsCap, "60");
                SelectStartsWith(cbStreamBudget, "3072");
                SelectStartsWith(cbCardBudget, "8192");
            }
            else if (m == "high")
            {
                SelectStartsWith(cbResolution, "1920x1080");
                SelectStartsWith(cbUpscaler, "fsr");
                SelectStartsWith(cbScale, "0.6667");
                SelectStartsWith(cbFg, "off");
                SelectStartsWith(cbGi, "medium");
                SelectStartsWith(cbShadows, "medium");
                SelectStartsWith(cbLighting, "medium");
                SelectStartsWith(cbReflect, "medium");
                SelectStartsWith(cbVolum, "low");
                SelectStartsWith(cbWater, "low");
                SelectStartsWith(cbTexDetail, "1 level down");
                SelectStartsWith(cbFpsCap, "60");
                SelectStartsWith(cbStreamBudget, "3072");
                SelectStartsWith(cbCardBudget, "8192");
            }
        }

        private void AutoDetectPaths(bool forceScan = false)
        {
            // 1. Game dir
            string g = (!forceScan && File.Exists(gameDirFile)) ? File.ReadAllLines(gameDirFile)[0].Trim() : "";
            if (string.IsNullOrEmpty(g) || !File.Exists(Path.Combine(g, "game_scarlett_master.exe")))
            {
                string parent = Directory.GetParent(baseDir) != null ? Directory.GetParent(baseDir).FullName : baseDir;
                var candidates = new[]
                {
                    Path.Combine(baseDir, "game"),
                    Path.Combine(parent, "game"),
                    @"D:\Respaldo_C\Downloads\Grand Theft Auto VI\game",
                    @"C:\Games\Grand Theft Auto VI\game",
                    @"D:\Games\Grand Theft Auto VI\game"
                };
                foreach (var c in candidates)
                {
                    if (File.Exists(Path.Combine(c, "game_scarlett_master.exe"))) { g = c; break; }
                }
            }
            txtGameDir.Text = g;

            // 2. Trainer exe
            string t = (!forceScan && File.Exists(trainerPathFile)) ? File.ReadAllLines(trainerPathFile)[0].Trim() : "";
            if (string.IsNullOrEmpty(t) || !File.Exists(t))
            {
                string dl = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile), "Downloads");
                string parent = Directory.GetParent(baseDir) != null ? Directory.GetParent(baseDir).FullName : baseDir;
                var candidates = new[]
                {
                    Path.Combine(baseDir, "ViceTrainer.exe"),
                    Path.Combine(baseDir, "GTAVI_ViceTrainer", "ViceTrainer.exe"),
                    Path.Combine(parent, "GTAVI_ViceTrainer", "ViceTrainer.exe"),
                    Path.Combine(dl, "GTAVI_ViceTrainer", "ViceTrainer.exe"),
                    Path.Combine(baseDir, "GTAVI_ViceTrainer", "GTAVI_ViceTrainer.exe"),
                    Path.Combine(parent, "GTAVI_ViceTrainer", "GTAVI_ViceTrainer.exe"),
                    Path.Combine(dl, "GTAVI_ViceTrainer", "GTAVI_ViceTrainer.exe"),
                    Path.Combine(dl, "GTAVI_ViceTrainer", "GTAVI_ModMenu.exe")
                };
                foreach (var c in candidates)
                {
                    if (File.Exists(c)) { t = c; break; }
                }
            }
            txtTrainerPath.Text = t;
        }

        private void BrowseGameFolder()
        {
            using (var dlg = new FolderBrowserDialog { Description = "Selecciona la carpeta donde está game_scarlett_master.exe" })
            {
                if (Directory.Exists(txtGameDir.Text)) dlg.SelectedPath = txtGameDir.Text;
                if (dlg.ShowDialog() == DialogResult.OK)
                {
                    if (File.Exists(Path.Combine(dlg.SelectedPath, "game_scarlett_master.exe")))
                    {
                        txtGameDir.Text = dlg.SelectedPath;
                        File.WriteAllText(gameDirFile, dlg.SelectedPath + "\r\n", Encoding.UTF8);
                        CheckPortableHealth();
                    }
                    else
                    {
                        MessageBox.Show("No se encontró game_scarlett_master.exe en esa carpeta.", "Ruta inválida", MessageBoxButtons.OK, MessageBoxIcon.Warning);
                    }
                }
            }
        }

        private void BrowseTrainerExe()
        {
            using (var dlg = new OpenFileDialog { Filter = "GTAVI_ViceTrainer.exe|*.exe", Title = "Selecciona el ejecutable del Mod Menu" })
            {
                if (dlg.ShowDialog() == DialogResult.OK)
                {
                    txtTrainerPath.Text = dlg.FileName;
                    File.WriteAllText(trainerPathFile, dlg.FileName + "\r\n", Encoding.UTF8);
                    CheckPortableHealth();
                }
            }
        }

        private void CheckPortableHealth()
        {
            bool hasLarp = File.Exists(Path.Combine(binDir, "larp.exe"));
            bool hasGame = !string.IsNullOrEmpty(txtGameDir.Text) && File.Exists(Path.Combine(txtGameDir.Text, "game_scarlett_master.exe"));
            bool hasTrainer = !string.IsNullOrEmpty(txtTrainerPath.Text) && File.Exists(txtTrainerPath.Text);
            bool hasCache = Directory.Exists(Path.Combine(baseDir, "cache"));

            lblCheckLarp.Text = (hasLarp ? "✅ " : "❌ ") + "Motor larp.exe: " + (hasLarp ? "Listo en bin\\larp.exe" : "Falta bin\\larp.exe");
            lblCheckLarp.ForeColor = hasLarp ? AccentGreen : AccentMagenta;

            lblCheckGame.Text = (hasGame ? "✅ " : "❌ ") + "Juego (game_scarlett_master.exe): " + (hasGame ? txtGameDir.Text : "Sin localizar");
            lblCheckGame.ForeColor = hasGame ? AccentGreen : AccentMagenta;

            lblCheckTrainer.Text = (hasTrainer ? "✅ " : "⚠ ") + "Mod Menu (ViceTrainer): " + (hasTrainer ? txtTrainerPath.Text : "No vinculado (opcional)");
            lblCheckTrainer.ForeColor = hasTrainer ? AccentGreen : AccentGold;

            lblCheckCache.Text = (hasCache ? "✅ " : "ℹ ") + "Carpeta cache/data portable: " + (hasCache ? "Presente" : "Se creará al iniciar");
            lblCheckCache.ForeColor = hasCache ? AccentGreen : TextDim;
        }

        private void LoadCurrentSettings()
        {
            _isLoading = true;
            try
            {
                if (File.Exists(menuIniPath))
                {
                    var m = ParseIni(menuIniPath);
                    if (m.ContainsKey("profile")) SelectStartsWith(cbMode, m["profile"]);
                    else if (m.ContainsKey("low_vram")) SelectStartsWith(cbMode, m["low_vram"]);
                    if (m.ContainsKey("display_mode")) SelectStartsWith(cbDisplayMode, m["display_mode"]);
                    if (m.ContainsKey("prompts")) SelectStartsWith(cbPrompts, m["prompts"]);
                    if (m.ContainsKey("controls")) SelectStartsWith(cbControlsMode, m["controls"]);
                    if (m.ContainsKey("panel_shown")) chkPanelShown.Checked = m["panel_shown"] != "0";
                    if (m.ContainsKey("rt_host")) chkRtHost.Checked = m["rt_host"] != "0";
                    if (m.ContainsKey("governor")) chkGovernor.Checked = m["governor"] != "0";
                    if (m.ContainsKey("card_budget")) SelectStartsWith(cbCardBudget, m["card_budget"]);
                    if (m.ContainsKey("stream_budget")) SelectStartsWith(cbStreamBudget, m["stream_budget"]);
                    if (m.ContainsKey("upscaler_scale")) SelectStartsWith(cbScale, m["upscaler_scale"]);
                    if (m.ContainsKey("fps_cap")) SelectStartsWith(cbFpsCap, m["fps_cap"]);
                    if (m.ContainsKey("skip_intro")) chkSkipIntro.Checked = m["skip_intro"] != "0";
                    if (m.ContainsKey("series_s")) chkSeriesS.Checked = m["series_s"] == "1";
                    else chkSeriesS.Checked = false;
                }
                if (File.Exists(settingsIniPath))
                {
                    var d = ParseIni(settingsIniPath);
                    if (d.ContainsKey("resolution")) SelectStartsWith(cbResolution, d["resolution"]);
                    if (d.ContainsKey("frame_rate") && (!File.Exists(menuIniPath) || !ParseIni(menuIniPath).ContainsKey("fps_cap")))
                        SelectStartsWith(cbFpsCap, d["frame_rate"]);
                    if (d.ContainsKey("upscaler")) SelectStartsWith(cbUpscaler, d["upscaler"]);
                    if (d.ContainsKey("upscaler_sharpening")) SelectStartsWith(cbSharp, d["upscaler_sharpening"]);
                    if (d.ContainsKey("frame_generation")) SelectStartsWith(cbFg, d["frame_generation"]);
                    if (d.ContainsKey("frame_generator")) SelectStartsWith(cbFgGen, d["frame_generator"]);
                    if (d.ContainsKey("global_illumination_quality")) SelectStartsWith(cbGi, d["global_illumination_quality"]);
                    if (d.ContainsKey("directional_shadow_quality")) SelectStartsWith(cbShadows, d["directional_shadow_quality"]);
                    if (d.ContainsKey("lighting_quality")) SelectStartsWith(cbLighting, d["lighting_quality"]);
                    if (d.ContainsKey("reflection_quality")) SelectStartsWith(cbReflect, d["reflection_quality"]);
                    if (d.ContainsKey("volumetrics_quality")) SelectStartsWith(cbVolum, d["volumetrics_quality"]);
                    if (d.ContainsKey("water_quality")) SelectStartsWith(cbWater, d["water_quality"]);
                    if (d.ContainsKey("texture_detail")) SelectStartsWith(cbTexDetail, d["texture_detail"]);
                    if (d.ContainsKey("taa")) SelectStartsWith(cbTaa, d["taa"]);
                    if (d.ContainsKey("async_compute_enabled")) SelectStartsWith(cbAsync, d["async_compute_enabled"]);
                    if (d.ContainsKey("language")) SelectStartsWith(cbLang, d["language"]);
                    if (d.ContainsKey("rt_dynamic_shadows")) chkRtDyn.Checked = d["rt_dynamic_shadows"].Equals("on", StringComparison.OrdinalIgnoreCase);
                }
                if (File.Exists(controlsIniPath))
                {
                    var c = ParseIni(controlsIniPath);
                    if (c.ContainsKey("invert_y")) chkInvertY.Checked = c["invert_y"] == "1";
                    if (c.ContainsKey("keyboard_driving")) chkKbDriving.Checked = c["keyboard_driving"] != "0";
                }
            }
            finally
            {
                _isLoading = false;
            }
        }

        private void SaveAndLaunch(bool launch)
        {
            try
            {
                Directory.CreateDirectory(dataDir);
                if (!string.IsNullOrEmpty(txtGameDir.Text) && Directory.Exists(txtGameDir.Text))
                    File.WriteAllText(gameDirFile, txtGameDir.Text.Trim() + "\r\n", Encoding.UTF8);
                if (!string.IsNullOrEmpty(txtTrainerPath.Text) && File.Exists(txtTrainerPath.Text))
                    File.WriteAllText(trainerPathFile, txtTrainerPath.Text.Trim() + "\r\n", Encoding.UTF8);
                CheckPortableHealth();

                var settings = File.Exists(settingsIniPath) ? ParseIni(settingsIniPath) : new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);

                string profile = FirstToken(cbMode.SelectedItem.ToString());
                string mode = (profile == "custom") ? "8g" : profile;
                string res = FirstToken(cbResolution.SelectedItem.ToString());
                string upscaler = FirstToken(cbUpscaler.SelectedItem.ToString());
                string scale = upscaler == "off" ? "1.0" : FirstToken(cbScale.SelectedItem.ToString());
                string sharp = FirstToken(cbSharp.SelectedItem.ToString());
                string fg = FirstToken(cbFg.SelectedItem.ToString());
                string fgGen = FirstToken(cbFgGen.SelectedItem.ToString());
                if (fg != "off" && upscaler == "off")
                {
                    upscaler = "fsr";
                    scale = "0.6667";
                    SelectStartsWith(cbUpscaler, "fsr");
                    SelectStartsWith(cbScale, "0.6667");
                }
                string fps = FirstToken(cbFpsCap.SelectedItem.ToString());
                string streamMb = FirstToken(cbStreamBudget.SelectedItem.ToString());
                string cardBudget = FirstToken(cbCardBudget.SelectedItem.ToString());
                if (cardBudget == "auto") cardBudget = "";
                string prompts = FirstToken(cbPrompts.SelectedItem.ToString());
                string ctrlMode = FirstToken(cbControlsMode.SelectedItem.ToString());
                string dispMode = FirstToken(cbDisplayMode.SelectedItem.ToString());
                string lang = FirstToken(cbLang.SelectedItem.ToString());

                settings["resolution"] = res;
                settings["frame_rate"] = fps;
                settings["desired_fps"] = (fps == "120" || fps == "240") ? "60" : fps;
                settings["upscaler"] = upscaler;
                settings["upscaler_mode"] = "balanced";
                settings["upscaler_sharpening"] = sharp;
                settings["frame_generation"] = fg;
                settings["frame_generator"] = fgGen;
                settings["language"] = lang;
                settings["vrs_enabled"] = "off";
                settings["ssro_sample_count"] = "1";
                settings["small_cull_threshold"] = mode == "6g" ? "2" : (mode == "8g" ? "1.5" : "1");
                settings["grass_lod"] = mode == "6g" ? "0.5" : (mode == "8g" ? "0.75" : "1");
                settings["rt_directional_shadows"] = "low";
                settings["rt_dynamic_shadows"] = "on";
                settings["rt_lod_light_shadows"] = "off";
                settings["bvh_quality"] = "low";
                settings["async_compute_enabled"] = FirstToken(cbAsync.SelectedItem.ToString());
                settings["transfer_queues_enabled"] = "on";
                settings["global_illumination_quality"] = FirstToken(cbGi.SelectedItem.ToString());
                settings["directional_shadow_quality"] = FirstToken(cbShadows.SelectedItem.ToString());
                settings["local_shadow_quality"] = "high";
                settings["lighting_quality"] = FirstToken(cbLighting.SelectedItem.ToString());
                settings["reflection_quality"] = FirstToken(cbReflect.SelectedItem.ToString());
                settings["volumetrics_quality"] = FirstToken(cbVolum.SelectedItem.ToString());
                settings["water_quality"] = FirstToken(cbWater.SelectedItem.ToString());
                settings["bvh_quality"] = "medium";
                settings["rt_directional_shadows"] = "medium";
                settings["rt_local_shadows"] = "off";
                settings["rt_lod_light_shadows"] = "off";
                settings["rt_dynamic_shadows"] = chkRtDyn.Checked ? "on" : "off";
                settings["texture_detail"] = cbTexDetail.SelectedItem.ToString().Split('(')[0].Trim();
                settings["taa"] = FirstToken(cbTaa.SelectedItem.ToString());
                settings["motion_blur"] = "off";
                settings["taa"] = "0";
                settings["tree_tessellation_enabled"] = "off";
                settings["water_tessellation_quality"] = "low";
                settings["shadow_grass_shadows"] = "low";
                settings["volumetrics_quality"] = "low";
                WriteIni(settingsIniPath, settings);

                File.WriteAllText(optionsIniPath, string.Format(
                    "frame_rate = {0}\r\nstream_budget = {1}\r\nfsr_fg_version = 3.1\r\n",
                    (fps == "120" || fps == "240") ? "60" : fps, streamMb), Encoding.UTF8);

                var menuIni = File.Exists(menuIniPath) ? ParseIni(menuIniPath) : new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
                menuIni["profile"] = profile;
                menuIni["rt_host"] = chkRtHost.Checked ? "1" : "0";
                menuIni["governor"] = chkGovernor != null && chkGovernor.Checked ? "1" : "0";
                menuIni["low_vram"] = mode;
                menuIni["display_mode"] = dispMode;
                menuIni["prompts"] = prompts;
                menuIni["controls"] = ctrlMode;
                menuIni["panel_shown"] = chkPanelShown.Checked ? "1" : "0";
                menuIni["keyboard_driving"] = chkKbDriving.Checked ? "1" : "0";
                menuIni["stream_budget"] = streamMb;
                menuIni["card_budget"] = string.IsNullOrEmpty(cardBudget) ? "auto" : cardBudget;
                menuIni["upscaler_scale"] = scale;
                menuIni["fps_cap"] = fps;
                menuIni["skip_intro"] = chkSkipIntro.Checked ? "1" : "0";
                menuIni["lod_scale"] = "1.0";
                menuIni["series_s"] = chkSeriesS.Checked ? "1" : "0";
                WriteIni(menuIniPath, menuIni);

                var ctrlIni = File.Exists(controlsIniPath) ? ParseIni(controlsIniPath) : new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
                ctrlIni["invert_y"] = chkInvertY.Checked ? "1" : "0";
                ctrlIni["keyboard_driving"] = chkKbDriving.Checked ? "1" : "0";
                WriteIni(controlsIniPath, ctrlIni);

                lblStatus.Text = "Guardado OK.";

                if (launch)
                {
                    StartGame(mode, res, scale, fg, fgGen, fps, streamMb, cardBudget, prompts, ctrlMode, dispMode);
                }
            }
            catch (Exception ex)
            {
                MessageBox.Show("Error al guardar o iniciar: " + ex.Message, "LowVRAM Launcher", MessageBoxButtons.OK, MessageBoxIcon.Error);
            }
        }

        private void StartGame(string mode, string res, string scale, string fg, string fgGen, string fps, string streamMb, string cardBudget, string prompts, string ctrlMode, string dispMode)
        {
            string gameDir = txtGameDir.Text.Trim();
            string titleExe = Path.Combine(gameDir, "game_scarlett_master.exe");
            string larpExe = Path.Combine(binDir, "larp.exe");
            if (!File.Exists(titleExe) || !File.Exists(larpExe))
            {
                SwitchTab(2);
                MessageBox.Show("Falta game_scarlett_master.exe o larp.exe. Configura la ruta en 'Rutas PC / Portable'.", "Ruta no encontrada", MessageBoxButtons.OK, MessageBoxIcon.Warning);
                return;
            }

            Directory.CreateDirectory(Path.Combine(baseDir, "logs"));
            Directory.CreateDirectory(Path.Combine(baseDir, "cache"));

            var args = new List<string> { "run", "\"" + titleExe + "\"", "--execute" };
            if (chkSeriesS.Checked) { args.Add("--console"); args.Add("series-s"); }
            args.Add("--stream-budget"); args.Add(streamMb);
            if (!string.IsNullOrEmpty(cardBudget)) { args.Add("--card-budget"); args.Add(cardBudget); }
            args.Add("--");
            if (chkSkipIntro.Checked) args.Add("-skipToIIS");
            string argStr = string.Join(" ", args);

            string bat = Path.Combine(baseDir, "logs", "_launch_from_ui.cmd");
            File.WriteAllText(bat, "@echo off\r\n\"" + larpExe + "\" " + argStr + " > \"" + playLogPath + "\" 2>&1\r\n");

            var runPsi = new ProcessStartInfo
            {
                FileName = "cmd.exe",
                Arguments = "/c \"" + bat + "\"",
                WorkingDirectory = baseDir,
                UseShellExecute = false,
                CreateNoWindow = true
            };

            runPsi.EnvironmentVariables["LARP_CACHE_DIR"] = Path.Combine(baseDir, "cache");
            runPsi.EnvironmentVariables["LARP_DATA_DIR"] = Path.Combine(baseDir, "data");
            runPsi.EnvironmentVariables["LARP_DLSS_PATH"] = Path.Combine(binDir, "dlss");
            runPsi.EnvironmentVariables["LARP_FSR_PATH"] = Path.Combine(binDir, "fsr");
            runPsi.EnvironmentVariables["LARP_FSR_VERSION"] = "3.1";
            runPsi.EnvironmentVariables["LARP_FSR_FG_VERSION"] = "3.1";
            runPsi.EnvironmentVariables["LARP_RESOLUTION"] = res;
            runPsi.EnvironmentVariables["LARP_UPSCALER_SCALE"] = scale;
            runPsi.EnvironmentVariables["LARP_FRAME_RATE"] = fps;
            runPsi.EnvironmentVariables["LARP_FRAME_GENERATION"] = fg;
            runPsi.EnvironmentVariables["LARP_FRAME_GENERATOR"] = fgGen;
            runPsi.EnvironmentVariables["LARP_DISPLAY_MODE"] = dispMode;
            runPsi.EnvironmentVariables["LARP_RT"] = chkRtHost.Checked ? "1" : "0";
            runPsi.EnvironmentVariables["LARP_GOVERNOR"] = (chkGovernor == null || chkGovernor.Checked) ? "1" : "0";
            runPsi.EnvironmentVariables["LARP_VRS"] = "off";
            runPsi.EnvironmentVariables["LARP_LOW_VRAM"] = mode;
            runPsi.EnvironmentVariables["LARP_TEXHEAP_MB"] = mode == "6g" ? "16" : (mode == "8g" ? "24" : "32");
            runPsi.EnvironmentVariables["LARP_PRELOAD_THREADS"] = "6";
            runPsi.EnvironmentVariables["LARP_PROMPTS"] = prompts;
            runPsi.EnvironmentVariables["LARP_CONTROLS"] = ctrlMode;
            runPsi.EnvironmentVariables["LARP_PANEL_SHOWN"] = chkPanelShown.Checked ? "1" : "0";
            runPsi.EnvironmentVariables["LARP_KEEP_GAME_TAA"] = "0";
            runPsi.EnvironmentVariables["LARP_ANTILAG2"] = "0";
            runPsi.EnvironmentVariables["LARP_FG_HUDLESS"] = "1";
            runPsi.EnvironmentVariables["LARP_FSR_FG_PROXY"] = "1";
            runPsi.EnvironmentVariables["LARP_HOST_RAM_FLOOR_MB"] = "1024";
            runPsi.EnvironmentVariables["LARP_DS_TRIGGERS"] = "1";
            runPsi.EnvironmentVariables["LARP_HEAP_NONUNIFORM"] = "default,3e7c51f5a390d0f0";
            runPsi.EnvironmentVariables["LARP_OWNED_SLAB"] = "1";
            runPsi.EnvironmentVariables["LARP_TRAINER"] = "0";

            Process.Start(runPsi);
            lblStatus.Text = "Juego iniciado!";
            if (barLaunch != null)
            {
                barLaunch.Visible = true;
                barLaunch.ValueRatio = 0.1f;
                launchAnimStep = 1;
                if (launchAnimTimer == null)
                {
                    launchAnimTimer = new Timer { Interval = 45 };
                    launchAnimTimer.Tick += (s, e) =>
                    {
                        launchAnimStep += 3;
                        if (launchAnimStep >= 100)
                        {
                            barLaunch.ValueRatio = 1f;
                            barLaunch.Invalidate();
                            launchAnimTimer.Stop();
                        }
                        else
                        {
                            barLaunch.ValueRatio = launchAnimStep / 100f;
                            barLaunch.Invalidate();
                        }
                    };
                }
                launchAnimTimer.Start();
            }
        }

        private void RefreshTelemetry()
        {
            try
            {
                var lineList = new List<string>();
                foreach (var path in new[] { playLogPath, playLogPath + ".err" })
                {
                    if (!File.Exists(path)) continue;
                    using (var fs = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite))
                    using (var sr = new StreamReader(fs))
                        lineList.AddRange(sr.ReadToEnd().Split(new[] { "\r\n", "\n" }, StringSplitOptions.RemoveEmptyEntries));
                }
                if (lineList.Count == 0) { lblBottleneck.Text = "Sin play.log todavía"; return; }
                string[] lines = lineList.ToArray();

                string lastTele = lines.LastOrDefault(l => l.Contains("[TELEMETRY]"));
                string lastCard = lines.LastOrDefault(l => l.Contains("card memory, the system's count"));
                string lastShadow = lines.LastOrDefault(l => l.Contains("memory: process "));
                string gpuUpload = lines.FirstOrDefault(l => l.Contains("GPU_UPLOAD"));

                if (lastTele != null)
                {
                    var mFps = Regex.Match(lastTele, @"fps=([0-9.]+)");
                    var mMs = Regex.Match(lastTele, @"frametime_ms=([0-9.]+)");
                    var mCpu = Regex.Match(lastTele, @"cpu_prep_ms=([0-9.]+)");
                    var mDraws = Regex.Match(lastTele, @"draws=([0-9]+)");
                    var mBusy = Regex.Match(lastTele, @"gpu_busy=([^\s]+)");
                    var mRt = Regex.Match(lastTele, @"rt=([^\s]+)");
                    var mMode = Regex.Match(lastTele, @"mode=([^\s]+)");
                    var mBn = Regex.Match(lastTele, @"bottleneck=([^\s]+)");

                    if (mFps.Success) lblFps.Text = mFps.Groups[1].Value + " FPS";
                    if (mMs.Success && mCpu.Success) lblFrametime.Text = mMs.Groups[1].Value + " ms  |  CPU " + mCpu.Groups[1].Value + " ms";
                    if (mBusy.Success && mDraws.Success)
                    {
                        lblGpuBusy.Text = mBusy.Groups[1].Value + "  |  " + mDraws.Groups[1].Value + " draws";
                        float pct;
                        if (barGpu != null && float.TryParse(mBusy.Groups[1].Value.Replace("%", "").Trim(), System.Globalization.NumberStyles.Float, System.Globalization.CultureInfo.InvariantCulture, out pct))
                        {
                            barGpu.ValueRatio = pct / 100f;
                            barGpu.Invalidate();
                        }
                    }
                    if (mBn.Success) lblBottleneck.Text = mBn.Groups[1].Value;
                    if (mRt.Success && mMode.Success) lblRtState.Text = "RT: " + mRt.Groups[1].Value.ToUpper() + "  |  Modo: " + mMode.Groups[1].Value;
                }
                if (lastCard != null)
                {
                    var m = Regex.Match(lastCard, @"in use (\d+) MB of a budget of (\d+) MB");
                    if (m.Success)
                    {
                        lblVram.Text = m.Groups[1].Value + " / " + m.Groups[2].Value + " MB";
                        float used, bud;
                        if (barVram != null && float.TryParse(m.Groups[1].Value, out used) && float.TryParse(m.Groups[2].Value, out bud) && bud > 0)
                        {
                            barVram.ValueRatio = used / bud;
                            barVram.Invalidate();
                        }
                    }
                }
                if (lastShadow != null)
                {
                    var m = Regex.Match(lastShadow, @"process (\d+) MB");
                    if (m.Success)
                    {
                        lblRam.Text = m.Groups[1].Value + " MB";
                        float rmb;
                        if (barRam != null && float.TryParse(m.Groups[1].Value, out rmb))
                        {
                            barRam.ValueRatio = rmb / 16384f;
                            barRam.Invalidate();
                        }
                    }
                }
                lblGpuUpload.Text = gpuUpload != null ? "GPU_UPLOAD Activo" : "Staging / Standard";
            }
            catch { }
        }

        private void LaunchTrainer()
        {
            string t = txtTrainerPath.Text.Trim();
            if (!string.IsNullOrEmpty(t) && File.Exists(t)) Process.Start(t);
            else { SwitchTab(2); MessageBox.Show("Selecciona primero la ruta de GTAVI_ViceTrainer.exe en 'Rutas PC / Portable'."); }
        }

        private static string FirstToken(string s) { return string.IsNullOrEmpty(s) ? "" : s.Split(new[] { ' ' }, StringSplitOptions.RemoveEmptyEntries)[0].Trim(); }

        private static void SelectStartsWith(PremiumSelect cb, string prefix)
        {
            for (int i = 0; i < cb.Items.Count; i++)
                if (cb.Items[i].ToString().StartsWith(prefix, StringComparison.OrdinalIgnoreCase)) { cb.SelectedIndex = i; return; }
        }

        private static Dictionary<string, string> ParseIni(string path)
        {
            var dict = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
            foreach (var raw in File.ReadAllLines(path))
            {
                var line = raw.Trim();
                if (string.IsNullOrEmpty(line) || line.StartsWith(";") || line.StartsWith("#") || line.StartsWith("[")) continue;
                int eq = line.IndexOf('=');
                if (eq <= 0) continue;
                dict[line.Substring(0, eq).Trim()] = line.Substring(eq + 1).Split(new[] { ';', '#' })[0].Trim();
            }
            return dict;
        }

        private static void WriteIni(string path, Dictionary<string, string> dict)
        {
            var sb = new StringBuilder();
            foreach (var kv in dict) sb.AppendLine(kv.Key + " = " + kv.Value);
            File.WriteAllText(path, sb.ToString(), Encoding.UTF8);
        }
    }
}
