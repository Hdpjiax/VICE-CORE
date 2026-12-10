// ============================================================================
// VICE TRAINER v3.1 — Graphical Windows Installer (Universal, Any PC)
// Embeds ViceTrainer.exe (which embeds GTAVI_ModCore.dll) + Guide + Icon.
// Creates Desktop & Start Menu shortcuts without requiring Admin UAC.
// ============================================================================

using System;
using System.Diagnostics;
using System.IO;
using System.Reflection;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Imaging;

[assembly: AssemblyTitle("Instalador de VICE TRAINER v3.1 (GTA VI Universal Mod Menu)")]
[assembly: AssemblyDescription("Instala VICE TRAINER v3.1 en cualquier PC con Windows 10/11")]
[assembly: AssemblyProduct("VICE TRAINER Setup")]
[assembly: AssemblyVersion("3.1.0.0")]
[assembly: AssemblyFileVersion("3.1.0.0")]

namespace ViceTrainerSetup
{
    public class SetupWindow : Window
    {
        private TextBox _txtPath;
        private CheckBox _chkDesktop;
        private CheckBox _chkStartMenu;
        private CheckBox _chkLaunch;
        private TextBlock _lblStatus;
        private Button _btnInstall;

        public SetupWindow()
        {
            Title = "Instalador — VICE TRAINER v3.1";
            Width = 500;
            Height = 400;
            WindowStartupLocation = WindowStartupLocation.CenterScreen;
            WindowStyle = WindowStyle.None;
            AllowsTransparency = true;
            Background = Brushes.Transparent;
            ResizeMode = ResizeMode.NoResize;

            TryLoadIcon();
            BuildUi();
        }

        private void TryLoadIcon()
        {
            try
            {
                using (var s = Assembly.GetExecutingAssembly().GetManifestResourceStream("ViceTrainer.ico"))
                {
                    if (s != null)
                        Icon = BitmapFrame.Create(s, BitmapCreateOptions.None, BitmapCacheOption.OnLoad);
                }
            }
            catch { }
        }

