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
        private Button tabBtnMain, tabBtnGfx, tabBtnPaths;
        private Panel tabPageMain, tabPageGfx, tabPagePaths;

        // Mode & Graphics controls
        private ComboBox cbMode, cbResolution, cbUpscaler, cbScale, cbSharp, cbFg, cbFgGen;
        private ComboBox cbGi, cbShadows, cbLighting, cbReflect, cbVolum, cbWater, cbTexDetail;
        private ComboBox cbTaa, cbAsync, cbFpsCap, cbStreamBudget, cbCardBudget;
        private ComboBox cbDisplayMode, cbPrompts, cbControlsMode, cbLang;
        private CheckBox chkKbDriving, chkInvertY, chkSkipIntro, chkSeriesS, chkPanelShown, chkRtDyn, chkRtHost;

        // Portable Paths controls
        private TextBox txtGameDir, txtTrainerPath;
        private Label lblCheckLarp, lblCheckGame, lblCheckTrainer, lblCheckCache;

        // Telemetry labels
        private Label lblFps, lblFrametime, lblGpuBusy, lblBottleneck, lblVram, lblRam, lblRtState, lblGpuUpload, lblStatus;
        private Timer refreshTimer;
        private Button btnLaunch, btnSaveOnly, btnTrainer;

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

            Text = "LowVRAM GTA VI  //  Launcher Universal Portable";
            Size = new Size(1060, 720);
            MinimumSize = new Size(1000, 680);
            StartPosition = FormStartPosition.CenterScreen;
            BackColor = BgDark;
            ForeColor = TextWhite;
            Font = new Font("Segoe UI", 9.5f, FontStyle.Regular);
            DoubleBuffered = true;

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
                Text = "LOW-VRAM GTA VI  //  EDITION PORTABLE",
                Font = new Font("Segoe UI", 16f, FontStyle.Bold),
                ForeColor = AccentCyan,
                BackColor = Color.Transparent,
                AutoSize = true,
                Location = new Point(22, 12)
            };
            var lblSub = new Label
            {
                Text = "Motor DX12 GPU_UPLOAD · Perfiles 6 / 8 / 12 GB VRAM · Selector de Rutas Multi-PC · Telemetría en Vivo",
                Font = new Font("Segoe UI", 9.2f),
                ForeColor = TextDim,
                BackColor = Color.Transparent,
                AutoSize = true,
                Location = new Point(24, 44)
            };
            header.Controls.Add(lblTitle);
            header.Controls.Add(lblSub);

            // Navigation Tabs inside Header right
            tabBtnMain = MakeTabButton("⚡ Inicio y Modos", 595, true);
            tabBtnGfx = MakeTabButton("🎨 Gráficos y Controles", 740, false);
            tabBtnPaths = MakeTabButton("📁 Rutas PC / Portable", 900, false);
            tabBtnMain.Click += (s, e) => SwitchTab(0);
            tabBtnGfx.Click += (s, e) => SwitchTab(1);
            tabBtnPaths.Click += (s, e) => SwitchTab(2);
            header.Controls.AddRange(new Control[] { tabBtnMain, tabBtnGfx, tabBtnPaths });
            Controls.Add(header);

            // Bottom Footer Action Bar
            var footer = new Panel { Dock = DockStyle.Bottom, Height = 68, BackColor = PanelBg };
            footer.Paint += (s, e) =>
            {
                using (var p = new Pen(CardBorder, 1))
                    e.Graphics.DrawLine(p, 0, 0, footer.Width, 0);
            };
            btnLaunch = MakeButton("▶  GUARDAR E INICIAR GTA VI", AccentGreen, Color.Black, 260, 44);
            btnLaunch.Font = new Font("Segoe UI", 10.5f, FontStyle.Bold);
            btnLaunch.Location = new Point(20, 12);
            btnLaunch.Click += (s, e) => SaveAndLaunch(true);

            btnSaveOnly = MakeButton("💾  Guardar Todo", AccentCyan, Color.Black, 155, 44);
            btnSaveOnly.Font = new Font("Segoe UI", 9.5f, FontStyle.Bold);
            btnSaveOnly.Location = new Point(292, 12);
            btnSaveOnly.Click += (s, e) => SaveAndLaunch(false);

            btnTrainer = MakeButton("🎮  Mod Menu (ViceTrainer)", CardBg, AccentGold, 200, 44);
            btnTrainer.Location = new Point(459, 12);
            btnTrainer.Click += (s, e) => LaunchTrainer();

            var btnFolder = MakeButton("📂  Carpeta Juego", CardBg, TextWhite, 145, 44);
            btnFolder.Location = new Point(671, 12);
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
            cbMode.SelectedIndexChanged += (s, e) => ApplyModePresetToUi();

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
            txtGameDir = new TextBox { Location = new Point(14, y), Size = new Size(430, 26), BackColor = CardBg, ForeColor = TextWhite, BorderStyle = BorderStyle.FixedSingle };
            var btnBrowseGame = MakeButton("📁 Buscar...", AccentCyan, Color.Black, 110, 26);
            btnBrowseGame.Location = new Point(452, y);
            btnBrowseGame.Click += (s, e) => BrowseGameFolder();
            p.Controls.AddRange(new Control[] { txtGameDir, btnBrowseGame });
            y += 38;

            // Trainer path picker
            p.Controls.Add(new Label { Text = "Ejecutable del Mod Menu (GTAVI_ViceTrainer.exe):", ForeColor = TextWhite, Location = new Point(14, y), AutoSize = true });
            y += 22;
            txtTrainerPath = new TextBox { Location = new Point(14, y), Size = new Size(430, 26), BackColor = CardBg, ForeColor = TextWhite, BorderStyle = BorderStyle.FixedSingle };
            var btnBrowseTrainer = MakeButton("📁 Buscar...", AccentGold, Color.Black, 110, 26);
            btnBrowseTrainer.Location = new Point(452, y);
            btnBrowseTrainer.Click += (s, e) => BrowseTrainerExe();
            p.Controls.AddRange(new Control[] { txtTrainerPath, btnBrowseTrainer });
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

            lblFps = AddTelemetryCard(p, "FPS ACTUAL / PROMEDIO", "-- fps", AccentGreen, ref y);
            lblFrametime = AddTelemetryCard(p, "FRAMETIME / CPU PREP", "-- ms  |  -- ms", AccentCyan, ref y);
            lblGpuBusy = AddTelemetryCard(p, "USO DE GPU / DRAWS", "-- %  |  -- draws", TextWhite, ref y);
            lblBottleneck = AddTelemetryCard(p, "CUELLO DE BOTELLA", "Esperando sesión...", AccentGold, ref y);
            lblVram = AddTelemetryCard(p, "VRAM EN USO", "-- MB", AccentCyan, ref y);
            lblRam = AddTelemetryCard(p, "RAM DEL PROCESO", "-- MB", TextWhite, ref y);
            lblRtState = AddTelemetryCard(p, "RAY TRACING & PERFIL", "--", AccentGold, ref y);
            lblGpuUpload = AddTelemetryCard(p, "MOTOR DE SUBIDA", "--", AccentGreen, ref y);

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

        private Button MakeTabButton(string text, int x, bool active)
        {
            var b = new Button
            {
                Text = text,
                Location = new Point(x, 22),
                Size = new Size(140, 36),
                FlatStyle = FlatStyle.Flat,
                Cursor = Cursors.Hand,
                Font = new Font("Segoe UI", 9f, FontStyle.Bold)
            };
            b.FlatAppearance.BorderSize = 1;
            StyleTabButton(b, active);
            return b;
        }

        private void StyleTabButton(Button b, bool active)
        {
            b.BackColor = active ? CardBg : BgDark;
            b.ForeColor = active ? AccentCyan : TextDim;
            b.FlatAppearance.BorderColor = active ? AccentCyan : CardBorder;
        }

        private void AddSectionHeader(Panel p, string title, Color c, ref int y)
        {
            var lbl = new Label { Text = title, Font = new Font("Segoe UI", 9.8f, FontStyle.Bold), ForeColor = c, Location = new Point(14, y), AutoSize = true };
            p.Controls.Add(lbl);
            y += 26;
        }

        private ComboBox AddRowCombo(Panel p, string label, ref int y, string[] items)
        {
            var lbl = new Label { Text = label, ForeColor = TextDim, Location = new Point(16, y + 4), Size = new Size(185, 22) };
            var cb = new ComboBox
            {
                Location = new Point(208, y),
                Size = new Size(355, 26),
                DropDownStyle = ComboBoxStyle.DropDownList,
                BackColor = CardBg,
                ForeColor = TextWhite,
                FlatStyle = FlatStyle.Flat
            };
            cb.Items.AddRange(items);
            cb.SelectedIndex = 0;
            p.Controls.Add(lbl);
            p.Controls.Add(cb);
            y += 32;
            return cb;
        }

        private CheckBox AddCheck(Panel p, string text, bool checkedVal, ref int y)
        {
            var chk = new CheckBox { Text = text, ForeColor = TextWhite, Location = new Point(18, y), AutoSize = true, Checked = checkedVal };
            p.Controls.Add(chk);
            y += 26;
            return chk;
        }

        private Label AddHealthLabel(Panel p, ref int y)
        {
            var l = new Label { Text = "...", ForeColor = TextDim, Location = new Point(16, y), Size = new Size(550, 22) };
            p.Controls.Add(l);
            y += 24;
            return l;
        }

        private Label AddTelemetryCard(Panel p, string title, string initialVal, Color valColor, ref int y)
        {
            var card = new Panel { Location = new Point(12, y), Size = new Size(320, 52), BackColor = CardBg };
            card.Paint += (s, e) => { using (var pen = new Pen(CardBorder, 1)) e.Graphics.DrawRectangle(pen, 0, 0, card.Width - 1, card.Height - 1); };
            var t = new Label { Text = title, Font = new Font("Segoe UI", 7.8f, FontStyle.Bold), ForeColor = TextDim, Location = new Point(10, 5), AutoSize = true };
            var v = new Label { Text = initialVal, Font = new Font("Segoe UI", 11f, FontStyle.Bold), ForeColor = valColor, Location = new Point(10, 23), Size = new Size(300, 24) };
            card.Controls.Add(t);
            card.Controls.Add(v);
            p.Controls.Add(card);
            y += 58;
            return v;
        }

        private Button MakeButton(string text, Color bg, Color fg, int w, int h)
        {
            var b = new Button { Text = text, BackColor = bg, ForeColor = fg, Size = new Size(w, h), FlatStyle = FlatStyle.Flat, Cursor = Cursors.Hand };
            b.FlatAppearance.BorderSize = 0;
            return b;
        }

        private void ApplyModePresetToUi()
        {
            string m = FirstToken((cbMode.SelectedItem ?? "8g").ToString());
            if (m == "6g")
            {
                SelectStartsWith(cbResolution, "1280x720");
                SelectStartsWith(cbUpscaler, "fsr");
                SelectStartsWith(cbScale, "0.6667");
                SelectStartsWith(cbSharp, "0.0");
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
                SelectStartsWith(cbSharp, "0.0");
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
                SelectStartsWith(cbScale, "0.79");
                SelectStartsWith(cbFg, "off");
                SelectStartsWith(cbGi, "medium");
                SelectStartsWith(cbShadows, "medium");
                SelectStartsWith(cbLighting, "medium");
                SelectStartsWith(cbReflect, "medium");
                SelectStartsWith(cbVolum, "low");
                SelectStartsWith(cbWater, "low");
                SelectStartsWith(cbTexDetail, "full");
                SelectStartsWith(cbFpsCap, "60");
                SelectStartsWith(cbStreamBudget, "3584");
                SelectStartsWith(cbCardBudget, "10240");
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
            if (File.Exists(settingsIniPath))
            {
                var d = ParseIni(settingsIniPath);
                if (d.ContainsKey("resolution")) SelectStartsWith(cbResolution, d["resolution"]);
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
            if (File.Exists(menuIniPath))
            {
                var m = ParseIni(menuIniPath);
                if (m.ContainsKey("display_mode")) SelectStartsWith(cbDisplayMode, m["display_mode"]);
                if (m.ContainsKey("prompts")) SelectStartsWith(cbPrompts, m["prompts"]);
                if (m.ContainsKey("controls")) SelectStartsWith(cbControlsMode, m["controls"]);
                if (m.ContainsKey("panel_shown")) chkPanelShown.Checked = m["panel_shown"] != "0";
                if (m.ContainsKey("rt_host")) chkRtHost.Checked = m["rt_host"] != "0";
                if (m.ContainsKey("card_budget")) SelectStartsWith(cbCardBudget, m["card_budget"]);
                if (m.ContainsKey("series_s")) chkSeriesS.Checked = m["series_s"] == "1";
                else chkSeriesS.Checked = false;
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

                string mode = FirstToken(cbMode.SelectedItem.ToString());
                if (mode == "custom") mode = "8g";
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
                settings["async_compute_enabled"] = FirstToken(cbAsync.SelectedItem.ToString());
                settings["transfer_queues_enabled"] = "on";
                settings["global_illumination_quality"] = FirstToken(cbGi.SelectedItem.ToString());
                settings["directional_shadow_quality"] = FirstToken(cbShadows.SelectedItem.ToString());
                settings["local_shadow_quality"] = "medium";
                settings["lighting_quality"] = FirstToken(cbLighting.SelectedItem.ToString());
                settings["reflection_quality"] = FirstToken(cbReflect.SelectedItem.ToString());
                settings["volumetrics_quality"] = FirstToken(cbVolum.SelectedItem.ToString());
                settings["water_quality"] = FirstToken(cbWater.SelectedItem.ToString());
                settings["bvh_quality"] = "medium";
                settings["rt_directional_shadows"] = "medium";
                settings["rt_local_shadows"] = "medium";
                settings["rt_lod_light_shadows"] = "off";
                settings["rt_dynamic_shadows"] = chkRtDyn.Checked ? "on" : "off";
                settings["texture_detail"] = cbTexDetail.SelectedItem.ToString().Split('(')[0].Trim();
                settings["taa"] = FirstToken(cbTaa.SelectedItem.ToString());
                settings["motion_blur"] = "off";
                WriteIni(settingsIniPath, settings);

                File.WriteAllText(optionsIniPath, string.Format(
                    "frame_rate = {0}\r\nstream_budget = {1}\r\nfsr_fg_version = 3.1\r\n",
                    (fps == "120" || fps == "240") ? "60" : fps, streamMb), Encoding.UTF8);

                var menuIni = File.Exists(menuIniPath) ? ParseIni(menuIniPath) : new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
                menuIni["rt_host"] = chkRtHost.Checked ? "1" : "0";
                menuIni["low_vram"] = mode;
                menuIni["display_mode"] = dispMode;
                menuIni["prompts"] = prompts;
                menuIni["controls"] = ctrlMode;
                menuIni["panel_shown"] = chkPanelShown.Checked ? "1" : "0";
                menuIni["keyboard_driving"] = chkKbDriving.Checked ? "1" : "0";
                menuIni["stream_budget"] = streamMb;
                menuIni["card_budget"] = string.IsNullOrEmpty(cardBudget) ? "auto" : cardBudget;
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
            runPsi.EnvironmentVariables["LARP_VRS"] = "off";
            runPsi.EnvironmentVariables["LARP_LOW_VRAM"] = mode;
            runPsi.EnvironmentVariables["LARP_TEXHEAP_MB"] = mode == "6g" ? "32" : (mode == "8g" ? "48" : "64");
            if (mode == "high" && (cardBudget == "10240" || string.IsNullOrEmpty(cardBudget)))
                runPsi.EnvironmentVariables["LARP_PACK_COPIES"] = "0";
            runPsi.EnvironmentVariables["LARP_PRELOAD_THREADS"] = "6";
            runPsi.EnvironmentVariables["LARP_PROMPTS"] = prompts;
            runPsi.EnvironmentVariables["LARP_CONTROLS"] = ctrlMode;
            runPsi.EnvironmentVariables["LARP_PANEL_SHOWN"] = chkPanelShown.Checked ? "1" : "0";
            runPsi.EnvironmentVariables["LARP_KEEP_GAME_TAA"] = "1";
            runPsi.EnvironmentVariables["LARP_ANTILAG2"] = "0";
            runPsi.EnvironmentVariables["LARP_FG_HUDLESS"] = "0";
            runPsi.EnvironmentVariables["LARP_FSR_FG_PROXY"] = "1";
            runPsi.EnvironmentVariables["LARP_HOST_RAM_FLOOR_MB"] = "1024";
            runPsi.EnvironmentVariables["LARP_DS_TRIGGERS"] = "1";
            runPsi.EnvironmentVariables["LARP_HEAP_NONUNIFORM"] = "default,3e7c51f5a390d0f0";
            runPsi.EnvironmentVariables["LARP_OWNED_SLAB"] = "0";
            runPsi.EnvironmentVariables["LARP_TRAINER"] = "0";

            Process.Start(runPsi);
            lblStatus.Text = "Juego iniciado!";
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
                    if (mBusy.Success && mDraws.Success) lblGpuBusy.Text = mBusy.Groups[1].Value + "  |  " + mDraws.Groups[1].Value + " draws";
                    if (mBn.Success) lblBottleneck.Text = mBn.Groups[1].Value;
                    if (mRt.Success && mMode.Success) lblRtState.Text = "RT: " + mRt.Groups[1].Value.ToUpper() + "  |  Modo: " + mMode.Groups[1].Value;
                }
                if (lastCard != null)
                {
                    var m = Regex.Match(lastCard, @"in use (\d+) MB of a budget of (\d+) MB");
                    if (m.Success) lblVram.Text = m.Groups[1].Value + " / " + m.Groups[2].Value + " MB";
                }
                if (lastShadow != null)
                {
                    var m = Regex.Match(lastShadow, @"process (\d+) MB");
                    if (m.Success) lblRam.Text = m.Groups[1].Value + " MB";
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

        private static void SelectStartsWith(ComboBox cb, string prefix)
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
