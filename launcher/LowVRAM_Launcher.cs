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
        private readonly string optionsIniPath;
        private readonly string playLogPath;

        // Theme colors (Vice Carbon / Cyan-Gold)
        private readonly Color BgDark = Color.FromArgb(11, 16, 27);
        private readonly Color PanelBg = Color.FromArgb(19, 28, 46);
        private readonly Color CardBg = Color.FromArgb(25, 37, 60);
        private readonly Color AccentCyan = Color.FromArgb(0, 229, 255);
        private readonly Color AccentGold = Color.FromArgb(255, 209, 102);
        private readonly Color AccentGreen = Color.FromArgb(46, 204, 113);
        private readonly Color TextWhite = Color.FromArgb(245, 248, 252);
        private readonly Color TextDim = Color.FromArgb(150, 168, 195);

        // Mode & Settings controls
        private ComboBox cbMode, cbResolution, cbUpscaler, cbScale, cbFg, cbRtHost, cbVrs;
        private ComboBox cbQuality, cbShadows, cbAsync, cbFpsCap, cbStreamBudget, cbPrompts, cbLang;
        private CheckBox chkKbDriving, chkSkipIntro, chkSeriesS;

        // Telemetry labels
        private Label lblFps, lblFrametime, lblGpuBusy, lblCpuPrep, lblDraws, lblVram, lblRam, lblBottleneck, lblRtState, lblGpuUpload, lblStatus;
        private Timer refreshTimer;
        private Button btnLaunch, btnTrainer, btnOpenLog, btnApplyOnly;

        public LauncherForm()
        {
            baseDir = AppDomain.CurrentDomain.BaseDirectory.TrimEnd('\\');
            binDir = Path.Combine(baseDir, "bin");
            dataDir = Path.Combine(baseDir, "data", "7952987A");
            settingsIniPath = Path.Combine(dataDir, "settings.ini");
            menuIniPath = Path.Combine(dataDir, "menu.ini");
            optionsIniPath = Path.Combine(baseDir, "options.ini");
            playLogPath = Path.Combine(baseDir, "logs", "play.log");

            Text = "LowVRAM GTA VI — Launcher & Telemetría (Fork GPL-3.0)";
            Size = new Size(1020, 680);
            MinimumSize = new Size(960, 640);
            StartPosition = FormStartPosition.CenterScreen;
            BackColor = BgDark;
            ForeColor = TextWhite;
            Font = new Font("Segoe UI", 9.5f, FontStyle.Regular);

            BuildUi();
            LoadCurrentSettings();
            RefreshTelemetry();

            refreshTimer = new Timer { Interval = 2000 };
            refreshTimer.Tick += (s, e) => RefreshTelemetry();
            refreshTimer.Start();
        }

        private void BuildUi()
        {
            // Header
            var header = new Panel { Dock = DockStyle.Top, Height = 64, BackColor = PanelBg, Padding = new Padding(18, 10, 18, 10) };
            var lblTitle = new Label
            {
                Text = "LOW-VRAM GTA VI  //  LAUNCHER OFICIAL",
                Font = new Font("Segoe UI", 14f, FontStyle.Bold),
                ForeColor = AccentCyan,
                AutoSize = true,
                Location = new Point(18, 10)
            };
            var lblSub = new Label
            {
                Text = "Motor DX12 GPU_UPLOAD Zero-Copy · Control Total de Gráficos, Ray Tracing, Controles y Telemetría play.log",
                Font = new Font("Segoe UI", 9f),
                ForeColor = TextDim,
                AutoSize = true,
                Location = new Point(20, 38)
            };
            header.Controls.Add(lblTitle);
            header.Controls.Add(lblSub);
            Controls.Add(header);

            // Bottom Action Bar
            var footer = new Panel { Dock = DockStyle.Bottom, Height = 68, BackColor = PanelBg, Padding = new Padding(16, 12, 16, 12) };
            btnLaunch = MakeButton("▶  GUARDAR E INICIAR GTA VI", AccentGreen, Color.Black, 250, 42);
            btnLaunch.Font = new Font("Segoe UI", 10.5f, FontStyle.Bold);
            btnLaunch.Location = new Point(18, 13);
            btnLaunch.Click += (s, e) => SaveAndLaunch(true);

            btnApplyOnly = MakeButton("💾  Solo Guardar Opciones", AccentCyan, Color.Black, 180, 42);
            btnApplyOnly.Location = new Point(280, 13);
            btnApplyOnly.Click += (s, e) => SaveAndLaunch(false);

            btnTrainer = MakeButton("🎮  Mod Menu (ViceTrainer)", CardBg, AccentGold, 195, 42);
            btnTrainer.Location = new Point(472, 13);
            btnTrainer.Click += (s, e) => LaunchTrainer();

            btnOpenLog = MakeButton("📄  Abrir play.log", CardBg, TextWhite, 150, 42);
            btnOpenLog.Location = new Point(679, 13);
            btnOpenLog.Click += (s, e) => OpenPlayLog();

            lblStatus = new Label
            {
                Text = "Listo.",
                ForeColor = AccentGold,
                AutoSize = false,
                Size = new Size(165, 40),
                Location = new Point(840, 15),
                TextAlign = ContentAlignment.MiddleRight
            };
            footer.Controls.AddRange(new Control[] { btnLaunch, btnApplyOnly, btnTrainer, btnOpenLog, lblStatus });
            Controls.Add(footer);

            // Main Content Split
            var main = new TableLayoutPanel
            {
                Dock = DockStyle.Fill,
                ColumnCount = 2,
                RowCount = 1,
                Padding = new Padding(14),
                BackColor = BgDark
            };
            main.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 63f));
            main.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 37f));

            // Left: Settings & Modes
            var leftPanel = new Panel { Dock = DockStyle.Fill, BackColor = PanelBg, Padding = new Padding(14), Margin = new Padding(0, 0, 10, 0), AutoScroll = true };
            BuildSettingsColumn(leftPanel);
            main.Controls.Add(leftPanel, 0, 0);

            // Right: Live Telemetry from play.log
            var rightPanel = new Panel { Dock = DockStyle.Fill, BackColor = PanelBg, Padding = new Padding(14) };
            BuildTelemetryColumn(rightPanel);
            main.Controls.Add(rightPanel, 1, 0);

            Controls.Add(main);
            main.BringToFront();
        }

        private void BuildSettingsColumn(Panel p)
        {
            int y = 10;
            var sec1 = new Label { Text = "1. MODO DE RENDIMIENTO Y OBJETIVO VRAM", Font = new Font("Segoe UI", 10f, FontStyle.Bold), ForeColor = AccentGold, Location = new Point(12, y), AutoSize = true };
            p.Controls.Add(sec1);
            y += 28;

            cbMode = AddRowCombo(p, "Perfil LowVRAM:", ref y, new[]
            {
                "8g — 8 GB VRAM (Meta: 60 FPS @ ~1520p sin FG)",
                "6g — 6 GB VRAM (Meta: 30 FPS @ ~1280p sin FG)",
                "high — +8 GB VRAM (Meta: 120 FPS @ 1080p)",
                "custom — Personalizado"
            });
            cbMode.SelectedIndexChanged += (s, e) => ApplyModePresetToUi();

            y += 6;
            var sec2 = new Label { Text = "2. GRÁFICOS, RAY TRACING Y ESCALADO", Font = new Font("Segoe UI", 10f, FontStyle.Bold), ForeColor = AccentCyan, Location = new Point(12, y), AutoSize = true };
            p.Controls.Add(sec2);
            y += 28;

            cbResolution = AddRowCombo(p, "Resolución Salida:", ref y, new[] { "1664x936 (~1520/936p Opt)", "1920x1080 (Full HD)", "1280x720 (HD 6GB)", "2560x1440 (2K)" });
            cbUpscaler = AddRowCombo(p, "Escalador:", ref y, new[] { "fsr (AMD FSR 3.1)", "dlss (NVIDIA DLSS)", "ditto (DittoSR)", "off (Nativo / Juego)" });
            cbScale = AddRowCombo(p, "Escala Interna:", ref y, new[] { "0.6667 (FSR Calidad)", "0.79 (Alta Nitidez)", "0.58 (FSR Balanceado +FPS)", "0.50 (FSR Rendimiento)", "1.00 (100% Nativo)" });
            cbRtHost = AddRowCombo(p, "Ray Tracing (Host):", ref y, new[] { "1 — Activado (Iluminación Normal)", "0 — Desactivado (Experimental, puede sobreexponer)" });
            cbVrs = AddRowCombo(p, "VRS Hardware (3D):", ref y, new[] { "off — Desactivado (Cabello/Foliaje nítido)", "1x2 — Equilibrado (+FPS)", "2x2 — Máximo FPS (puede pixelar cabello)" });
            cbFg = AddRowCombo(p, "Frame Generation:", ref y, new[] { "off (Sin FG)", "2x (FSR 3.1 / DLSS)", "3x (MVFG)", "4x (MVFG)" });
            cbQuality = AddRowCombo(p, "Calidad General (GI/Agua):", ref y, new[] { "low (Mínimo VRAM / Máx FPS)", "medium (Equilibrado)", "high" });
            cbShadows = AddRowCombo(p, "Calidad Sombras / Sol:", ref y, new[] { "low", "medium", "high" });
            cbAsync = AddRowCombo(p, "Async Compute GPU:", ref y, new[] { "on", "off" });
            cbFpsCap = AddRowCombo(p, "Límite FPS:", ref y, new[] { "60", "30", "40", "120", "0 (Sin límite)" });
            cbStreamBudget = AddRowCombo(p, "Stream Budget (MB):", ref y, new[] { "3600 (8GB Opt)", "2800 (6GB Opt)", "3200", "4000", "4600 (+8GB)" });

            y += 6;
            var sec3 = new Label { Text = "3. CONTROLES, TECLADO Y SISTEMA", Font = new Font("Segoe UI", 10f, FontStyle.Bold), ForeColor = AccentCyan, Location = new Point(12, y), AutoSize = true };
            p.Controls.Add(sec3);
            y += 28;

            cbPrompts = AddRowCombo(p, "Iconos de Botones:", ref y, new[] { "auto (Detecta Mando/Teclado)", "xbox", "playstation" });
            cbLang = AddRowCombo(p, "Idioma Menú F10:", ref y, new[] { "es", "en" });

            chkKbDriving = new CheckBox { Text = "Conducción con Teclado y Ratón activa", ForeColor = TextWhite, Location = new Point(18, y), AutoSize = true, Checked = true };
            p.Controls.Add(chkKbDriving);
            y += 26;

            chkSkipIntro = new CheckBox { Text = "Saltar video de intro (-skipToIIS)", ForeColor = TextWhite, Location = new Point(18, y), AutoSize = true, Checked = true };
            p.Controls.Add(chkSkipIntro);
            y += 26;

            chkSeriesS = new CheckBox { Text = "Perfil Xbox Series S (Menor uso de VRAM/Shaders)", ForeColor = TextWhite, Location = new Point(18, y), AutoSize = true, Checked = true };
            p.Controls.Add(chkSeriesS);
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
            lblBottleneck = AddTelemetryCard(p, "CUELLO DE BOTELLA", "Esperando log...", AccentGold, ref y);
            lblVram = AddTelemetryCard(p, "VRAM EN USO", "-- MB", AccentCyan, ref y);
            lblRam = AddTelemetryCard(p, "RAM DEL PROCESO", "-- MB", TextWhite, ref y);
            lblRtState = AddTelemetryCard(p, "RAY TRACING & PERFIL", "--", AccentGold, ref y);
            lblGpuUpload = AddTelemetryCard(p, "HEAP GPU_UPLOAD", "--", AccentGreen, ref y);

            // Hidden helper labels referenced safely
            lblCpuPrep = new Label { Visible = false };
            lblDraws = new Label { Visible = false };
            p.Controls.Add(lblCpuPrep);
            p.Controls.Add(lblDraws);

            var btnRefresh = MakeButton("↻  Actualizar Telemetría", CardBg, AccentCyan, 310, 34);
            btnRefresh.Location = new Point(14, y + 6);
            btnRefresh.Click += (s, e) => RefreshTelemetry();
            p.Controls.Add(btnRefresh);
        }

        private ComboBox AddRowCombo(Panel p, string label, ref int y, string[] items)
        {
            var lbl = new Label { Text = label, ForeColor = TextDim, Location = new Point(16, y + 4), Size = new Size(185, 22) };
            var cb = new ComboBox
            {
                Location = new Point(208, y),
                Size = new Size(340, 26),
                DropDownStyle = ComboBoxStyle.DropDownList,
                BackColor = CardBg,
                ForeColor = TextWhite,
                FlatStyle = FlatStyle.Flat
            };
            cb.Items.AddRange(items);
            cb.SelectedIndex = 0;
            p.Controls.Add(lbl);
            p.Controls.Add(cb);
            y += 31;
            return cb;
        }

        private Label AddTelemetryCard(Panel p, string title, string initialVal, Color valColor, ref int y)
        {
            var card = new Panel { Location = new Point(14, y), Size = new Size(310, 52), BackColor = CardBg };
            var t = new Label { Text = title, Font = new Font("Segoe UI", 7.8f, FontStyle.Bold), ForeColor = TextDim, Location = new Point(10, 5), AutoSize = true };
            var v = new Label { Text = initialVal, Font = new Font("Segoe UI", 11.5f, FontStyle.Bold), ForeColor = valColor, Location = new Point(10, 23), Size = new Size(290, 24) };
            card.Controls.Add(t);
            card.Controls.Add(v);
            p.Controls.Add(card);
            y += 58;
            return v;
        }

        private Button MakeButton(string text, Color bg, Color fg, int w, int h)
        {
            var b = new Button
            {
                Text = text,
                BackColor = bg,
                ForeColor = fg,
                Size = new Size(w, h),
                FlatStyle = FlatStyle.Flat,
                Cursor = Cursors.Hand
            };
            b.FlatAppearance.BorderSize = 0;
            return b;
        }

        private void ApplyModePresetToUi()
        {
            string m = FirstToken((cbMode.SelectedItem ?? "8g").ToString());
            if (m == "6g")
            {
                SelectStartsWith(cbResolution, "1280x720");
                SelectStartsWith(cbScale, "0.6667");
                SelectStartsWith(cbRtHost, "1");
                SelectStartsWith(cbVrs, "off");
                SelectStartsWith(cbFg, "off");
                SelectStartsWith(cbQuality, "low");
                SelectStartsWith(cbShadows, "low");
                SelectStartsWith(cbFpsCap, "30");
                SelectStartsWith(cbStreamBudget, "2800");
            }
            else if (m == "8g")
            {
                SelectStartsWith(cbResolution, "1664x936");
                SelectStartsWith(cbScale, "0.6667");
                SelectStartsWith(cbRtHost, "1");
                SelectStartsWith(cbVrs, "off");
                SelectStartsWith(cbFg, "off");
                SelectStartsWith(cbQuality, "low");
                SelectStartsWith(cbShadows, "low");
                SelectStartsWith(cbFpsCap, "60");
                SelectStartsWith(cbStreamBudget, "4000");
            }
            else if (m == "high")
            {
                SelectStartsWith(cbResolution, "1920x1080");
                SelectStartsWith(cbScale, "1.00");
                SelectStartsWith(cbRtHost, "1");
                SelectStartsWith(cbVrs, "off");
                SelectStartsWith(cbFg, "off");
                SelectStartsWith(cbQuality, "medium");
                SelectStartsWith(cbShadows, "medium");
                SelectStartsWith(cbFpsCap, "120");
                SelectStartsWith(cbStreamBudget, "4600");
            }
        }

        private void LoadCurrentSettings()
        {
            if (File.Exists(settingsIniPath))
            {
                var dict = ParseIni(settingsIniPath);
                if (dict.ContainsKey("resolution")) SelectStartsWith(cbResolution, dict["resolution"]);
                if (dict.ContainsKey("upscaler")) SelectStartsWith(cbUpscaler, dict["upscaler"]);
                if (dict.ContainsKey("vrs_enabled")) SelectStartsWith(cbVrs, dict["vrs_enabled"]);
                if (dict.ContainsKey("global_illumination_quality")) SelectStartsWith(cbQuality, dict["global_illumination_quality"]);
                if (dict.ContainsKey("directional_shadow_quality")) SelectStartsWith(cbShadows, dict["directional_shadow_quality"]);
                if (dict.ContainsKey("async_compute_enabled")) SelectStartsWith(cbAsync, dict["async_compute_enabled"]);
                if (dict.ContainsKey("language")) SelectStartsWith(cbLang, dict["language"]);
            }
        }

        private void SaveAndLaunch(bool launch)
        {
            try
            {
                Directory.CreateDirectory(dataDir);
                var settings = File.Exists(settingsIniPath) ? ParseIni(settingsIniPath) : new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);

                string mode = FirstToken(cbMode.SelectedItem.ToString());
                if (mode == "custom") mode = "8g";
                string res = FirstToken(cbResolution.SelectedItem.ToString());
                string upscaler = FirstToken(cbUpscaler.SelectedItem.ToString());
                string scale = FirstToken(cbScale.SelectedItem.ToString());
                string rtHost = FirstToken(cbRtHost.SelectedItem.ToString());
                string vrs = FirstToken(cbVrs.SelectedItem.ToString());
                string fg = FirstToken(cbFg.SelectedItem.ToString());
                string qual = FirstToken(cbQuality.SelectedItem.ToString());
                string shd = FirstToken(cbShadows.SelectedItem.ToString());
                string async = FirstToken(cbAsync.SelectedItem.ToString());
                string fps = FirstToken(cbFpsCap.SelectedItem.ToString());
                string streamMb = FirstToken(cbStreamBudget.SelectedItem.ToString());
                string prompts = FirstToken(cbPrompts.SelectedItem.ToString());
                string lang = FirstToken(cbLang.SelectedItem.ToString());

                // Apply real GPU & settings.ini options
                settings["resolution"] = res;
                settings["frame_rate"] = fps;
                settings["desired_fps"] = fps == "0" ? "60" : fps;
                settings["upscaler"] = upscaler;
                settings["upscaler_mode"] = "balanced";
                settings["upscaler_sharpening"] = "0.3";
                settings["frame_generation"] = fg;
                settings["language"] = lang;
                settings["vrs_enabled"] = vrs == "off" ? "off" : "on";
                settings["async_compute_enabled"] = async;
                settings["transfer_queues_enabled"] = "on";
                settings["global_illumination_quality"] = qual;
                settings["lighting_quality"] = qual;
                settings["reflection_quality"] = qual;
                settings["volumetrics_quality"] = qual;
                settings["volumetrics_lighting_quality"] = qual;
                settings["volumetrics_raymarch_resolution_unclamped"] = "off";
                settings["water_quality"] = qual;
                settings["water_lighting_quality"] = qual;
                settings["water_simulation_quality"] = qual;
                settings["water_tessellation_quality"] = qual;
                settings["water_reflection_res_x"] = "256";
                settings["water_reflection_res_y"] = "128";
                settings["water_reflection_ssr"] = "off";
                settings["directional_shadow_quality"] = shd;
                settings["local_shadow_quality"] = shd;
                settings["shadow_soft_shadows"] = shd;
                settings["shadow_grass_shadows"] = "low";
                settings["shadow_long_shadows"] = "off";
                settings["shadow_particle_shadows"] = "off";
                settings["rt_directional_shadows"] = rtHost == "1" ? shd : "low";
                settings["rt_local_shadows"] = rtHost == "1" ? shd : "low";
                settings["rt_lod_light_shadows"] = "off";
                settings["rt_dynamic_shadows"] = "off";
                settings["ssro_sample_count"] = "1";
                settings["tree_tessellation_enabled"] = "off";
                settings["small_cull_threshold"] = "2";
                settings["grass_lod"] = "0.5";
                settings["object_detail_distance"] = "0.75";
                settings["directional_screen_space_shadow_quality"] = "1";
                settings["world_height_shadow_quality"] = "1";
                settings["imposter_quality"] = "low";
                settings["deepsurface_quality"] = "low";
                settings["alpha_transmission"] = "low";
                settings["pom_quality"] = "low";
                settings["hair_simulation_quality"] = "low";
                settings["texture_detail"] = mode == "6g" ? "2 levels down" : "1 level down";
                settings["taa"] = "2";
                settings["motion_blur"] = "off";

                WriteIni(settingsIniPath, settings);

                // Write options.ini
                File.WriteAllText(optionsIniPath, string.Format(
                    "frame_rate = {0}\r\nstream_budget = {1}\r\nfsr_fg_version = 3.1\r\n",
                    fps == "0" ? "60" : fps, streamMb), Encoding.UTF8);

                // Write menu.ini overrides for launcher options
                var menuIni = File.Exists(menuIniPath) ? ParseIni(menuIniPath) : new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
                menuIni["rt_host"] = rtHost;
                menuIni["low_vram"] = mode;
                menuIni["prompts"] = prompts;
                menuIni["keyboard_driving"] = chkKbDriving.Checked ? "1" : "0";
                menuIni["stream_budget"] = streamMb;
                WriteIni(menuIniPath, menuIni);

                lblStatus.Text = "Guardado OK.";

                if (launch)
                {
                    StartGame(mode, res, scale, rtHost, vrs, fg, fps, streamMb, prompts);
                }
            }
            catch (Exception ex)
            {
                MessageBox.Show("Error al guardar o iniciar: " + ex.Message, "LowVRAM Launcher", MessageBoxButtons.OK, MessageBoxIcon.Error);
            }
        }

        private void StartGame(string mode, string res, string scale, string rtHost, string vrs, string fg, string fps, string streamMb, string prompts)
        {
            string gameDirFile = Path.Combine(baseDir, "game-dir.txt");
            if (!File.Exists(gameDirFile))
            {
                MessageBox.Show("Falta game-dir.txt en " + baseDir, "Error", MessageBoxButtons.OK, MessageBoxIcon.Error);
                return;
            }
            string gameDir = File.ReadAllLines(gameDirFile)[0].Trim();
            string titleExe = Path.Combine(gameDir, "game_scarlett_master.exe");
            string larpExe = Path.Combine(binDir, "larp.exe");
            if (!File.Exists(titleExe) || !File.Exists(larpExe))
            {
                MessageBox.Show("No se encontró game_scarlett_master.exe o larp.exe.", "Error", MessageBoxButtons.OK, MessageBoxIcon.Error);
                return;
            }

            Directory.CreateDirectory(Path.Combine(baseDir, "logs"));
            Directory.CreateDirectory(Path.Combine(baseDir, "cache"));

            var psi = new ProcessStartInfo
            {
                FileName = larpExe,
                WorkingDirectory = baseDir,
                UseShellExecute = false
            };

            string cardBudget = mode == "6g" ? "5120" : (mode == "8g" ? "8192" : "");
            var args = new List<string> { "run", "\"" + titleExe + "\"", "--execute" };
            if (chkSeriesS.Checked) { args.Add("--console"); args.Add("series-s"); }
            args.Add("--stream-budget"); args.Add(streamMb);
            if (!string.IsNullOrEmpty(cardBudget)) { args.Add("--card-budget"); args.Add(cardBudget); }
            args.Add("--");
            if (chkSkipIntro.Checked) args.Add("-skipToIIS");
            psi.Arguments = string.Join(" ", args);

            psi.EnvironmentVariables["LARP_CACHE_DIR"] = Path.Combine(baseDir, "cache");
            psi.EnvironmentVariables["LARP_DATA_DIR"] = Path.Combine(baseDir, "data");
            psi.EnvironmentVariables["LARP_DLSS_PATH"] = Path.Combine(binDir, "dlss");
            psi.EnvironmentVariables["LARP_FSR_PATH"] = Path.Combine(binDir, "fsr");
            psi.EnvironmentVariables["LARP_FSR_VERSION"] = "3.1";
            psi.EnvironmentVariables["LARP_FSR_FG_VERSION"] = "3.1";
            psi.EnvironmentVariables["LARP_RESOLUTION"] = res;
            psi.EnvironmentVariables["LARP_UPSCALER_SCALE"] = scale;
            psi.EnvironmentVariables["LARP_FRAME_RATE"] = fps;
            psi.EnvironmentVariables["LARP_FRAME_GENERATION"] = fg;
            psi.EnvironmentVariables["LARP_RT"] = rtHost;
            psi.EnvironmentVariables["LARP_VRS"] = vrs;
            psi.EnvironmentVariables["LARP_LOW_VRAM"] = mode;
            psi.EnvironmentVariables["LARP_TEXHEAP_MB"] = mode == "6g" ? "16" : "32";
            psi.EnvironmentVariables["LARP_PRELOAD_THREADS"] = "6";
            psi.EnvironmentVariables["LARP_PROMPTS"] = prompts;
            psi.EnvironmentVariables["LARP_KEEP_GAME_TAA"] = "1";
            psi.EnvironmentVariables["LARP_CARD_TIMES"] = "1";
            psi.EnvironmentVariables["LARP_ANTILAG2"] = "0";
            psi.EnvironmentVariables["LARP_FG_HUDLESS"] = "0";
            psi.EnvironmentVariables["LARP_FSR_FG_PROXY"] = "0";
            psi.EnvironmentVariables["LARP_DS_TRIGGERS"] = "1";
            psi.EnvironmentVariables["LARP_HEAP_NONUNIFORM"] = "default,3e7c51f5a390d0f0";
            psi.EnvironmentVariables["LARP_OWNED_SLAB"] = "0";
            psi.EnvironmentVariables["LARP_TRAINER"] = "0";

            // Redirect stdout and stderr into play.log so all telemetry & startup lines are in one file
            string bat = Path.Combine(baseDir, "logs", "_launch_from_ui.cmd");
            File.WriteAllText(bat, "@echo off\r\n\"" + larpExe + "\" " + psi.Arguments + " > \"" + playLogPath + "\" 2>&1\r\n");

            var runPsi = new ProcessStartInfo
            {
                FileName = "cmd.exe",
                Arguments = "/c \"" + bat + "\"",
                WorkingDirectory = baseDir,
                UseShellExecute = false,
                CreateNoWindow = true
            };
            foreach (System.Collections.DictionaryEntry env in psi.EnvironmentVariables)
            {
                runPsi.EnvironmentVariables[env.Key.ToString()] = env.Value.ToString();
            }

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
                    {
                        lineList.AddRange(sr.ReadToEnd().Split(new[] { "\r\n", "\n" }, StringSplitOptions.RemoveEmptyEntries));
                    }
                }
                if (lineList.Count == 0)
                {
                    lblBottleneck.Text = "Sin play.log todavía";
                    return;
                }
                string[] lines = lineList.ToArray();

                string lastTele = lines.LastOrDefault(l => l.Contains("[TELEMETRY]"));
                string lastFrame = lines.LastOrDefault(l => l.Contains("draws/frame"));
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
                else if (lastFrame != null)
                {
                    var m = Regex.Match(lastFrame, @"([0-9.]+) fps,\s*([0-9.]+) ms/frame \(([0-9.]+) ms preparing.*?\),\s*([0-9]+) draws/frame.*about (\d+%) busy");
                    if (m.Success)
                    {
                        lblFps.Text = m.Groups[1].Value + " FPS";
                        lblFrametime.Text = m.Groups[2].Value + " ms  |  CPU " + m.Groups[3].Value + " ms";
                        lblGpuBusy.Text = m.Groups[5].Value + "  |  " + m.Groups[4].Value + " draws";
                        lblBottleneck.Text = "GPU-BOUND";
                    }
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
                lblGpuUpload.Text = gpuUpload != null ? "ACTIVO (Zero-Copy In-Place)" : "No detectado aún";
            }
            catch { }
        }

        private void LaunchTrainer()
        {
            string trainer = @"C:\Users\Administrator\Downloads\GTAVI_ViceTrainer\GTAVI_ViceTrainer.exe";
            if (File.Exists(trainer)) Process.Start(trainer);
            else MessageBox.Show("No se encontró ViceTrainer en " + trainer);
        }

        private void OpenPlayLog()
        {
            if (File.Exists(playLogPath)) Process.Start("notepad.exe", playLogPath);
            else MessageBox.Show("Aún no existe " + playLogPath);
        }

        private static string FirstToken(string s)
        {
            if (string.IsNullOrEmpty(s)) return "";
            return s.Split(new[] { ' ' }, StringSplitOptions.RemoveEmptyEntries)[0].Trim();
        }

        private static void SelectStartsWith(ComboBox cb, string prefix)
        {
            for (int i = 0; i < cb.Items.Count; i++)
            {
                if (cb.Items[i].ToString().StartsWith(prefix, StringComparison.OrdinalIgnoreCase))
                {
                    cb.SelectedIndex = i;
                    return;
                }
            }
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
                string k = line.Substring(0, eq).Trim();
                string v = line.Substring(eq + 1).Split(new[] { ';', '#' })[0].Trim();
                dict[k] = v;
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