        private void BuildUi()
        {
            var outer = new Border
            {
                CornerRadius = new CornerRadius(12),
                BorderThickness = new Thickness(1.5),
                BorderBrush = new SolidColorBrush(Color.FromRgb(236, 36, 132)),
                Background = new SolidColorBrush(Color.FromRgb(11, 13, 24)),
                Effect = new System.Windows.Media.Effects.DropShadowEffect { BlurRadius = 24, ShadowDepth = 4, Opacity = 0.75, Color = Colors.Black }
            };

            var root = new StackPanel();
            outer.Child = root;

            // Header Banner
            var hdr = new Border
            {
                CornerRadius = new CornerRadius(11, 11, 0, 0),
                Padding = new Thickness(18, 14, 14, 14),
                Background = new LinearGradientBrush(Color.FromRgb(236, 36, 132), Color.FromRgb(109, 40, 217), 15),
                Cursor = Cursors.SizeAll
            };
            hdr.MouseLeftButtonDown += (s, e) => { if (e.ButtonState == MouseButtonState.Pressed) DragMove(); };

            var hGrid = new Grid();
            hGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            hGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            var hLeft = new StackPanel();
            hLeft.Children.Add(new TextBlock
            {
                Text = "VICE TRAINER  v3.1",
                FontFamily = new FontFamily("Segoe UI Black"),
                FontSize = 24,
                Foreground = Brushes.White
            });
            hLeft.Children.Add(new TextBlock
            {
                Text = "INSTALADOR UNIVERSAL PARA GTA VI  ·  CUALQUIER PORT (LARP / JAXE / MINIXS)",
                FontFamily = new FontFamily("Segoe UI Semibold"),
                FontSize = 10,
                Foreground = new SolidColorBrush(Color.FromArgb(230, 255, 255, 255))
            });
            Grid.SetColumn(hLeft, 0);
            hGrid.Children.Add(hLeft);

            var btnX = new Button
            {
                Content = "✕",
                Width = 26,
                Height = 24,
                Background = new SolidColorBrush(Color.FromArgb(90, 0, 0, 0)),
                Foreground = Brushes.White,
                BorderThickness = new Thickness(0),
                Cursor = Cursors.Hand,
                VerticalAlignment = VerticalAlignment.Top
            };
            btnX.Click += (s, e) => Close();
            Grid.SetColumn(btnX, 1);
            hGrid.Children.Add(btnX);
            hdr.Child = hGrid;
            root.Children.Add(hdr);

            // Body
            var body = new StackPanel { Margin = new Thickness(20, 16, 20, 16) };

            body.Children.Add(new TextBlock
            {
                Text = "Incluye ejecutable autónomo con GTAVI_ModCore.dll integrado (auto-inyección universal), skinchange guardado sin invisibilidad, 6,300+ prendas, taller móvil y garaje personal.",
                FontSize = 12,
                Foreground = new SolidColorBrush(Color.FromRgb(203, 213, 225)),
                TextWrapping = TextWrapping.Wrap,
                Margin = new Thickness(0, 0, 0, 14)
            });

            body.Children.Add(new TextBlock
            {
                Text = "CARPETA DE INSTALACIÓN",
                FontFamily = new FontFamily("Segoe UI Bold"),
                FontSize = 10.5,
                Foreground = new SolidColorBrush(Color.FromRgb(244, 114, 182)),
                Margin = new Thickness(0, 0, 0, 5)
            });

            string defaultDir = Path.Combine(
                Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
                "Programs",
                "ViceTrainer"
            );
            _txtPath = new TextBox
            {
                Text = defaultDir,
                Background = new SolidColorBrush(Color.FromRgb(19, 23, 38)),
                Foreground = Brushes.White,
                BorderBrush = new SolidColorBrush(Color.FromRgb(71, 85, 105)),
                BorderThickness = new Thickness(1),
                Padding = new Thickness(9, 6, 9, 6),
                FontSize = 12,
                Margin = new Thickness(0, 0, 0, 14)
            };
            body.Children.Add(_txtPath);

            _chkDesktop = MakeCheck("Crear acceso directo en el Escritorio (con icono)", true);
            _chkStartMenu = MakeCheck("Crear acceso directo en el Menú Inicio", true);
            _chkLaunch = MakeCheck("Abrir VICE TRAINER al finalizar", true);
            body.Children.Add(_chkDesktop);
            body.Children.Add(_chkStartMenu);
            body.Children.Add(_chkLaunch);

            _lblStatus = new TextBlock
            {
                Text = "Listo para instalar (no requiere permisos de administrador).",
                FontSize = 11.5,
                Foreground = new SolidColorBrush(Color.FromRgb(148, 163, 184)),
                Margin = new Thickness(0, 12, 0, 12)
            };
            body.Children.Add(_lblStatus);

            var btnRow = new StackPanel { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Right };
            var btnCancel = new Button
            {
                Content = "Cancelar",
                Width = 96,
                Height = 34,
                Margin = new Thickness(0, 0, 10, 0),
                Background = new SolidColorBrush(Color.FromRgb(30, 41, 59)),
                Foreground = Brushes.White,
                BorderThickness = new Thickness(0),
                Cursor = Cursors.Hand
            };
            btnCancel.Click += (s, e) => Close();

            _btnInstall = new Button
            {
                Content = "INSTALAR AHORA",
                Width = 165,
                Height = 34,
                Background = new LinearGradientBrush(Color.FromRgb(236, 36, 132), Color.FromRgb(139, 92, 246), 0),
                Foreground = Brushes.White,
                FontFamily = new FontFamily("Segoe UI Bold"),
                BorderThickness = new Thickness(0),
                Cursor = Cursors.Hand
            };
            _btnInstall.Click += OnInstallClick;

            btnRow.Children.Add(btnCancel);
            btnRow.Children.Add(_btnInstall);
            body.Children.Add(btnRow);

            root.Children.Add(body);
            Content = outer;
        }

        private CheckBox MakeCheck(string label, bool isChecked)
        {
            return new CheckBox
            {
                Content = label,
                IsChecked = isChecked,
                Foreground = new SolidColorBrush(Color.FromRgb(226, 232, 240)),
                FontSize = 12,
                Margin = new Thickness(0, 3, 0, 3),
                Cursor = Cursors.Hand
            };
        }

        private static void ExtractResource(string name, string destPath)
        {
            using (var s = Assembly.GetExecutingAssembly().GetManifestResourceStream(name))
            {
                if (s == null) throw new Exception("Recurso no encontrado: " + name);
                using (var fs = File.Create(destPath)) s.CopyTo(fs);
            }
        }

        private static void CreateShortcut(string lnkPath, string targetExe, string workDir, string iconPath, string desc)
        {
            try
            {
                Type shellType = Type.GetTypeFromProgID("WScript.Shell");
                dynamic shell = Activator.CreateInstance(shellType);
                dynamic sc = shell.CreateShortcut(lnkPath);
                sc.TargetPath = targetExe;
                sc.WorkingDirectory = workDir;
                sc.IconLocation = iconPath + ",0";
                sc.Description = desc;
                sc.Save();
            }
            catch { }
        }

        private void OnInstallClick(object sender, RoutedEventArgs e)
        {
            try
            {
                string dir = (_txtPath.Text ?? "").Trim();
                if (string.IsNullOrEmpty(dir)) return;

                _btnInstall.IsEnabled = false;
                _lblStatus.Text = "Instalando VICE TRAINER v3.1...";
                _lblStatus.Foreground = new SolidColorBrush(Color.FromRgb(56, 189, 248));

                foreach (var p in Process.GetProcessesByName("ViceTrainer")) { try { p.Kill(); } catch { } }
                Directory.CreateDirectory(dir);

                string exePath = Path.Combine(dir, "ViceTrainer.exe");
                string icoPath = Path.Combine(dir, "ViceTrainer.ico");
                string mdPath = Path.Combine(dir, "GUIA_GTAVI_Y_MODMENU.md");

                ExtractResource("ViceTrainer.exe", exePath);
                ExtractResource("ViceTrainer.ico", icoPath);
                ExtractResource("GUIA_GTAVI_Y_MODMENU.md", mdPath);

                // Clean uninstaller
                string uninst = Path.Combine(dir, "Desinstalar.cmd");
                File.WriteAllText(uninst,
                    "@echo off\r\n" +
                    "taskkill /F /IM ViceTrainer.exe >nul 2>&1\r\n" +
                    "del /Q \"%USERPROFILE%\\Desktop\\VICE TRAINER (GTA VI).lnk\" >nul 2>&1\r\n" +
                    "del /Q \"%APPDATA%\\Microsoft\\Windows\\Start Menu\\Programs\\VICE TRAINER (GTA VI).lnk\" >nul 2>&1\r\n" +
                    "echo VICE TRAINER desinstalado. Tus partidas/skins en %%LOCALAPPDATA%%\\GTAVI_ModMenu se conservaron.\r\n" +
                    "pause\r\n"
                );

                if (_chkDesktop.IsChecked == true)
                {
                    string desk = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), "VICE TRAINER (GTA VI).lnk");
                    CreateShortcut(desk, exePath, dir, icoPath, "VICE TRAINER v3.1 — GTA VI Universal Mod Menu");
                }
                if (_chkStartMenu.IsChecked == true)
                {
                    string sm = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Programs), "VICE TRAINER (GTA VI).lnk");
                    CreateShortcut(sm, exePath, dir, icoPath, "VICE TRAINER v3.1 — GTA VI Universal Mod Menu");
                }

                _lblStatus.Text = "✔ ¡Instalación completada con éxito!";
                _lblStatus.Foreground = new SolidColorBrush(Color.FromRgb(74, 222, 128));

                if (_chkLaunch.IsChecked == true)
                {
                    Process.Start(new ProcessStartInfo(exePath) { WorkingDirectory = dir, UseShellExecute = true });
                }

                MessageBox.Show("VICE TRAINER v3.1 se instaló correctamente en:\n" + dir + "\n\nAbre el juego con cualquier port y presiona F1 / F4 / Insert.", "Instalación completada", MessageBoxButton.OK, MessageBoxImage.Information);
                Close();
            }
            catch (Exception ex)
            {
                _btnInstall.IsEnabled = true;
                _lblStatus.Text = "Error: " + ex.Message;
                _lblStatus.Foreground = new SolidColorBrush(Color.FromRgb(248, 113, 113));
            }
        }

        [STAThread]
        public static void Main()
        {
            var app = new Application();
            app.Run(new SetupWindow());
        }
    }
}
