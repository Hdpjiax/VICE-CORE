// ============================================================================
// GTA VI — VICE TRAINER (Universal Mod Menu v3.0)
// Port-agnostic GTA Trainer UI (Menyoo / Rampage / Stand style)
// Works with ANY GTA VI PC port (larp-amd, larpcity/larp, jaxe, MiniXS, etc.)
// via GTAVI_ModCore.dll (auto-loaded from mods\ or auto-injected at runtime).
// Keyboard (F1, Arrows/Numpad, Enter, Backspace) + Mouse only (zero gamepad touch).
// ============================================================================

using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.IO.MemoryMappedFiles;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Text;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;

[assembly: AssemblyTitle("VICE TRAINER — GTA VI Universal Mod Menu")]
[assembly: AssemblyDescription("Universal GTA VI PC Trainer (compatible con larp, LarpCity, jaxe, MiniXS)")]
[assembly: AssemblyProduct("VICE TRAINER v3.1")]
[assembly: AssemblyVersion("3.1.0.0")]
[assembly: AssemblyFileVersion("3.1.0.0")]

namespace GTAVIViceTrainer
{
    static class Cmd
    {
        public const uint HEAL_NOW = 1;
        public const uint GIVE_ARMOR = 2;
        public const uint GIVE_CASH = 3;
        public const uint SET_WANTED = 4;
        public const uint CLEAR_WANTED = 5;
        public const uint TELEPORT_TO = 6;
        public const uint TELEPORT_WAYPOINT = 7;
        public const uint SET_CLOCK = 8;
        public const uint SPAWN_VEHICLE_HASH = 9;
        public const uint REPAIR_VEHICLE = 10;
        public const uint FLIP_VEHICLE = 11;
        public const uint BOOST_VEHICLE = 12;
        public const uint TOGGLE_ENGINE = 13;
        public const uint GIVE_WEAPON_HASH = 14;
        public const uint SWAP_CHARACTER = 15;
        public const uint STRIP_ALL_OUTFIT = 16;
        public const uint RESTORE_OUTFIT = 17;
        public const uint SAVE_OUTFIT = 18;
        public const uint APPLY_SAVED_OUTFIT = 19;
        public const uint GIVE_ALL_WEAPONS = 22;
        public const uint WEAR_APPAREL_ITEM = 23;
        public const uint STRIP_OUTFIT_ITEM = 24;
        public const uint CLONE_NEAREST_NPC_OUTFIT = 25;
        public const uint EXPORT_WORN_OUTFIT = 26;
        public const uint REGISTER_PERSONAL_VEH = 29;
        public const uint SUMMON_PERSONAL_VEH = 30;
        public const uint APPLY_TUNE_PRESET = 31;
        public const uint VEH_SUPER_NITRO = 32;
        public const uint BECOME_NEAREST_NPC = 33;
        public const uint RESTORE_BASE_LOOK = 34;
    }

    [StructLayout(LayoutKind.Sequential, Pack = 1)]
    unsafe struct IpcBlock
    {
        public uint magic;
        public uint version;
        public uint game_heartbeat;
        public uint ext_heartbeat;

        public byte in_world;
        public byte in_vehicle;
        public byte engine_on;
        public byte wp_set;
        public float health;
        public float max_health;
        public float pos_x;
        public float pos_y;
        public float pos_z;
        public float wp_x;
        public float wp_y;
        public uint cash;
        public uint armor_items;
        public uint wanted;
        public uint clock_hour;
        public uint clock_min;
        public float fps;
        public uint veh_count;
        public uint weap_count;
        public uint outfit_count;
        public fixed byte status_msg[128];

        public uint toggles_seq;
        public byte god_mode;
        public byte infinite_armor;
        public byte infinite_stamina;
        public byte no_ragdoll;
        public byte never_wanted;
        public byte infinite_ammo;
        public byte no_reload;
        public byte unlimited_carry;
        public byte noclip;
        public byte freeze_clock;
        public byte vehicle_invincible;
        public byte vehicle_auto_repair;
        public uint run_speed_idx;
        public uint super_jump_idx;
        public uint noclip_speed_idx;
        public uint vehicle_power_idx;

        public uint cmd_seq;
        public uint cmd_id;
        public uint _pad_cmd;
        public ulong arg_u64;
        public uint arg_u32;
        public uint arg_u32_b;
        public fixed float arg_f32[4];
        public fixed byte arg_str[64];
    }

    static class Native
    {
        [DllImport("user32.dll")] public static extern bool RegisterHotKey(IntPtr hWnd, int id, uint fsModifiers, uint vk);
        [DllImport("user32.dll")] public static extern bool UnregisterHotKey(IntPtr hWnd, int id);
        [DllImport("user32.dll")] public static extern short GetAsyncKeyState(int vKey);

        [DllImport("kernel32.dll", SetLastError = true)]
        public static extern IntPtr OpenProcess(uint dwDesiredAccess, bool bInheritHandle, int dwProcessId);
        [DllImport("kernel32.dll", SetLastError = true)]
        public static extern IntPtr VirtualAllocEx(IntPtr hProcess, IntPtr lpAddress, UIntPtr dwSize, uint flAllocationType, uint flProtect);
        [DllImport("kernel32.dll", SetLastError = true)]
        public static extern bool WriteProcessMemory(IntPtr hProcess, IntPtr lpBaseAddress, byte[] lpBuffer, UIntPtr nSize, out UIntPtr lpNumberOfBytesWritten);
        [DllImport("kernel32.dll", CharSet = CharSet.Ansi, SetLastError = true)]
        public static extern IntPtr GetProcAddress(IntPtr hModule, string procName);
        [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        public static extern IntPtr GetModuleHandle(string lpModuleName);
        [DllImport("kernel32.dll", SetLastError = true)]
        public static extern IntPtr CreateRemoteThread(IntPtr hProcess, IntPtr lpThreadAttributes, UIntPtr dwStackSize, IntPtr lpStartAddress, IntPtr lpParameter, uint dwCreationFlags, IntPtr lpThreadId);
        [DllImport("kernel32.dll", SetLastError = true)]
        public static extern bool CloseHandle(IntPtr hObject);
        [DllImport("kernel32.dll", SetLastError = true)]
        public static extern uint WaitForSingleObject(IntPtr hHandle, uint dwMilliseconds);
    }

    class CatalogItem
    {
        public ulong Hash;
        public uint TypeHash;
        public string Name = "";
        public string Extra = "";
    }

    class GarageEntry
    {
        public ulong Hash;
        public string Alias = "";
        public uint PowerPct = 150;
        public bool Invincible = true;
        public bool AutoRepair = true;
    }

    enum MenuItemKind { Submenu, Action, Toggle, Selector, Divider }

    class TrainerItem
    {
        public string Label = "";
        public string Desc = "";
        public string Icon = "";
        public MenuItemKind Kind = MenuItemKind.Action;
        public Func<bool> GetBool;
        public Action<bool> SetBool;
        public Func<string> GetValue;
        public Action<int> OnStep; // -1 left, +1 right
        public Action OnActivate;
        public string TargetMenuId;
    }

    class TrainerPage
    {
        public string Id = "";
        public string Title = "";
        public List<TrainerItem> Items = new List<TrainerItem>();
        public int SelectedIndex = 0;
        public bool HasSearch = false;
        public string SearchHint = "";
    }

    public class TrainerWindow : Window
    {
        private const int HOTKEY_F1 = 9001;
        private const int HOTKEY_INS = 9003;

        class HotkeyBinding
        {
            public string Id;
            public string Label;
            public string Desc;
            public int Vk;
            public Action Trigger;
        }

        private readonly List<HotkeyBinding> _hotkeys = new List<HotkeyBinding>();
        private static readonly int[] _hkVks = new[] { 0, 0x71, 0x72, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x7A, 0x7B, 0x67, 0x69, 0x61, 0x63, 0x2E };
        private static readonly string[] _hkNames = new[] { "Off", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F11", "F12", "Num7", "Num9", "Num1", "Num3", "Supr" };

        // Themes
        struct ThemePalette
        {
            public string Name;
            public Color Accent1;
            public Color Accent2;
            public Color Border;
            public Color Highlight1;
            public Color Highlight2;
        }

        private static readonly ThemePalette[] Themes = new[]
        {
            new ThemePalette { Name = "Vice Neón", Accent1 = Color.FromRgb(236, 36, 132), Accent2 = Color.FromRgb(124, 58, 237), Border = Color.FromRgb(236, 36, 132), Highlight1 = Color.FromRgb(225, 29, 116), Highlight2 = Color.FromRgb(139, 92, 246) },
            new ThemePalette { Name = "Cian Cyber", Accent1 = Color.FromRgb(6, 182, 212), Accent2 = Color.FromRgb(37, 99, 235), Border = Color.FromRgb(34, 211, 238), Highlight1 = Color.FromRgb(8, 145, 178), Highlight2 = Color.FromRgb(37, 99, 235) },
            new ThemePalette { Name = "Rojo Rampage", Accent1 = Color.FromRgb(220, 38, 38), Accent2 = Color.FromRgb(153, 27, 27), Border = Color.FromRgb(239, 68, 68), Highlight1 = Color.FromRgb(220, 38, 38), Highlight2 = Color.FromRgb(127, 29, 29) },
            new ThemePalette { Name = "Minimal Oscuro", Accent1 = Color.FromRgb(51, 65, 85), Accent2 = Color.FromRgb(30, 41, 59), Border = Color.FromRgb(100, 116, 139), Highlight1 = Color.FromRgb(71, 85, 105), Highlight2 = Color.FromRgb(51, 65, 85) },
        };

        private int _themeIdx = 0;
        private int _opacityIdx = 0;
        private readonly double[] _opacities = new[] { 0.94, 0.84, 0.74, 1.0 };
        private bool _dockRight = false;

        // IPC & Injector state
        private MemoryMappedFile _mmf;
        private MemoryMappedViewAccessor _acc;
        private bool _connected = false;
        private uint _lastGameHb = 0;
        private int _staleTicks = 0;
        private uint _extHb = 1;
        private uint _cmdSeq = 1;
        private uint _togglesSeq = 1;
        private string _detectedPort = "Buscando juego...";
        private int _injectedPid = -1;
        private DateTime _lastInjectTry = DateTime.MinValue;
        private string _lastStatusMsg = "";

        // Toggles mirrored to IPC
        private bool _godMode, _infArmor, _infStamina, _noRagdoll, _neverWanted;
        private bool _infAmmo, _noReload, _unlimCarry, _noclip, _freezeClock;
        private bool _vehInv, _vehAutoRep;
        private uint _runSpeedIdx = 0, _superJumpIdx = 0, _noclipSpeedIdx = 1, _vehPowerIdx = 0;

        // Selectors
        private int _wantedIdx = 0;
        private int _cashIdx = 1;
        private int _clockHour = 12;
        private int _apparelCatIdx = 0;
        private int _vehCatIdx = 0;
        private int _weapCatIdx = 0;
        private readonly string[] _apparelCats = new[] { "Todas", "Prendas", "Calzado", "Cabello", "Barba", "Accesorios", "Otros" };
        private readonly string[] _vehCats = new[] { "Todos", "Super / Hyper", "Deportivos", "Clásicos", "Muscle", "Sedanes / Coupes", "SUVs / 4x4", "Motos / Bicis", "Emergencia / Policía", "Aéreos", "Barcos", "Camiones / Servicio", "Otros" };
        private readonly string[] _weapCats = new[] { "Todas", "Pistolas", "Subfusiles (SMG)", "Rifles / Fusiles", "Escopetas", "Francotiradores", "Pesadas", "Explosivos / Arrojadizos", "Cuerpo a Cuerpo", "Especiales" };
        private readonly string[] _runLabels = new[] { "1.0x", "1.35x", "1.75x", "2.25x", "3.0x" };
        private readonly string[] _jumpLabels = new[] { "Off", "Alto", "Mega", "Luna" };
        private readonly string[] _noclipLabels = new[] { "Lento", "Normal", "Rápido", "Turbo" };
        private readonly string[] _powerLabels = new[] { "Normal (0%)", "+50% Sport", "+100% Pro" };
        private readonly uint[] _cashSteps = new uint[] { 10000, 100000, 1000000, 5000000 };
        private readonly string[] _cashLabels = new[] { "$10K", "$100K", "$1M", "$5M" };

        // Catalogs
        private List<CatalogItem> _vehicles = new List<CatalogItem>();
        private List<CatalogItem> _weapons = new List<CatalogItem>();
        private List<CatalogItem> _apparel = new List<CatalogItem>();
        private List<CatalogItem> _worn = new List<CatalogItem>();
        private List<GarageEntry> _garage = new List<GarageEntry>();
        private DateTime _lastCatalogLoad = DateTime.MinValue;

        // Navigation stack
        private readonly Stack<TrainerPage> _navStack = new Stack<TrainerPage>();
        private TrainerPage _currentPage;
        private string _searchQuery = "";
        private string _toastText = "";
        private DateTime _toastUntil = DateTime.MinValue;

        // UI Elements
        private Border _rootBorder;
        private Border _headerBanner;
        private TextBlock _lblConnBadge;
        private TextBlock _lblBreadcrumb;
        private Button _btnBack;
        private TextBlock _lblCounter;
        private TextBlock _lblTelemetry;
        private Border _searchWrap;
        private TextBox _txtSearch;
        private StackPanel _menuList;
        private ScrollViewer _menuScroll;
        private Border _toastBanner;
        private TextBlock _lblToast;
        private TextBlock _lblDesc;
        private Button _pillGod, _pillCops;

        // Keyboard poll for global arrow/enter/backspace when trainer is visible
        private readonly Dictionary<int, bool> _prevKeys = new Dictionary<int, bool>();

        public TrainerWindow()
        {
            Title = "VICE TRAINER · GTA VI Universal Mod Menu";
            Width = 376;
            MaxHeight = 680;
            SizeToContent = SizeToContent.Height;
            WindowStyle = WindowStyle.None;
            AllowsTransparency = true;
            Background = Brushes.Transparent;
            Topmost = true;
            ShowInTaskbar = true;
            Left = 24;
            Top = 24;

            TryLoadEmbeddedIcon();
            EnsureEmbeddedCoreDll();
            BuildUi();
            InitHotkeys();
            ReloadCatalogs();
            PushPage(BuildMainPage());

            SourceInitialized += OnSourceInitialized;
            Closing += (s, e) =>
            {
                var h = new WindowInteropHelper(this).Handle;
                Native.UnregisterHotKey(h, HOTKEY_F1);
                Native.UnregisterHotKey(h, HOTKEY_INS);
            };

            var timer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(50) };
            timer.Tick += OnTick;
            timer.Start();
        }

        private string DataDir
        {
            get
            {
                var d = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "GTAVI_ModMenu");
                Directory.CreateDirectory(d);
                return d;
            }
        }

        private void OnSourceInitialized(object sender, EventArgs e)
        {
            var h = new WindowInteropHelper(this).Handle;
            Native.RegisterHotKey(h, HOTKEY_F1, 0, 0x70); // F1
            Native.RegisterHotKey(h, HOTKEY_INS, 0, 0x2D); // Insert
            HwndSource.FromHwnd(h).AddHook(WndProc);
        }

        private IntPtr WndProc(IntPtr hwnd, int msg, IntPtr wParam, IntPtr lParam, ref bool handled)
        {
            if (msg == 0x0312) // WM_HOTKEY
            {
                int id = wParam.ToInt32();
                if (id == HOTKEY_F1 || id == HOTKEY_INS)
                {
                    if (Visibility == Visibility.Visible) Visibility = Visibility.Hidden;
                    else { Visibility = Visibility.Visible; Topmost = true; }
                    handled = true;
                }
            }
            return IntPtr.Zero;
        }

        private void BuildUi()
        {
            _rootBorder = new Border
            {
                CornerRadius = new CornerRadius(10),
                BorderThickness = new Thickness(1.5),
                Background = new SolidColorBrush(Color.FromArgb(238, 10, 12, 22)),
                SnapsToDevicePixels = true,
                Effect = new System.Windows.Media.Effects.DropShadowEffect
                {
                    BlurRadius = 22,
                    ShadowDepth = 4,
                    Opacity = 0.7,
                    Color = Colors.Black
                }
            };

            var root = new StackPanel();
            _rootBorder.Child = root;

            // 1. Classic GTA Trainer Banner Header
            _headerBanner = new Border
            {
                CornerRadius = new CornerRadius(9, 9, 0, 0),
                Padding = new Thickness(14, 10, 12, 10),
                Cursor = Cursors.SizeAll
            };
            _headerBanner.MouseLeftButtonDown += (s, e) => { if (e.ButtonState == MouseButtonState.Pressed) DragMove(); };

            var hdrGrid = new Grid();
            hdrGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            hdrGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            var titleStack = new StackPanel();
            titleStack.Children.Add(new TextBlock
            {
                Text = "VICE TRAINER",
                FontFamily = new FontFamily("Segoe UI Black"),
                FontSize = 22,
                Foreground = Brushes.White
            });
            titleStack.Children.Add(new TextBlock
            {
                Text = "GTA VI UNIVERSAL MOD MENU · v3.1",
                FontFamily = new FontFamily("Segoe UI Semibold"),
                FontSize = 10,
                Foreground = new SolidColorBrush(Color.FromArgb(225, 255, 255, 255))
            });
            Grid.SetColumn(titleStack, 0);
            hdrGrid.Children.Add(titleStack);

            var rightStack = new StackPanel { VerticalAlignment = VerticalAlignment.Center, HorizontalAlignment = HorizontalAlignment.Right };
            var topBtns = new StackPanel { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Right, Margin = new Thickness(0, 0, 0, 4) };
            var btnHide = MakeTinyBtn("—", () => Visibility = Visibility.Hidden);
            var btnClose = MakeTinyBtn("✕", () => Close());
            topBtns.Children.Add(btnHide);
            topBtns.Children.Add(btnClose);
            rightStack.Children.Add(topBtns);

            _lblConnBadge = new TextBlock
            {
                Text = "● BUSCANDO",
                FontFamily = new FontFamily("Segoe UI Bold"),
                FontSize = 10,
                Foreground = new SolidColorBrush(Color.FromRgb(253, 224, 71)),
                HorizontalAlignment = HorizontalAlignment.Right
            };
            rightStack.Children.Add(_lblConnBadge);
            Grid.SetColumn(rightStack, 1);
            hdrGrid.Children.Add(rightStack);
            _headerBanner.Child = hdrGrid;
            root.Children.Add(_headerBanner);

            // 2. Breadcrumb + Counter Bar
            var subBar = new Border
            {
                Background = new SolidColorBrush(Color.FromArgb(245, 16, 20, 34)),
                BorderBrush = new SolidColorBrush(Color.FromArgb(60, 255, 255, 255)),
                BorderThickness = new Thickness(0, 0, 0, 1),
                Padding = new Thickness(12, 6, 12, 6)
            };
            var subGrid = new Grid();
            subGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            subGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            subGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

            _btnBack = new Button
            {
                Content = "◀ Volver",
                Visibility = Visibility.Collapsed,
                Margin = new Thickness(0, 0, 8, 0),
                Padding = new Thickness(7, 2, 8, 2),
                Background = new SolidColorBrush(Color.FromArgb(90, 255, 255, 255)),
                Foreground = Brushes.White,
                BorderThickness = new Thickness(0),
                FontFamily = new FontFamily("Segoe UI Semibold"),
                FontSize = 10.5,
                Cursor = Cursors.Hand
            };
            _btnBack.Click += (s, e) => PopPage();

            _lblBreadcrumb = new TextBlock
            {
                Text = "MENÚ PRINCIPAL",
                FontFamily = new FontFamily("Segoe UI Bold"),
                FontSize = 11.5,
                VerticalAlignment = VerticalAlignment.Center,
                Foreground = new SolidColorBrush(Color.FromRgb(244, 114, 182))
            };
            _lblCounter = new TextBlock
            {
                Text = "1 / 9",
                FontFamily = new FontFamily("Consolas"),
                FontSize = 11,
                VerticalAlignment = VerticalAlignment.Center,
                Foreground = new SolidColorBrush(Color.FromRgb(148, 163, 184))
            };
            Grid.SetColumn(_btnBack, 0);
            Grid.SetColumn(_lblBreadcrumb, 1);
            Grid.SetColumn(_lblCounter, 2);
            subGrid.Children.Add(_btnBack);
            subGrid.Children.Add(_lblBreadcrumb);
            subGrid.Children.Add(_lblCounter);
            subBar.Child = subGrid;
            root.Children.Add(subBar);

            // 3. Compact Telemetry Strip
            var telBar = new Border
            {
                Background = new SolidColorBrush(Color.FromArgb(200, 8, 10, 18)),
                Padding = new Thickness(12, 4, 12, 4),
                BorderBrush = new SolidColorBrush(Color.FromArgb(35, 255, 255, 255)),
                BorderThickness = new Thickness(0, 0, 0, 1)
            };
            _lblTelemetry = new TextBlock
            {
                Text = "Esperando juego...",
                FontFamily = new FontFamily("Consolas"),
                FontSize = 10.5,
                TextTrimming = TextTrimming.CharacterEllipsis,
                Foreground = new SolidColorBrush(Color.FromRgb(148, 163, 184))
            };
            telBar.Child = _lblTelemetry;
            root.Children.Add(telBar);

            // 3b. Quick-Action Pill Bar (1-click essentials)
            var pillBar = new Border
            {
                Background = new SolidColorBrush(Color.FromArgb(220, 12, 15, 26)),
                Padding = new Thickness(8, 5, 8, 5),
                BorderBrush = new SolidColorBrush(Color.FromArgb(35, 255, 255, 255)),
                BorderThickness = new Thickness(0, 0, 0, 1)
            };
            var pillGrid = new Grid();
            for (int c = 0; c < 4; c++) pillGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            var pillMandy = MakeQuickPill("MANDY", Color.FromRgb(219, 39, 119), () => { SendCmd(Cmd.SWAP_CHARACTER, argU32: 2); ShowToast("Skin: Mandy"); });
            _pillGod = MakeQuickPill("GOD", Color.FromRgb(30, 41, 59), () => { _godMode = !_godMode; PushToggles(); UpdateQuickPills(); RenderCurrentPage(); });
            _pillCops = MakeQuickPill("NO COPS", Color.FromRgb(30, 41, 59), () => { _neverWanted = !_neverWanted; PushToggles(); UpdateQuickPills(); RenderCurrentPage(); });
            var pillFix = MakeQuickPill("REPARAR", Color.FromRgb(14, 116, 144), () => { SendCmd(Cmd.REPAIR_VEHICLE); SendCmd(Cmd.HEAL_NOW); ShowToast("Curado + Auto reparado"); });
            Grid.SetColumn(pillMandy, 0); Grid.SetColumn(_pillGod, 1); Grid.SetColumn(_pillCops, 2); Grid.SetColumn(pillFix, 3);
            pillGrid.Children.Add(pillMandy); pillGrid.Children.Add(_pillGod); pillGrid.Children.Add(_pillCops); pillGrid.Children.Add(pillFix);
            pillBar.Child = pillGrid;
            root.Children.Add(pillBar);

            // 4. Optional Search Bar (shown only on Vehicle/Weapon/Apparel catalog pages)
            _searchWrap = new Border
            {
                Visibility = Visibility.Collapsed,
                Background = new SolidColorBrush(Color.FromRgb(18, 22, 36)),
                Padding = new Thickness(10, 6, 10, 6),
                BorderBrush = new SolidColorBrush(Color.FromArgb(45, 255, 255, 255)),
                BorderThickness = new Thickness(0, 0, 0, 1)
            };
            _txtSearch = new TextBox
            {
                Background = new SolidColorBrush(Color.FromRgb(11, 14, 24)),
                Foreground = Brushes.White,
                CaretBrush = Brushes.HotPink,
                BorderBrush = new SolidColorBrush(Color.FromRgb(71, 85, 105)),
                BorderThickness = new Thickness(1),
                Padding = new Thickness(8, 4, 8, 4),
                FontSize = 12
            };
            _txtSearch.TextChanged += (s, e) =>
            {
                _searchQuery = _txtSearch.Text ?? "";
                RebuildDynamicCurrentPage();
            };
            _searchWrap.Child = _txtSearch;
            root.Children.Add(_searchWrap);

            // 5. Scrollable Trainer Menu List
            _menuScroll = new ScrollViewer
            {
                MaxHeight = 405,
                VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
                HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled
            };
            _menuList = new StackPanel { Margin = new Thickness(0, 2, 0, 2) };
            _menuScroll.Content = _menuList;
            root.Children.Add(_menuScroll);

            // 6. Toast Banner
            _toastBanner = new Border
            {
                Visibility = Visibility.Collapsed,
                Background = new SolidColorBrush(Color.FromArgb(230, 22, 163, 74)),
                Padding = new Thickness(12, 5, 12, 5)
            };
            _lblToast = new TextBlock
            {
                FontFamily = new FontFamily("Segoe UI Semibold"),
                FontSize = 11.5,
                Foreground = Brushes.White,
                TextWrapping = TextWrapping.Wrap
            };
            _toastBanner.Child = _lblToast;
            root.Children.Add(_toastBanner);

            // 7. Footer Description & Controls
            var footer = new Border
            {
                CornerRadius = new CornerRadius(0, 0, 9, 9),
                Background = new SolidColorBrush(Color.FromArgb(245, 14, 17, 29)),
                BorderBrush = new SolidColorBrush(Color.FromArgb(55, 255, 255, 255)),
                BorderThickness = new Thickness(0, 1, 0, 0),
                Padding = new Thickness(12, 7, 12, 8)
            };
            var fStack = new StackPanel();
            _lblDesc = new TextBlock
            {
                Text = "Selecciona una categoría para comenzar.",
                FontSize = 11.5,
                Foreground = new SolidColorBrush(Color.FromRgb(226, 232, 240)),
                TextWrapping = TextWrapping.Wrap
            };
            fStack.Children.Add(_lblDesc);
            fStack.Children.Add(new TextBlock
            {
                Text = "F1/Ins Ocultar  ·  ↑↓ Mover  ·  Enter/→ Entrar  ·  ←/Back Volver",
                FontSize = 9.5,
                Foreground = new SolidColorBrush(Color.FromRgb(100, 116, 139)),
                Margin = new Thickness(0, 4, 0, 0)
            });
            footer.Child = fStack;
            root.Children.Add(footer);

            Content = _rootBorder;
            ApplyTheme();
        }

        private Button MakeQuickPill(string text, Color bg, Action onClick)
        {
            var b = new Button
            {
                Content = text,
                Height = 24,
                Margin = new Thickness(2, 0, 2, 0),
                Background = new SolidColorBrush(bg),
                Foreground = Brushes.White,
                BorderBrush = new SolidColorBrush(Color.FromArgb(70, 255, 255, 255)),
                BorderThickness = new Thickness(1),
                FontFamily = new FontFamily("Segoe UI Bold"),
                FontSize = 10,
                Cursor = Cursors.Hand
            };
            b.Click += (s, e) => onClick();
            return b;
        }

        private void UpdateQuickPills()
        {
            if (_pillGod != null)
                _pillGod.Background = new SolidColorBrush(_godMode ? Color.FromRgb(22, 163, 74) : Color.FromRgb(30, 41, 59));
            if (_pillCops != null)
                _pillCops.Background = new SolidColorBrush(_neverWanted ? Color.FromRgb(22, 163, 74) : Color.FromRgb(30, 41, 59));
        }

        private void TryLoadEmbeddedIcon()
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

        private string EnsureEmbeddedCoreDll()
        {
            string target = Path.Combine(DataDir, "GTAVI_ModCore.dll");
            try
            {
                using (var s = Assembly.GetExecutingAssembly().GetManifestResourceStream("GTAVI_ModCore.dll"))
                {
                    if (s != null)
                    {
                        bool needWrite = !File.Exists(target) || new FileInfo(target).Length != s.Length;
                        if (needWrite)
                        {
                            using (var fs = File.Create(target)) s.CopyTo(fs);
                        }
                        return target;
                    }
                }
            }
            catch { }
            return File.Exists(target) ? target : null;
        }

        private Button MakeTinyBtn(string text, Action onClick)
        {
            var b = new Button
            {
                Content = text,
                Width = 22,
                Height = 20,
                Margin = new Thickness(4, 0, 0, 0),
                Background = new SolidColorBrush(Color.FromArgb(90, 0, 0, 0)),
                Foreground = Brushes.White,
                BorderThickness = new Thickness(0),
                FontSize = 10,
                Cursor = Cursors.Hand
            };
            b.Click += (s, e) => onClick();
            return b;
        }

        private void ApplyTheme()
        {
            var t = Themes[_themeIdx];
            _rootBorder.BorderBrush = new SolidColorBrush(t.Border);
            _headerBanner.Background = new LinearGradientBrush(t.Accent1, t.Accent2, 15);
            Opacity = _opacities[_opacityIdx];
            if (_dockRight)
                Left = Math.Max(12, SystemParameters.WorkArea.Width - Width - 24);
            else
                Left = 24;
            RenderCurrentPage();
        }

        private void ShowToast(string msg)
        {
            _toastText = msg;
            _toastUntil = DateTime.UtcNow.AddSeconds(3.5);
            _lblToast.Text = "★  " + msg;
            _toastBanner.Visibility = Visibility.Visible;
        }

        // ==================== PAGE BUILDERS ====================

        private TrainerPage BuildMainPage()
        {
            return new TrainerPage
            {
                Id = "main",
                Title = "MENÚ PRINCIPAL",
                Items = new List<TrainerItem>
                {
                    new TrainerItem { Icon = "star", Label = "Skinchange: Mandy", Desc = "Cambia a Mandy y guarda el skin.", Kind = MenuItemKind.Action, OnActivate = () => { SendCmd(Cmd.SWAP_CHARACTER, argU32: 2); ShowToast("Skin: Mandy"); } },
                    new TrainerItem { Icon = "user", Label = "Jugador & Skins", Desc = "Skins, invencibilidad, policía, velocidad y vuelo.", Kind = MenuItemKind.Submenu, TargetMenuId = "player" },
                    new TrainerItem { Icon = "shirt", Label = "Vestuario (" + _apparel.Count + ")", Desc = "Catálogo de ropa por categoría y outfits.", Kind = MenuItemKind.Submenu, TargetMenuId = "wardrobe" },
                    new TrainerItem { Icon = "car", Label = "Vehículos & Tuning (" + _vehicles.Count + ")", Desc = "Spawner, taller móvil, nitro y garaje personal.", Kind = MenuItemKind.Submenu, TargetMenuId = "vehicles" },
                    new TrainerItem { Icon = "crosshair", Label = "Armas & Combate (" + _weapons.Count + ")", Desc = "Arsenal completo, munición infinita y categorías.", Kind = MenuItemKind.Submenu, TargetMenuId = "weapons" },
                    new TrainerItem { Icon = "pin", Label = "Teletransporte", Desc = "Marcador del mapa y ubicaciones de Vice City.", Kind = MenuItemKind.Submenu, TargetMenuId = "teleport" },
                    new TrainerItem { Icon = "globe", Label = "Mundo & Hora", Desc = "Hora del día y control del tiempo.", Kind = MenuItemKind.Submenu, TargetMenuId = "world" },
                    new TrainerItem { Icon = "keyboard", Label = "Hotkeys Rápidas", Desc = "Teclas rápidas F3–F12 (funcionan con menú oculto).", Kind = MenuItemKind.Submenu, TargetMenuId = "hotkeys" },
                    new TrainerItem { Icon = "settings", Label = "Ajustes", Desc = "Tema, opacidad, posición y núcleo DLL.", Kind = MenuItemKind.Submenu, TargetMenuId = "settings" },
                }
            };
        }

        private TrainerPage BuildSubPage(string id)
        {
            switch (id)
            {
                case "player":
                    return new TrainerPage
                    {
                        Id = "player",
                        Title = "JUGADOR & SKINCHANGE",
                        Items = new List<TrainerItem>
                        {
                            new TrainerItem { Label = "Transformar en Mandy (Guardar)", Desc = "Aplica skin Mandy y lo guarda.", Kind = MenuItemKind.Action, OnActivate = () => { SendCmd(Cmd.SWAP_CHARACTER, argU32: 2); ShowToast("Skin: Mandy"); } },
                            new TrainerItem { Label = "Transformar en Lucia (Guardar)", Desc = "Aplica skin Lucia y lo guarda.", Kind = MenuItemKind.Action, OnActivate = () => { SendCmd(Cmd.SWAP_CHARACTER, argU32: 1); ShowToast("Skin: Lucia"); } },
                            new TrainerItem { Label = "Transformar en Jason (Guardar)", Desc = "Aplica skin Jason y lo guarda.", Kind = MenuItemKind.Action, OnActivate = () => { SendCmd(Cmd.SWAP_CHARACTER, argU32: 0); ShowToast("Skin: Jason"); } },
                            new TrainerItem { Label = "Jugar como NPC Cercano", Desc = "Toma el modelo y apariencia del peatón más cercano.", Kind = MenuItemKind.Action, OnActivate = () => { SendCmd(Cmd.BECOME_NEAREST_NPC); ShowToast("Cambiando a NPC cercano..."); } },
                            new TrainerItem { Label = "Restaurar Personaje Original", Desc = "Quita el skin guardado.", Kind = MenuItemKind.Action, OnActivate = () => { SendCmd(Cmd.SWAP_CHARACTER, argU32: 3); ShowToast("Skin restaurado"); } },
                            new TrainerItem { Label = "Modo Dios (Invencible)", Desc = "Evita cualquier daño al jugador.", Kind = MenuItemKind.Toggle, GetBool = () => _godMode, SetBool = v => { _godMode = v; PushToggles(); } },
                            new TrainerItem { Label = "Armadura Infinita", Desc = "Mantiene el chaleco antibalas siempre al máximo.", Kind = MenuItemKind.Toggle, GetBool = () => _infArmor, SetBool = v => { _infArmor = v; PushToggles(); } },
                            new TrainerItem { Label = "Resistencia Infinita", Desc = "Corre y nada sin cansarte.", Kind = MenuItemKind.Toggle, GetBool = () => _infStamina, SetBool = v => { _infStamina = v; PushToggles(); } },
                            new TrainerItem { Label = "Sin Ragdoll (No Caerse)", Desc = "Evita caídas por golpes, explosiones o choques.", Kind = MenuItemKind.Toggle, GetBool = () => _noRagdoll, SetBool = v => { _noRagdoll = v; PushToggles(); } },
                            new TrainerItem { Label = "Nunca Buscado (Sin Policía)", Desc = "Mantiene las estrellas de búsqueda en 0.", Kind = MenuItemKind.Toggle, GetBool = () => _neverWanted, SetBool = v => { _neverWanted = v; PushToggles(); } },
                            new TrainerItem { Label = "Nivel de Búsqueda (← → aplica)", Desc = "Usa ← → para cambiar de 0 a 6 estrellas al instante.", Kind = MenuItemKind.Selector, GetValue = () => _wantedIdx + " ★", OnStep = d => { _wantedIdx = (_wantedIdx + d + 7) % 7; SendCmd(_wantedIdx == 0 ? Cmd.CLEAR_WANTED : Cmd.SET_WANTED, argU32: (uint)_wantedIdx); ShowToast("Estrellas: " + _wantedIdx); }, OnActivate = () => { SendCmd(_wantedIdx == 0 ? Cmd.CLEAR_WANTED : Cmd.SET_WANTED, argU32: (uint)_wantedIdx); ShowToast("Estrellas: " + _wantedIdx); } },
                            new TrainerItem { Label = "Velocidad al Correr", Desc = "Multiplica la velocidad de carrera a pie (hasta 3.0x).", Kind = MenuItemKind.Selector, GetValue = () => _runLabels[_runSpeedIdx], OnStep = d => { _runSpeedIdx = (uint)(((int)_runSpeedIdx + d + _runLabels.Length) % _runLabels.Length); PushToggles(); ShowToast("Velocidad: " + _runLabels[_runSpeedIdx]); } },
                            new TrainerItem { Label = "Super Salto", Desc = "Aumenta la altura del salto sin daño por caída.", Kind = MenuItemKind.Selector, GetValue = () => _jumpLabels[_superJumpIdx], OnStep = d => { _superJumpIdx = (uint)(((int)_superJumpIdx + d + _jumpLabels.Length) % _jumpLabels.Length); PushToggles(); ShowToast("Super Salto: " + _jumpLabels[_superJumpIdx]); } },
                            new TrainerItem { Label = "Súper Combo Héroe (Todo ON)", Desc = "Activa God, Armadura, Stamina, Sin Ragdoll y Sin Policía.", Kind = MenuItemKind.Action, OnActivate = () => { _godMode = true; _infArmor = true; _infStamina = true; _noRagdoll = true; _neverWanted = true; PushToggles(); UpdateQuickPills(); ShowToast("Súper Combo ON"); } },
                            new TrainerItem { Label = "Modo Vuelo (NoClip)", Desc = "Vuela libremente atravesando paredes (WASD + Espacio/Ctrl).", Kind = MenuItemKind.Toggle, GetBool = () => _noclip, SetBool = v => { _noclip = v; PushToggles(); } },
                            new TrainerItem { Label = "Velocidad NoClip", Desc = "Ajusta la rapidez del modo vuelo.", Kind = MenuItemKind.Selector, GetValue = () => _noclipLabels[_noclipSpeedIdx], OnStep = d => { _noclipSpeedIdx = (uint)((_noclipSpeedIdx + d + _noclipLabels.Length) % _noclipLabels.Length); PushToggles(); } },
                            new TrainerItem { Label = "Curar Salud al Máximo", Desc = "Restaura tu vida al 100% ahora.", Kind = MenuItemKind.Action, OnActivate = () => { SendCmd(Cmd.HEAL_NOW); ShowToast("Salud al máximo"); } },
                            new TrainerItem { Label = "Dar Armadura", Desc = "Equipa chaleco antibalas completo.", Kind = MenuItemKind.Action, OnActivate = () => { SendCmd(Cmd.GIVE_ARMOR); ShowToast("Armadura equipada"); } },
                            new TrainerItem { Label = "Dar Dinero (Enter añade)", Desc = "Usa ← → para elegir monto y Enter para añadir.", Kind = MenuItemKind.Selector, GetValue = () => _cashLabels[_cashIdx], OnStep = d => _cashIdx = (_cashIdx + d + _cashLabels.Length) % _cashLabels.Length, OnActivate = () => { SendCmd(Cmd.GIVE_CASH, argU32: _cashSteps[_cashIdx]); ShowToast("+" + _cashLabels[_cashIdx]); } },
                        }
                    };

                case "wardrobe":
                    return new TrainerPage
                    {
                        Id = "wardrobe",
                        Title = "VESTUARIO & ROPA",
                        Items = new List<TrainerItem>
                        {
                            new TrainerItem { Label = "Explorar Catálogo de Ropa (" + _apparel.Count + ")", Desc = "Busca y equípate prendas por categoría.", Kind = MenuItemKind.Submenu, TargetMenuId = "apparel_list" },
                            new TrainerItem { Label = "Quitar Prendas Actuales (" + _worn.Count + ")", Desc = "Lista lo que llevas puesto para quitarlo.", Kind = MenuItemKind.Submenu, TargetMenuId = "worn_list" },
                            new TrainerItem { Label = "Escanear Ropa Actual", Desc = "Actualiza la lista de prendas puestas.", Kind = MenuItemKind.Action, OnActivate = () => { SendCmd(Cmd.EXPORT_WORN_OUTFIT); ShowToast("Escaneando ropa..."); } },
                            new TrainerItem { Label = "Clonar Outfit de NPC Cercano", Desc = "Copia la ropa del peatón más cercano.", Kind = MenuItemKind.Action, OnActivate = () => { SendCmd(Cmd.CLONE_NEAREST_NPC_OUTFIT); ShowToast("Clonando outfit de NPC..."); } },
                            new TrainerItem { Label = "Guardar Outfit Actual", Desc = "Guarda tu conjunto actual en disco.", Kind = MenuItemKind.Action, OnActivate = () => { SendCmd(Cmd.SAVE_OUTFIT); ShowToast("Outfit guardado"); } },
                            new TrainerItem { Label = "Cargar Outfit Guardado", Desc = "Aplica tu outfit guardado anteriormente.", Kind = MenuItemKind.Action, OnActivate = () => { SendCmd(Cmd.APPLY_SAVED_OUTFIT); ShowToast("Aplicando outfit guardado..."); } },
                            new TrainerItem { Label = "Quitar Ropa (Seguro · Mantiene Cuerpo)", Desc = "Retira prendas equipadas sin borrar cuerpo ni cabeza.", Kind = MenuItemKind.Action, OnActivate = () => { SendCmd(Cmd.STRIP_ALL_OUTFIT); ShowToast("Quitando ropa..."); } },
                            new TrainerItem { Label = "Restaurar Look Base (Original)", Desc = "Vuelve al top/short base nativo del personaje.", Kind = MenuItemKind.Action, OnActivate = () => { SendCmd(Cmd.RESTORE_BASE_LOOK); ShowToast("Restaurando look base..."); } },
                            new TrainerItem { Label = "Restaurar Outfit de Sesión", Desc = "Vuelve al conjunto inicial de la sesión.", Kind = MenuItemKind.Action, OnActivate = () => { SendCmd(Cmd.RESTORE_OUTFIT); ShowToast("Outfit restaurado"); } },
                        }
                    };

                case "apparel_list":
                    return BuildApparelCatalogPage();

                case "worn_list":
                    ReloadCatalogs();
                    var wornItems = new List<TrainerItem>();
                    var sortedWorn = _worn
                        .OrderBy(w => w.Name.StartsWith("Prenda 0x", StringComparison.OrdinalIgnoreCase) ? 1 : 0)
                        .ThenBy(w => w.Name)
                        .ToList();
                    foreach (var w in sortedWorn)
                    {
                        uint h = (uint)w.Hash;
                        bool isInternal = w.Name.StartsWith("Prenda 0x", StringComparison.OrdinalIgnoreCase);
                        string n = isInternal
                            ? "Pieza Base [" + h.ToString("X8") + "]"
                            : w.Name;
                        wornItems.Add(new TrainerItem
                        {
                            Label = n,
                            Desc = isInternal ? "Pieza interna de cuerpo/escena (precaución al quitar)." : "Enter/Clic para quitar esta prenda.",
                            Kind = MenuItemKind.Action,
                            OnActivate = () => { SendCmd(Cmd.STRIP_OUTFIT_ITEM, argU32: h); ShowToast("Quitada: " + n); }
                        });
                    }
                    if (wornItems.Count == 0)
                        wornItems.Add(new TrainerItem { Label = "(Usa 'Escanear Ropa Actual' primero)", Desc = "Presiona Enter para escanear ahora.", Kind = MenuItemKind.Action, OnActivate = () => SendCmd(Cmd.EXPORT_WORN_OUTFIT) });
                    return new TrainerPage { Id = "worn_list", Title = "PRENDAS PUESTAS (" + wornItems.Count + ")", Items = wornItems };

                case "vehicles":
                    return new TrainerPage
                    {
                        Id = "vehicles",
                        Title = "VEHÍCULOS & TUNING",
                        Items = new List<TrainerItem>
                        {
                            new TrainerItem { Label = "Spawnear Vehículo (" + _vehicles.Count + ")", Desc = "Catálogo completo por categorías.", Kind = MenuItemKind.Submenu, TargetMenuId = "veh_list" },
                            new TrainerItem { Label = "Taller de Tuning Móvil", Desc = "Presets Street a Drag Pro y Super Nitro.", Kind = MenuItemKind.Submenu, TargetMenuId = "tuning" },
                            new TrainerItem { Label = "Garaje & Autos a Tu Nombre (" + _garage.Count + ")", Desc = "Clonar llaves, quitar rastreador y garaje.", Kind = MenuItemKind.Submenu, TargetMenuId = "garage" },
                            new TrainerItem { Label = "Auto Invencible", Desc = "Tu vehículo no recibe daño ni explota.", Kind = MenuItemKind.Toggle, GetBool = () => _vehInv, SetBool = v => { _vehInv = v; PushToggles(); } },
                            new TrainerItem { Label = "Auto-Reparación Constante", Desc = "Mantiene tu vehículo intacto automáticamente.", Kind = MenuItemKind.Toggle, GetBool = () => _vehAutoRep, SetBool = v => { _vehAutoRep = v; PushToggles(); } },
                            new TrainerItem { Label = "Potencia del Motor", Desc = "Aumenta la velocidad máxima y aceleración.", Kind = MenuItemKind.Selector, GetValue = () => _powerLabels[_vehPowerIdx], OnStep = d => { _vehPowerIdx = (uint)(((int)_vehPowerIdx + d + _powerLabels.Length) % _powerLabels.Length); PushToggles(); } },
                            new TrainerItem { Label = "Reparar Vehículo Ahora", Desc = "Repara carrocería y motor al instante.", Kind = MenuItemKind.Action, OnActivate = () => { SendCmd(Cmd.REPAIR_VEHICLE); ShowToast("Vehículo reparado"); } },
                            new TrainerItem { Label = "Enderezar / Voltear Auto", Desc = "Pone tu vehículo sobre sus ruedas.", Kind = MenuItemKind.Action, OnActivate = () => { SendCmd(Cmd.FLIP_VEHICLE); ShowToast("Vehículo enderezado"); } },
                            new TrainerItem { Label = "Turbo Boost", Desc = "Impulso instantáneo hacia adelante.", Kind = MenuItemKind.Action, OnActivate = () => SendCmd(Cmd.BOOST_VEHICLE) },
                            new TrainerItem { Label = "Encender / Apagar Motor", Desc = "Alterna el encendido del motor.", Kind = MenuItemKind.Action, OnActivate = () => SendCmd(Cmd.TOGGLE_ENGINE) },
                        }
                    };

                case "veh_list":
                    return BuildVehicleCatalogPage();

                case "tuning":
                    return new TrainerPage
                    {
                        Id = "tuning",
                        Title = "TALLER DE TUNING MÓVIL",
                        Items = new List<TrainerItem>
                        {
                            new TrainerItem { Label = "Preset: Street (125% + Reparar)", Desc = "Aumenta potencia al 125% y repara el vehículo.", Kind = MenuItemKind.Action, OnActivate = () => { SendCmd(Cmd.APPLY_TUNE_PRESET, argU32: 125, argU32B: 12); ShowToast("Tuning Street aplicado"); } },
                            new TrainerItem { Label = "Preset: Sport (150% + Auto-Rep)", Desc = "Potencia 150%, auto-reparación y motor encendido.", Kind = MenuItemKind.Action, OnActivate = () => { SendCmd(Cmd.APPLY_TUNE_PRESET, argU32: 150, argU32B: 14); ShowToast("Tuning Sport aplicado"); } },
                            new TrainerItem { Label = "Preset: Super (180% + Invencible)", Desc = "Potencia 180%, invencible y sin rastreador.", Kind = MenuItemKind.Action, OnActivate = () => { SendCmd(Cmd.APPLY_TUNE_PRESET, argU32: 180, argU32B: 31); ShowToast("Tuning Super aplicado"); } },
                            new TrainerItem { Label = "Preset: Hyper (220% Full Taller)", Desc = "Potencia 220%, blindaje total, auto-rep y sin rastreador.", Kind = MenuItemKind.Action, OnActivate = () => { SendCmd(Cmd.APPLY_TUNE_PRESET, argU32: 220, argU32B: 31); ShowToast("Tuning Hyper aplicado"); } },
                            new TrainerItem { Label = "Preset: Drag Pro (260% Máximo)", Desc = "Máxima potencia 260% + protección completa.", Kind = MenuItemKind.Action, OnActivate = () => { SendCmd(Cmd.APPLY_TUNE_PRESET, argU32: 260, argU32B: 31); ShowToast("Tuning Drag Pro aplicado"); } },
                            new TrainerItem { Label = "Super Nitro x1.5 (Urbano)", Desc = "Impulso nitro controlado.", Kind = MenuItemKind.Action, OnActivate = () => SendCmd(Cmd.VEH_SUPER_NITRO, f0: 45f) },
                            new TrainerItem { Label = "Super Nitro x2.5 (Autopista)", Desc = "Impulso nitro fuerte.", Kind = MenuItemKind.Action, OnActivate = () => SendCmd(Cmd.VEH_SUPER_NITRO, f0: 75f) },
                            new TrainerItem { Label = "Super Nitro x4.0 (Cohete)", Desc = "Impulso extremo.", Kind = MenuItemKind.Action, OnActivate = () => SendCmd(Cmd.VEH_SUPER_NITRO, f0: 120f) },
                        }
                    };

                case "garage":
                    ReloadCatalogs();
                    var gItems = new List<TrainerItem>
                    {
                        new TrainerItem { Label = "Poner Auto Actual a Tu Nombre", Desc = "Clona llaves, quita rastreador y lo guarda en tu garaje.", Kind = MenuItemKind.Action, OnActivate = () => { SendCmd(Cmd.REGISTER_PERSONAL_VEH, argU32: 150, argU32B: 31, str: ""); ShowToast("Auto registrado!"); } },
                        new TrainerItem { Label = "Quitar Rastreador / Sin Policía", Desc = "Limpia rastreador policial del vehículo actual.", Kind = MenuItemKind.Action, OnActivate = () => { SendCmd(Cmd.APPLY_TUNE_PRESET, argU32: 0, argU32B: 16); ShowToast("Rastreador eliminado"); } },
                    };
                    foreach (var g in _garage)
                    {
                        var ge = g;
                        gItems.Add(new TrainerItem
                        {
                            Label = "Invocar: " + ge.Alias + " (" + ge.PowerPct + "%)",
                            Desc = "Invoca tu vehículo personal con llaves clonadas y tuning guardado.",
                            Kind = MenuItemKind.Action,
                            OnActivate = () =>
                            {
                                uint fl = 28u | (ge.Invincible ? 1u : 0u) | (ge.AutoRepair ? 2u : 0u);
                                SendCmd(Cmd.SUMMON_PERSONAL_VEH, argU64: ge.Hash, argU32: ge.PowerPct, argU32B: fl, str: ge.Alias);
                                ShowToast("Invocando " + ge.Alias + "...");
                            }
                        });
                    }
                    return new TrainerPage { Id = "garage", Title = "GARAJE PERSONAL", Items = gItems };

                case "weapons":
                    return new TrainerPage
                    {
                        Id = "weapons",
                        Title = "ARMAS & COMBATE",
                        Items = new List<TrainerItem>
                        {
                            new TrainerItem { Label = "Dar Todas las Armas", Desc = "Equipa todo el arsenal disponible con munición.", Kind = MenuItemKind.Action, OnActivate = () => { SendCmd(Cmd.GIVE_ALL_WEAPONS); ShowToast("Armas entregadas"); } },
                            new TrainerItem { Label = "Munición Infinita", Desc = "Nunca se agotan las balas.", Kind = MenuItemKind.Toggle, GetBool = () => _infAmmo, SetBool = v => { _infAmmo = v; PushToggles(); } },
                            new TrainerItem { Label = "Sin Recarga", Desc = "Dispara continuamente sin recargar cargador.", Kind = MenuItemKind.Toggle, GetBool = () => _noReload, SetBool = v => { _noReload = v; PushToggles(); } },
                            new TrainerItem { Label = "Capacidad Ilimitada", Desc = "Permite llevar todas las armas a la vez.", Kind = MenuItemKind.Toggle, GetBool = () => _unlimCarry, SetBool = v => { _unlimCarry = v; PushToggles(); } },
                            new TrainerItem { Label = "Catálogo de Armas (" + _weapons.Count + ")", Desc = "Filtra por categoría y equípate un arma.", Kind = MenuItemKind.Submenu, TargetMenuId = "weap_list" },
                        }
                    };

                case "weap_list":
                    return BuildWeaponCatalogPage();

                case "teleport":
                    return new TrainerPage
                    {
                        Id = "teleport",
                        Title = "TELETRANSPORTE",
                        Items = new List<TrainerItem>
                        {
                            new TrainerItem { Label = "Teletransportar al Marcador (Waypoint)", Desc = "Viaja al punto marcado en el mapa.", Kind = MenuItemKind.Action, OnActivate = () => { SendCmd(Cmd.TELEPORT_WAYPOINT); ShowToast("TP al marcador..."); } },
                            new TrainerItem { Label = "Vice Beach (Playa)", Desc = "X: 1850, Y: -1350, Z: 15", Kind = MenuItemKind.Action, OnActivate = () => TeleportTo(1850f, -1350f, 15f, "Vice Beach") },
                            new TrainerItem { Label = "Centro de Vice City", Desc = "X: 250, Y: -450, Z: 25", Kind = MenuItemKind.Action, OnActivate = () => TeleportTo(250f, -450f, 25f, "Centro Vice City") },
                            new TrainerItem { Label = "Aeropuerto Internacional", Desc = "X: -1200, Y: -2400, Z: 18", Kind = MenuItemKind.Action, OnActivate = () => TeleportTo(-1200f, -2400f, 18f, "Aeropuerto") },
                            new TrainerItem { Label = "Puerto / Muelles", Desc = "X: 820, Y: -2100, Z: 12", Kind = MenuItemKind.Action, OnActivate = () => TeleportTo(820f, -2100f, 12f, "Puerto") },
                            new TrainerItem { Label = "Autopista Norte", Desc = "X: -180, Y: 1450, Z: 22", Kind = MenuItemKind.Action, OnActivate = () => TeleportTo(-180f, 1450f, 22f, "Autopista Norte") },
                            new TrainerItem { Label = "Zona Hotelera / Neón", Desc = "X: 1620, Y: -680, Z: 14", Kind = MenuItemKind.Action, OnActivate = () => TeleportTo(1620f, -680f, 14f, "Zona Hotelera") },
                        }
                    };

                case "hotkeys":
                    var hkItems = new List<TrainerItem>();
                    foreach (var hk in _hotkeys)
                    {
                        var binding = hk;
                        hkItems.Add(new TrainerItem
                        {
                            Label = binding.Label,
                            Desc = binding.Desc + " (Usa ← → para elegir tecla; funciona incluso con el menú oculto).",
                            Kind = MenuItemKind.Selector,
                            GetValue = () => VkToName(binding.Vk),
                            OnStep = d =>
                            {
                                int curIdx = Array.IndexOf(_hkVks, binding.Vk);
                                if (curIdx < 0) curIdx = 0;
                                int next = (curIdx + d + _hkVks.Length) % _hkVks.Length;
                                binding.Vk = _hkVks[next];
                                SaveHotkeys();
                                ShowToast(binding.Label + " → " + VkToName(binding.Vk));
                            }
                        });
                    }
                    hkItems.Add(new TrainerItem
                    {
                        Label = "↺ Restablecer Hotkeys por Defecto",
                        Desc = "Vuelve a F3=Waypoint, F4=Reparar, F5=Sin Policía, F6=God, F7=Nitro, F8=Mandy, F9=NoClip.",
                        Kind = MenuItemKind.Action,
                        OnActivate = () => { ResetDefaultHotkeys(); SaveHotkeys(); ShowToast("Hotkeys restablecidas"); }
                    });
                    return new TrainerPage { Id = "hotkeys", Title = "HOTKEYS RÁPIDAS", Items = hkItems };

                case "world":
                    return new TrainerPage
                    {
                        Id = "world",
                        Title = "MUNDO & HORA",
                        Items = new List<TrainerItem>
                        {
                            new TrainerItem { Label = "Hora del Día (← → aplica)", Desc = "Ajusta la hora al instante.", Kind = MenuItemKind.Selector, GetValue = () => string.Format("{0:00}:00", _clockHour), OnStep = d => { _clockHour = (_clockHour + d + 24) % 24; SendCmd(Cmd.SET_CLOCK, argU32: (uint)_clockHour, argU32B: 0); ShowToast("Hora: " + _clockHour + ":00"); }, OnActivate = () => { SendCmd(Cmd.SET_CLOCK, argU32: (uint)_clockHour, argU32B: 0); ShowToast("Hora: " + _clockHour + ":00"); } },
                            new TrainerItem { Label = "Congelar Hora", Desc = "Detiene el paso del tiempo en el mundo.", Kind = MenuItemKind.Toggle, GetBool = () => _freezeClock, SetBool = v => { _freezeClock = v; PushToggles(); } },
                            new TrainerItem { Label = "Amanecer (06:00)", Desc = "Luz de la mañana.", Kind = MenuItemKind.Action, OnActivate = () => { _clockHour = 6; SendCmd(Cmd.SET_CLOCK, argU32: 6, argU32B: 0); ShowToast("Hora: 06:00"); } },
                            new TrainerItem { Label = "Mediodía (12:00)", Desc = "Sol pleno.", Kind = MenuItemKind.Action, OnActivate = () => { _clockHour = 12; SendCmd(Cmd.SET_CLOCK, argU32: 12, argU32B: 0); ShowToast("Hora: 12:00"); } },
                            new TrainerItem { Label = "Atardecer (18:30)", Desc = "Cielo de tarde.", Kind = MenuItemKind.Action, OnActivate = () => { _clockHour = 18; SendCmd(Cmd.SET_CLOCK, argU32: 18, argU32B: 30); ShowToast("Hora: 18:30"); } },
                            new TrainerItem { Label = "Medianoche (00:00)", Desc = "Noche cerrada.", Kind = MenuItemKind.Action, OnActivate = () => { _clockHour = 0; SendCmd(Cmd.SET_CLOCK, argU32: 0, argU32B: 0); ShowToast("Hora: 00:00"); } },
                        }
                    };

                case "settings":
                    return new TrainerPage
                    {
                        Id = "settings",
                        Title = "AJUSTES & PUERTO",
                        Items = new List<TrainerItem>
                        {
                            new TrainerItem { Label = "Re-inyectar GTAVI_ModCore.dll", Desc = "Conecta el núcleo en el port activo.", Kind = MenuItemKind.Action, OnActivate = () => { _injectedPid = -1; TryAutoInject(true); } },
                            new TrainerItem { Label = "Tema de Color", Desc = "Estilo visual del menú.", Kind = MenuItemKind.Selector, GetValue = () => Themes[_themeIdx].Name, OnStep = d => { _themeIdx = (_themeIdx + d + Themes.Length) % Themes.Length; ApplyTheme(); } },
                            new TrainerItem { Label = "Opacidad del Menú", Desc = "Transparencia sobre el juego.", Kind = MenuItemKind.Selector, GetValue = () => ((int)(_opacities[_opacityIdx] * 100)) + "%", OnStep = d => { _opacityIdx = (_opacityIdx + d + _opacities.Length) % _opacities.Length; ApplyTheme(); } },
                            new TrainerItem { Label = "Posición en Pantalla", Desc = "Ancla el trainer a izquierda o derecha.", Kind = MenuItemKind.Selector, GetValue = () => _dockRight ? "Derecha" : "Izquierda", OnStep = d => { _dockRight = !_dockRight; ApplyTheme(); } },
                            new TrainerItem { Label = "Abrir Carpeta de Datos", Desc = "Abre %LOCALAPPDATA%\\GTAVI_ModMenu.", Kind = MenuItemKind.Action, OnActivate = () => { Process.Start("explorer.exe", DataDir); } },
                        }
                    };
            }
            return BuildMainPage();
        }

        private static string ClassifyVehicle(string name)
        {
            string s = name.ToLowerInvariant();
            if (s.Contains("police") || s.Contains("policía") || s.Contains("patrulla") || s.Contains("sheriff") || s.Contains("fib") || s.Contains("ambulance") || s.Contains("ambulancia") || s.Contains("fire") || s.Contains("bomber") || s.Contains("riot") || s.Contains("patrol") || s.Contains("swat") || s.Contains("guard")) return "Emergencia / Policía";
            if (s.Contains("heli") || s.Contains("mav") || s.Contains("buzzard") || s.Contains("frogger") || s.Contains("hydra") || s.Contains("lazer") || s.Contains("jet") || s.Contains("plane") || s.Contains("avión") || s.Contains("avion") || s.Contains("shamal") || s.Contains("luxor") || s.Contains("dodo") || s.Contains("cuban") || s.Contains("mammatus") || s.Contains("titan") || s.Contains("cargobob") || s.Contains("annihilator") || s.Contains("seabreeze") || s.Contains("valkyrie") || s.Contains("besra") || s.Contains("vestra")) return "Aéreos";
            if (s.Contains("boat") || s.Contains("lancha") || s.Contains("barco") || s.Contains("yate") || s.Contains("jetmax") || s.Contains("speeder") || s.Contains("marquis") || s.Contains("dinghy") || s.Contains("seashark") || s.Contains("tropic") || s.Contains("squalo") || s.Contains("suntrap") || s.Contains("toro") || s.Contains("longfin") || s.Contains("tug") || s.Contains("sub") || s.Contains("kraken")) return "Barcos";
            if (s.Contains("bati") || s.Contains("akuma") || s.Contains("sanchez") || s.Contains("pcj") || s.Contains("hakuchou") || s.Contains("faggio") || s.Contains("ruffian") || s.Contains("vader") || s.Contains("hexer") || s.Contains("daemon") || s.Contains("bagger") || s.Contains("nemesis") || s.Contains("double") || s.Contains("bmx") || s.Contains("endurex") || s.Contains("aerobike") || s.Contains("scorcher") || s.Contains("tri") || s.Contains("cruiser") || s.Contains("bike") || s.Contains("moto") || s.Contains("quad") || s.Contains("blazer")) return "Motos / Bicis";
            if (s.Contains("adder") || s.Contains("zentorno") || s.Contains("cheetah") || s.Contains("infernus") || s.Contains("turismo") || s.Contains("entity") || s.Contains("t20") || s.Contains("osiris") || s.Contains("reaper") || s.Contains("nero") || s.Contains("tempesta") || s.Contains("vagner") || s.Contains("xa21") || s.Contains("krieger") || s.Contains("emerus") || s.Contains("deveste") || s.Contains("fmj") || s.Contains("itali") || s.Contains("vacca") || s.Contains("voltic") || s.Contains("banshee 900")) return "Super / Hyper";
            if (s.Contains("comet") || s.Contains("coquette") || s.Contains("banshee") || s.Contains("carbonizzare") || s.Contains("elegy") || s.Contains("feltzer") || s.Contains("jester") || s.Contains("massacro") || s.Contains("sultan") || s.Contains("kuruma") || s.Contains("9f") || s.Contains("alpha") || s.Contains("buffalo") || s.Contains("fusilade") || s.Contains("futo") || s.Contains("penumbra") || s.Contains("rapid") || s.Contains("schwartzer") || s.Contains("surano") || s.Contains("pariah") || s.Contains("neo") || s.Contains("vectre")) return "Deportivos";
            if (s.Contains("stinger") || s.Contains("monroe") || s.Contains("z-type") || s.Contains("coquette classic") || s.Contains("casco") || s.Contains("mamba") || s.Contains("peyote") || s.Contains("tornado") || s.Contains("manana") || s.Contains("btype") || s.Contains("pigalle") || s.Contains("glendale") || s.Contains("monza") || s.Contains("cheetah classic") || s.Contains("infernus classic") || s.Contains("turismo classic")) return "Clásicos";
            if (s.Contains("dominator") || s.Contains("gauntlet") || s.Contains("sabre") || s.Contains("dukes") || s.Contains("buccaneer") || s.Contains("vigero") || s.Contains("ruiner") || s.Contains("phoenix") || s.Contains("picador") || s.Contains("blade") || s.Contains("chino") || s.Contains("faction") || s.Contains("voodoo") || s.Contains("tampa") || s.Contains("stallion") || s.Contains("ellie") || s.Contains("tulip") || s.Contains("vamos")) return "Muscle";
            if (s.Contains("baller") || s.Contains("cavalcade") || s.Contains("dubsta") || s.Contains("granger") || s.Contains("landstalker") || s.Contains("mesa") || s.Contains("patriot") || s.Contains("radius") || s.Contains("rocoto") || s.Contains("serrano") || s.Contains("huntley") || s.Contains("sandking") || s.Contains("bison") || s.Contains("rebel") || s.Contains("caracara") || s.Contains("yosemite") || s.Contains("rancher") || s.Contains("contender") || s.Contains("kamacho") || s.Contains("riata") || s.Contains("toros")) return "SUVs / 4x4";
            if (s.Contains("phantom") || s.Contains("hauler") || s.Contains("packer") || s.Contains("mule") || s.Contains("benson") || s.Contains("pounder") || s.Contains("boxville") || s.Contains("trash") || s.Contains("taxi") || s.Contains("bus") || s.Contains("coach") || s.Contains("rental") || s.Contains("flatbed") || s.Contains("mixer") || s.Contains("rubble") || s.Contains("tiptruck") || s.Contains("tractor") || s.Contains("forklift") || s.Contains("caddy") || s.Contains("tow")) return "Camiones / Servicio";
            if (s.Contains("asterope") || s.Contains("asea") || s.Contains("emperor") || s.Contains("fugitive") || s.Contains("ingot") || s.Contains("intruder") || s.Contains("premier") || s.Contains("primo") || s.Contains("regina") || s.Contains("schafter") || s.Contains("stanier") || s.Contains("stratum") || s.Contains("superd") || s.Contains("surge") || s.Contains("tailgater") || s.Contains("warrener") || s.Contains("washington") || s.Contains("cognoscenti") || s.Contains("exemplar") || s.Contains("felon") || s.Contains("jackal") || s.Contains("oracle") || s.Contains("sentinel") || s.Contains("zion")) return "Sedanes / Coupes";
            return "Otros";
        }

        private TrainerPage BuildVehicleCatalogPage()
        {
            string q = (_searchQuery ?? "").Trim().ToLowerInvariant();
            string cat = _vehCats[_vehCatIdx];
            var list = new List<TrainerItem>
            {
                new TrainerItem
                {
                    Label = "Categoría",
                    Desc = "Usa ← → para filtrar vehículos por categoría.",
                    Kind = MenuItemKind.Selector,
                    GetValue = () => _vehCats[_vehCatIdx],
                    OnStep = d => { _vehCatIdx = (_vehCatIdx + d + _vehCats.Length) % _vehCats.Length; RebuildDynamicCurrentPage(); }
                }
            };
            foreach (var v in _vehicles.Where(x => !string.IsNullOrWhiteSpace(x.Name) && (cat == "Todos" || ClassifyVehicle(x.Name) == cat) && (string.IsNullOrEmpty(q) || x.Name.ToLowerInvariant().Contains(q))))
            {
                ulong h = v.Hash;
                string n = v.Name;
                list.Add(new TrainerItem
                {
                    Label = n,
                    Desc = "Enter/Clic para spawnear " + n,
                    Kind = MenuItemKind.Action,
                    OnActivate = () => { SendCmd(Cmd.SPAWN_VEHICLE_HASH, argU64: h); ShowToast("Spawneando " + n + "..."); }
                });
            }
            if (list.Count == 1)
                list.Add(new TrainerItem { Label = "(Sin vehículos en esta categoría/búsqueda)", Desc = "Cambia la categoría con ← → o entra al juego.", Kind = MenuItemKind.Action });
            return new TrainerPage { Id = "veh_list", Title = "SPAWNER DE VEHÍCULOS (" + (list.Count - 1) + ")", HasSearch = true, SearchHint = "Buscar auto, moto, helicóptero...", Items = list };
        }

        private static string ClassifyWeapon(string name)
        {
            string s = name.ToLowerInvariant();
            if (s.Contains("pistola") || s.Contains("pistol") || s.Contains("revólver") || s.Contains("revolver") || s.Contains("taser") || s.Contains("bengala")) return "Pistolas";
            if (s.Contains("subfusil") || s.Contains("smg") || s.Contains("pdw") || s.Contains("pd-90") || s.Contains("microuzi") || s.Contains("uzi")) return "Subfusiles (SMG)";
            if (s.Contains("rifle") || s.Contains("fusil") || s.Contains("carabina") || s.Contains("carbine") || s.Contains("ak") || s.Contains("m4") || s.Contains("m350") || s.Contains("fra")) return "Rifles / Fusiles";
            if (s.Contains("escopeta") || s.Contains("shotgun") || s.Contains("recortada")) return "Escopetas";
            if (s.Contains("francotirador") || s.Contains("sniper") || s.Contains("tirador")) return "Francotiradores";
            if (s.Contains("ametralladora") || s.Contains("minigun") || s.Contains("lanzagranadas") || s.Contains("lanzacohetes") || s.Contains("rpg") || s.Contains("cohete")) return "Pesadas";
            if (s.Contains("granada") || s.Contains("bomba") || s.Contains("molotov") || s.Contains("c4") || s.Contains("mina") || s.Contains("gas") || s.Contains("cegador") || s.Contains("balón")) return "Explosivos / Arrojadizos";
            if (s.Contains("cuchillo") || s.Contains("bat") || s.Contains("machete") || s.Contains("hacha") || s.Contains("palanca") || s.Contains("puño") || s.Contains("martillo") || s.Contains("llave") || s.Contains("linterna") || s.Contains("navaja")) return "Cuerpo a Cuerpo";
            return "Especiales";
        }

        private TrainerPage BuildWeaponCatalogPage()
        {
            string q = (_searchQuery ?? "").Trim().ToLowerInvariant();
            string cat = _weapCats[_weapCatIdx];
            var list = new List<TrainerItem>
            {
                new TrainerItem
                {
                    Label = "Categoría",
                    Desc = "Usa ← → para filtrar armas por categoría.",
                    Kind = MenuItemKind.Selector,
                    GetValue = () => _weapCats[_weapCatIdx],
                    OnStep = d => { _weapCatIdx = (_weapCatIdx + d + _weapCats.Length) % _weapCats.Length; RebuildDynamicCurrentPage(); }
                }
            };
            foreach (var w in _weapons.Where(x => !string.IsNullOrWhiteSpace(x.Name) && (cat == "Todas" || ClassifyWeapon(x.Name) == cat) && (string.IsNullOrEmpty(q) || x.Name.ToLowerInvariant().Contains(q))))
            {
                uint h = (uint)w.Hash;
                string n = w.Name;
                list.Add(new TrainerItem
                {
                    Label = n,
                    Desc = "Enter/Clic para equipar " + n,
                    Kind = MenuItemKind.Action,
                    OnActivate = () => { SendCmd(Cmd.GIVE_WEAPON_HASH, argU32: h); ShowToast("Arma: " + n); }
                });
            }
            if (list.Count == 1)
                list.Add(new TrainerItem { Label = "(Sin armas en esta categoría/búsqueda)", Desc = "Cambia la categoría con ← → o entra al juego.", Kind = MenuItemKind.Action });
            return new TrainerPage { Id = "weap_list", Title = "CATÁLOGO DE ARMAS (" + (list.Count - 1) + ")", HasSearch = true, SearchHint = "Buscar arma...", Items = list };
        }

        private static string ClassifyApparel(string name)
        {
            string s = name.ToLowerInvariant();
            if (s.Contains("tenis") || s.Contains("zapato") || s.Contains("bota") || s.Contains("sandalia") || s.Contains("chancla") || s.Contains("tacón") || s.Contains("mocas")) return "Calzado";
            if (s.Contains("pelo") || s.Contains("corte ") || s.Contains("cabello") || s.Contains("trenza") || s.Contains("moño") || s.Contains("coleta") || s.Contains("rapado") || s.Contains("castaño") || s.Contains("rubio") || s.Contains("bob ") || s.Contains("lacio") || s.Contains("rizado") || s.Contains("ondulado") || s.Contains("platino")) return "Cabello";
            if (s.Contains("barba") || s.Contains("bigote") || s.Contains("perilla") || s.Contains("patilla")) return "Barba";
            if (s.Contains("lente") || s.Contains("gafa") || s.Contains("gorra") || s.Contains("sombrero") || s.Contains("cadena") || s.Contains("collar") || s.Contains("reloj") || s.Contains("anillo") || s.Contains("pulsera") || s.Contains("arete") || s.Contains("mochila") || s.Contains("bolso") || s.Contains("guante") || s.Contains("máscara")) return "Accesorios";
            if (s.Contains("camis") || s.Contains("playera") || s.Contains("top") || s.Contains("blusa") || s.Contains("chamarra") || s.Contains("chaqueta") || s.Contains("sudadera") || s.Contains("hoodie") || s.Contains("vestido") || s.Contains("pantal") || s.Contains("jeans") || s.Contains("short") || s.Contains("falda") || s.Contains("bikini") || s.Contains("traje") || s.Contains("body")) return "Prendas";
            return "Otros";
        }

        private TrainerPage BuildApparelCatalogPage()
        {
            string q = (_searchQuery ?? "").Trim().ToLowerInvariant();
            string cat = _apparelCats[_apparelCatIdx];
            var list = new List<TrainerItem>
            {
                new TrainerItem
                {
                    Label = "Categoría",
                    Desc = "Usa ← → para filtrar por categoría de ropa.",
                    Kind = MenuItemKind.Selector,
                    GetValue = () => _apparelCats[_apparelCatIdx],
                    OnStep = d => { _apparelCatIdx = (_apparelCatIdx + d + _apparelCats.Length) % _apparelCats.Length; RebuildDynamicCurrentPage(); }
                }
            };
            foreach (var a in _apparel.Where(x => (cat == "Todas" || ClassifyApparel(x.Name) == cat) && (string.IsNullOrEmpty(q) || x.Name.ToLowerInvariant().Contains(q))).Take(220))
            {
                uint h = (uint)a.Hash;
                string n = a.Name;
                list.Add(new TrainerItem
                {
                    Label = n,
                    Desc = "Enter/Clic para equipar esta prenda al personaje.",
                    Kind = MenuItemKind.Action,
                    OnActivate = () => { SendCmd(Cmd.WEAR_APPAREL_ITEM, argU32: h, argU32B: 0); ShowToast("Equipando: " + n); }
                });
            }
            return new TrainerPage { Id = "apparel_list", Title = "CATÁLOGO DE ROPA", HasSearch = true, SearchHint = "Buscar prenda (ej. camisa, tenis)...", Items = list };
        }

        private void RebuildDynamicCurrentPage()
        {
            if (_currentPage == null) return;
            if (_currentPage.Id == "veh_list" || _currentPage.Id == "weap_list" || _currentPage.Id == "apparel_list")
            {
                _currentPage = BuildSubPage(_currentPage.Id);
                RenderCurrentPage();
            }
        }

        private void PushPage(TrainerPage page)
        {
            if (_currentPage != null) _navStack.Push(_currentPage);
            _currentPage = page;
            _searchQuery = "";
            if (_txtSearch != null) _txtSearch.Text = "";
            RenderCurrentPage();
        }

        private void PopPage()
        {
            if (_navStack.Count > 0)
            {
                _currentPage = _navStack.Pop();
                _searchQuery = "";
                if (_txtSearch != null) _txtSearch.Text = "";
                RenderCurrentPage();
            }
        }

        private static string GetIconPathData(string icon)
        {
            switch (icon)
            {
                case "star": return "M12,2L14.9,8.6L22,9.3L16.6,14L18.2,21L12,17.3L5.8,21L7.4,14L2,9.3L9.1,8.6Z";
                case "user": return "M12,12A4,4 0 1,0 12,4A4,4 0 0,0 12,12M12,14C7.6,14 4,16.2 4,19V21H20V19C20,16.2 16.4,14 12,14Z";
                case "shirt": return "M16,4L21,7L19,11L17,10V20H7V10L5,11L3,7L8,4C9,5.5 10.4,6.2 12,6.2C13.6,6.2 15,5.5 16,4Z";
                case "car": return "M5,11L6.5,6.5H17.5L19,11M17.5,16A1.5,1.5 0 1,1 19,14.5A1.5,1.5 0 0,1 17.5,16M6.5,16A1.5,1.5 0 1,1 8,14.5A1.5,1.5 0 0,1 6.5,16M19,11H5V17H7V18H9V17H15V18H17V17H19V11Z";
                case "crosshair": return "M12,2A10,10 0 1,0 22,12A10,10 0 0,0 12,2M12,4A8,8 0 0,1 20,12H17A5,5 0 0,0 12,7V4M12,10A2,2 0 1,1 10,12A2,2 0 0,1 12,10Z";
                case "pin": return "M12,2A7,7 0 0,0 5,9C5,14.2 12,22 12,22C12,22 19,14.2 19,9A7,7 0 0,0 12,2M12,11.5A2.5,2.5 0 1,1 14.5,9A2.5,2.5 0 0,1 12,11.5Z";
                case "globe": return "M12,2A10,10 0 1,0 22,12A10,10 0 0,0 12,2M4,12C4,11.1 4.1,10.2 4.4,9.4L9,14V15A2,2 0 0,0 11,17V19.9C7.1,19.4 4,16.1 4,12M17.9,17.4C17.6,16.6 16.9,16 16,16H15V13A1,1 0 0,0 14,12H8V10H10A1,1 0 0,0 11,9V7H13A2,2 0 0,0 15,5V4.6C17.9,5.8 20,8.7 20,12C20,14.1 19.2,16 17.9,17.4Z";
                case "keyboard": return "M20,5H4A2,2 0 0,0 2,7V17A2,2 0 0,0 4,19H20A2,2 0 0,0 22,17V7A2,2 0 0,0 20,5M8,8H10V10H8V8M11,8H13V10H11V8M14,8H16V10H14V8M5,8H7V10H5V8M5,11H7V13H5V11M8,11H10V13H8V11M11,11H13V13H11V11M14,11H16V13H14V11M17,8H19V10H17V8M17,11H19V13H17V11M8,15H16V17H8V15Z";
                case "settings": return "M12,15.5A3.5,3.5 0 1,1 15.5,12A3.5,3.5 0 0,1 12,15.5M19.4,13C19.5,12.7 19.5,12.3 19.5,12C19.5,11.7 19.5,11.3 19.4,11L21.5,9.4C21.7,9.2 21.8,9 21.6,8.7L19.6,5.3C19.5,5.1 19.2,5 19,5.1L16.5,6.1C16,5.7 15.4,5.4 14.8,5.1L14.4,2.5C14.4,2.2 14.1,2 13.9,2H9.9C9.7,2 9.4,2.2 9.4,2.5L9,5.1C8.4,5.4 7.8,5.7 7.3,6.1L4.8,5.1C4.6,5 4.3,5.1 4.2,5.3L2.2,8.7C2.1,9 2.1,9.2 2.3,9.4L4.4,11C4.3,11.3 4.3,11.7 4.3,12C4.3,12.3 4.3,12.7 4.4,13L2.3,14.6C2.1,14.8 2.1,15 2.2,15.3L4.2,18.7C4.3,18.9 4.6,19 4.8,18.9L7.3,17.9C7.8,18.3 8.4,18.6 9,18.9L9.4,21.5C9.4,21.8 9.7,22 9.9,22H13.9C14.1,22 14.4,21.8 14.4,21.5L14.8,18.9C15.4,18.6 16,18.3 16.5,17.9L19,18.9C19.2,19 19.5,18.9 19.6,18.7L21.6,15.3C21.8,15 21.7,14.8 21.5,14.6L19.4,13Z";
                default: return null;
            }
        }

        private void RenderCurrentPage()
        {
            if (_currentPage == null) return;
            var t = Themes[_themeIdx];
            if (_btnBack != null)
                _btnBack.Visibility = _navStack.Count > 0 ? Visibility.Visible : Visibility.Collapsed;
            _lblBreadcrumb.Text = _currentPage.Title;
            _lblBreadcrumb.Foreground = new SolidColorBrush(t.Border);
            _searchWrap.Visibility = _currentPage.HasSearch ? Visibility.Visible : Visibility.Collapsed;

            int count = _currentPage.Items.Count;
            if (count > 0) _currentPage.SelectedIndex = Math.Max(0, Math.Min(_currentPage.SelectedIndex, count - 1));
            _lblCounter.Text = count > 0 ? string.Format("{0} / {1}", _currentPage.SelectedIndex + 1, count) : "0 / 0";

            _menuList.Children.Clear();
            Border selectedBorder = null;

            for (int i = 0; i < count; i++)
            {
                int idx = i;
                var item = _currentPage.Items[i];
                bool isSel = (i == _currentPage.SelectedIndex);

                var row = new Border
                {
                    MinHeight = 30,
                    Padding = new Thickness(12, 7, 12, 7),
                    Margin = new Thickness(4, 1.5, 4, 1.5),
                    CornerRadius = new CornerRadius(6),
                    Cursor = Cursors.Hand,
                    BorderThickness = new Thickness(isSel ? 3 : 0, 0, 0, 0),
                    BorderBrush = isSel ? Brushes.White : Brushes.Transparent,
                    Background = isSel
                        ? (Brush)new LinearGradientBrush(t.Highlight1, t.Highlight2, 0)
                        : Brushes.Transparent
                };

                var g = new Grid { VerticalAlignment = VerticalAlignment.Center };
                string iconData = GetIconPathData(item.Icon);
                if (!string.IsNullOrEmpty(iconData))
                {
                    g.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(22) });
                    g.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
                    g.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

                    var iconPath = new System.Windows.Shapes.Path
                    {
                        Data = Geometry.Parse(iconData),
                        Fill = isSel ? Brushes.White : new SolidColorBrush(t.Border),
                        Stretch = Stretch.Uniform,
                        Width = 13,
                        Height = 13,
                        VerticalAlignment = VerticalAlignment.Center,
                        HorizontalAlignment = HorizontalAlignment.Left
                    };
                    Grid.SetColumn(iconPath, 0);
                    g.Children.Add(iconPath);
                }
                else
                {
                    g.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
                    g.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
                }

                string displayLabel = string.IsNullOrWhiteSpace(item.Label) ? "(Sin nombre)" : item.Label;
                var lbl = new TextBlock
                {
                    Text = displayLabel,
                    FontFamily = new FontFamily("Segoe UI"),
                    FontWeight = isSel ? FontWeights.SemiBold : FontWeights.Normal,
                    FontSize = 12.5,
                    VerticalAlignment = VerticalAlignment.Center,
                    Foreground = isSel ? Brushes.White : new SolidColorBrush(Color.FromRgb(226, 232, 240)),
                    TextTrimming = TextTrimming.CharacterEllipsis
                };
                Grid.SetColumn(lbl, !string.IsNullOrEmpty(iconData) ? 1 : 0);
                g.Children.Add(lbl);

                int rightCol = !string.IsNullOrEmpty(iconData) ? 2 : 1;

                UIElement rightEl = null;
                if (item.Kind == MenuItemKind.Submenu)
                {
                    rightEl = new TextBlock { Text = "›", FontSize = 15, FontWeight = FontWeights.Bold, Foreground = isSel ? Brushes.White : new SolidColorBrush(t.Border), Margin = new Thickness(8, -2, 0, 0) };
                }
                else if (item.Kind == MenuItemKind.Toggle && item.GetBool != null)
                {
                    bool on = item.GetBool();
                    rightEl = new Border
                    {
                        CornerRadius = new CornerRadius(4),
                        Padding = new Thickness(7, 1, 7, 1),
                        Background = on ? new SolidColorBrush(Color.FromRgb(34, 197, 94)) : new SolidColorBrush(Color.FromArgb(110, 51, 65, 85)),
                        Child = new TextBlock { Text = on ? "ON" : "OFF", FontSize = 10, FontWeight = FontWeights.Bold, Foreground = Brushes.White }
                    };
                }
                else if (item.Kind == MenuItemKind.Selector && item.GetValue != null)
                {
                    rightEl = new TextBlock
                    {
                        Text = "‹  " + item.GetValue() + "  ›",
                        FontFamily = new FontFamily("Segoe UI Semibold"),
                        FontSize = 11.5,
                        Foreground = isSel ? Brushes.White : new SolidColorBrush(Color.FromRgb(148, 163, 184)),
                        Margin = new Thickness(8, 0, 0, 0)
                    };
                }

                if (rightEl != null)
                {
                    Grid.SetColumn(rightEl, rightCol);
                    g.Children.Add(rightEl);
                }

                row.Child = g;
                row.MouseEnter += (s, e) =>
                {
                    if (_currentPage.SelectedIndex != idx)
                    {
                        _currentPage.SelectedIndex = idx;
                        RenderCurrentPage();
                    }
                };
                row.MouseLeftButtonDown += (s, e) =>
                {
                    _currentPage.SelectedIndex = idx;
                    ActivateSelected();
                    e.Handled = true;
                };
                row.MouseRightButtonDown += (s, e) => { PopPage(); e.Handled = true; };

                _menuList.Children.Add(row);
                if (isSel) selectedBorder = row;
            }

            if (count > 0)
                _lblDesc.Text = _currentPage.Items[_currentPage.SelectedIndex].Desc;
            if (selectedBorder != null)
                selectedBorder.BringIntoView();
        }

        private void ActivateSelected()
        {
            if (_currentPage == null || _currentPage.Items.Count == 0) return;
            var item = _currentPage.Items[_currentPage.SelectedIndex];
            if (item.Kind == MenuItemKind.Submenu && !string.IsNullOrEmpty(item.TargetMenuId))
            {
                PushPage(BuildSubPage(item.TargetMenuId));
            }
            else if (item.Kind == MenuItemKind.Toggle && item.GetBool != null && item.SetBool != null)
            {
                item.SetBool(!item.GetBool());
                RenderCurrentPage();
            }
            else if (item.Kind == MenuItemKind.Selector && item.OnActivate == null && item.OnStep != null)
            {
                item.OnStep(1);
                RenderCurrentPage();
            }
            else if (item.OnActivate != null)
            {
                item.OnActivate();
                RenderCurrentPage();
            }
        }

        private void StepSelected(int dir)
        {
            if (_currentPage == null || _currentPage.Items.Count == 0) return;
            var item = _currentPage.Items[_currentPage.SelectedIndex];
            if (item.Kind == MenuItemKind.Selector && item.OnStep != null)
            {
                item.OnStep(dir);
                RenderCurrentPage();
            }
            else if (dir < 0)
            {
                PopPage();
            }
            else if (item.Kind == MenuItemKind.Toggle && item.GetBool != null && item.SetBool != null)
            {
                item.SetBool(!item.GetBool());
                RenderCurrentPage();
            }
            else if (dir > 0 && item.Kind == MenuItemKind.Submenu && !string.IsNullOrEmpty(item.TargetMenuId))
            {
                ActivateSelected();
            }
        }

        // ==================== KEYBOARD NAVIGATION (GLOBAL WHEN VISIBLE) ====================

        private bool KeyPressed(int vk)
        {
            bool down = (Native.GetAsyncKeyState(vk) & 0x8000) != 0;
            bool prev;
            _prevKeys.TryGetValue(vk, out prev);
            _prevKeys[vk] = down;
            return down && !prev;
        }

        private void PollTrainerKeys()
        {
            if (Visibility != Visibility.Visible) return;
            if (_txtSearch != null && _txtSearch.IsKeyboardFocused) return;
            if (_currentPage == null || _currentPage.Items.Count == 0) return;

            if (KeyPressed(0x26) || KeyPressed(0x68)) // Up / Num8
            {
                _currentPage.SelectedIndex = (_currentPage.SelectedIndex - 1 + _currentPage.Items.Count) % _currentPage.Items.Count;
                RenderCurrentPage();
            }
            else if (KeyPressed(0x28) || KeyPressed(0x62)) // Down / Num2
            {
                _currentPage.SelectedIndex = (_currentPage.SelectedIndex + 1) % _currentPage.Items.Count;
                RenderCurrentPage();
            }
            else if (KeyPressed(0x25) || KeyPressed(0x64)) // Left / Num4
            {
                StepSelected(-1);
            }
            else if (KeyPressed(0x27) || KeyPressed(0x66)) // Right / Num6
            {
                StepSelected(1);
            }
            else if (KeyPressed(0x0D) || KeyPressed(0x65)) // Enter / Num5
            {
                ActivateSelected();
            }
            else if (KeyPressed(0x08) || KeyPressed(0x60) || KeyPressed(0x1B) || KeyPressed(0x51)) // Backspace / Num0 / Esc / Q
            {
                PopPage();
            }
        }

        // ==================== UNIVERSAL PORT AUTO-INJECTOR ====================

        private string FindCoreDllPath()
        {
            string embedded = EnsureEmbeddedCoreDll();
            if (embedded != null && File.Exists(embedded)) return Path.GetFullPath(embedded);
            string baseDir = AppDomain.CurrentDomain.BaseDirectory;
            string[] candidates = new[]
            {
                Path.Combine(baseDir, "GTAVI_ModCore.dll"),
                Path.Combine(baseDir, "mods", "GTAVI_ModCore.dll")
            };
            foreach (var c in candidates)
                if (File.Exists(c)) return Path.GetFullPath(c);
            return null;
        }

        private Process FindTargetGameProcess()
        {
            string[] portNames = new[] { "larp", "jaxe", "minixs", "darner", "game_scarlett_master", "americas" };
            int selfPid = Process.GetCurrentProcess().Id;
            foreach (var p in Process.GetProcesses())
            {
                try
                {
                    if (p.Id == selfPid || p.HasExited) continue;
                    string n = p.ProcessName.ToLowerInvariant();
                    if (n.Contains("launcher") || n.Contains("trainer") || n.Contains("modmenu")) continue;
                    if (portNames.Any(k => n == k || n.StartsWith(k + "-") || n.StartsWith(k + "_")))
                        return p;
                    string title = p.MainWindowTitle ?? "";
                    if (title.IndexOf("Americas", StringComparison.OrdinalIgnoreCase) >= 0 ||
                        title.IndexOf("LarpCity", StringComparison.OrdinalIgnoreCase) >= 0 ||
                        title.IndexOf("Grand Theft Auto VI", StringComparison.OrdinalIgnoreCase) >= 0)
                        return p;
                }
                catch { }
            }
            return null;
        }

        private bool IsPidAlive(int pid)
        {
            if (pid <= 0) return false;
            try
            {
                using (var p = Process.GetProcessById(pid))
                    return !p.HasExited;
            }
            catch { return false; }
        }

        private void ResetIpcState()
        {
            if (_acc != null) { try { _acc.Dispose(); } catch { } _acc = null; }
            if (_mmf != null) { try { _mmf.Dispose(); } catch { } _mmf = null; }
            _connected = false;
            _staleTicks = 0;
            _lastGameHb = 0;
        }

        private void TryAutoInject(bool manual = false)
        {
            if (!manual && (DateTime.UtcNow - _lastInjectTry).TotalSeconds < 2.0) return;
            _lastInjectTry = DateTime.UtcNow;

            Process target = FindTargetGameProcess();
            if (target == null)
            {
                _detectedPort = "Esperando juego...";
                _injectedPid = -1;
                if (manual) ShowToast("No hay ningún port ejecutándose.");
                return;
            }

            _detectedPort = target.ProcessName + ".exe";
            if (!manual && target.Id == _injectedPid) return;

            // Check if GTAVI_ModCore.dll is already loaded in target
            try
            {
                foreach (ProcessModule m in target.Modules)
                {
                    if (m.ModuleName.Equals("GTAVI_ModCore.dll", StringComparison.OrdinalIgnoreCase))
                    {
                        _injectedPid = target.Id;
                        if (manual) ShowToast("GTAVI_ModCore.dll ya activo en " + _detectedPort);
                        return;
                    }
                }
            }
            catch { }

            string dll = FindCoreDllPath();
            if (dll == null)
            {
                if (manual) ShowToast("No se encontró GTAVI_ModCore.dll");
                return;
            }

            IntPtr hProc = Native.OpenProcess(0x1F0FFF, false, target.Id);
            if (hProc == IntPtr.Zero)
            {
                int err = Marshal.GetLastWin32Error();
                if (err == 5)
                {
                    _detectedPort = "Requiere Admin (" + target.ProcessName + ")";
                    if (manual) ShowToast("Ejecuta ViceTrainer.exe como Administrador para conectar con " + target.ProcessName + ".exe");
                }
                return;
            }
            try
            {
                byte[] bytes = Encoding.Unicode.GetBytes(dll + "\0");
                IntPtr remote = Native.VirtualAllocEx(hProc, IntPtr.Zero, (UIntPtr)bytes.Length, 0x3000, 0x04);
                if (remote == IntPtr.Zero) return;
                UIntPtr written;
                if (!Native.WriteProcessMemory(hProc, remote, bytes, (UIntPtr)bytes.Length, out written)) return;
                IntPtr loadLib = Native.GetProcAddress(Native.GetModuleHandle("kernel32.dll"), "LoadLibraryW");
                IntPtr hThread = Native.CreateRemoteThread(hProc, IntPtr.Zero, UIntPtr.Zero, loadLib, remote, 0, IntPtr.Zero);
                if (hThread != IntPtr.Zero)
                {
                    Native.WaitForSingleObject(hThread, 2500);
                    Native.CloseHandle(hThread);
                    _injectedPid = target.Id;
                    ShowToast("Núcleo universal inyectado en " + _detectedPort);
                }
            }
            finally { Native.CloseHandle(hProc); }
        }

        // ==================== IPC BRIDGE & TELEMETRY ====================

        private bool EnsureIpc()
        {
            if (_acc != null) return true;
            try
            {
                _mmf = MemoryMappedFile.OpenExisting(@"Local\GTAVI_LarpModMenu_IPC", MemoryMappedFileRights.ReadWrite);
                _acc = _mmf.CreateViewAccessor(0, 4096, MemoryMappedFileAccess.ReadWrite);
                return true;
            }
            catch { return false; }
        }

        private static string VkToName(int vk)
        {
            int idx = Array.IndexOf(_hkVks, vk);
            return idx >= 0 ? _hkNames[idx] : "Off";
        }

        private void ResetDefaultHotkeys()
        {
            var defaults = new Dictionary<string, int>
            {
                { "tp_waypoint", 0x72 }, // F3
                { "repair_veh", 0x73 },  // F4
                { "clear_wanted", 0x74 },// F5
                { "toggle_god", 0x75 },  // F6
                { "super_nitro", 0x76 }, // F7
                { "swap_mandy", 0x77 },  // F8
                { "toggle_noclip", 0x78 }, // F9
                { "give_weapons", 0 },
                { "claim_veh", 0 },
                { "clear_tracker", 0 }
            };
            foreach (var hk in _hotkeys)
            {
                int v;
                if (defaults.TryGetValue(hk.Id, out v)) hk.Vk = v;
            }
        }

        private void InitHotkeys()
        {
            _hotkeys.Clear();
            _hotkeys.Add(new HotkeyBinding { Id = "tp_waypoint", Label = "Teletransporte al Marcador", Desc = "Viaja al Waypoint del mapa.", Vk = 0x72, Trigger = () => { SendCmd(Cmd.TELEPORT_WAYPOINT); ShowToast("Hotkey: TP al marcador"); } });
            _hotkeys.Add(new HotkeyBinding { Id = "repair_veh", Label = "Auto-Reparar Vehículo + Curar", Desc = "Repara tu auto y te cura al 100%.", Vk = 0x73, Trigger = () => { SendCmd(Cmd.REPAIR_VEHICLE); SendCmd(Cmd.HEAL_NOW); ShowToast("Hotkey: Vehículo reparado + Curado"); } });
            _hotkeys.Add(new HotkeyBinding { Id = "clear_wanted", Label = "Limpiar Policía (0 ★)", Desc = "Quita todas las estrellas de búsqueda.", Vk = 0x74, Trigger = () => { _wantedIdx = 0; SendCmd(Cmd.CLEAR_WANTED); ShowToast("Hotkey: Policía limpiada"); } });
            _hotkeys.Add(new HotkeyBinding { Id = "toggle_god", Label = "Alternar Modo Dios", Desc = "Activa/desactiva invencibilidad.", Vk = 0x75, Trigger = () => { _godMode = !_godMode; PushToggles(); UpdateQuickPills(); RenderCurrentPage(); ShowToast("Hotkey: Modo Dios " + (_godMode ? "ON" : "OFF")); } });
            _hotkeys.Add(new HotkeyBinding { Id = "super_nitro", Label = "Super Nitro (Impulso)", Desc = "Impulsa tu vehículo hacia adelante.", Vk = 0x76, Trigger = () => { SendCmd(Cmd.VEH_SUPER_NITRO, f0: 75f); ShowToast("Hotkey: Super Nitro!"); } });
            _hotkeys.Add(new HotkeyBinding { Id = "swap_mandy", Label = "Skinchange Mandy ★", Desc = "Transforma tu personaje en Mandy.", Vk = 0x77, Trigger = () => { SendCmd(Cmd.SWAP_CHARACTER, argU32: 2); ShowToast("Hotkey: Skinchange Mandy"); } });
            _hotkeys.Add(new HotkeyBinding { Id = "toggle_noclip", Label = "Alternar Modo Vuelo (NoClip)", Desc = "Activa/desactiva vuelo libre.", Vk = 0x78, Trigger = () => { _noclip = !_noclip; PushToggles(); RenderCurrentPage(); ShowToast("Hotkey: NoClip " + (_noclip ? "ON" : "OFF")); } });
            _hotkeys.Add(new HotkeyBinding { Id = "give_weapons", Label = "Dar Todas las Armas", Desc = "Equipa todo el arsenal.", Vk = 0, Trigger = () => { SendCmd(Cmd.GIVE_ALL_WEAPONS); ShowToast("Hotkey: Todas las armas"); } });
            _hotkeys.Add(new HotkeyBinding { Id = "claim_veh", Label = "Poner Auto a Tu Nombre", Desc = "Clona llaves y registra el auto actual.", Vk = 0, Trigger = () => { SendCmd(Cmd.REGISTER_PERSONAL_VEH, argU32: 150, argU32B: 31, str: ""); ShowToast("Hotkey: Auto a tu nombre"); } });
            _hotkeys.Add(new HotkeyBinding { Id = "clear_tracker", Label = "Quitar Rastreador del Auto", Desc = "Quita el rastreador policial del vehículo.", Vk = 0, Trigger = () => { SendCmd(Cmd.APPLY_TUNE_PRESET, argU32: 0, argU32B: 16); ShowToast("Hotkey: Rastreador eliminado"); } });

            string path = ResolveDataFile("hotkeys.ini");
            if (!File.Exists(path)) return;
            try
            {
                foreach (var line in File.ReadAllLines(path, Encoding.UTF8))
                {
                    var p = line.Split('=');
                    if (p.Length != 2) continue;
                    string id = p[0].Trim();
                    int vk;
                    if (int.TryParse(p[1].Trim(), out vk))
                    {
                        var hk = _hotkeys.FirstOrDefault(x => x.Id == id);
                        if (hk != null) hk.Vk = vk;
                    }
                }
            }
            catch { }
        }

        private void SaveHotkeys()
        {
            try
            {
                var lines = _hotkeys.Select(h => h.Id + "=" + h.Vk).ToArray();
                File.WriteAllLines(ResolveDataFile("hotkeys.ini"), lines, Encoding.UTF8);
            }
            catch { }
        }

        private void PollGlobalHotkeys()
        {
            if (_txtSearch != null && _txtSearch.IsKeyboardFocused) return;
            foreach (var hk in _hotkeys)
            {
                if (hk.Vk <= 0) continue;
                if (KeyPressed(hk.Vk))
                {
                    if (hk.Trigger != null) hk.Trigger();
                }
            }
        }

        private unsafe void OnTick(object sender, EventArgs e)
        {
            PollGlobalHotkeys();
            PollTrainerKeys();

            if (_toastBanner.Visibility == Visibility.Visible && DateTime.UtcNow > _toastUntil)
                _toastBanner.Visibility = Visibility.Collapsed;

            if ((DateTime.UtcNow - _lastCatalogLoad).TotalSeconds > 6)
                ReloadCatalogs();

            // If the previously injected game process exited, clear stale shared memory so we can auto-inject into a new session
            if (_injectedPid > 0 && !IsPidAlive(_injectedPid))
            {
                _injectedPid = -1;
                ResetIpcState();
            }

            if (!EnsureIpc())
            {
                _connected = false;
                TryAutoInject(false);
                _lblConnBadge.Text = "● " + _detectedPort.ToUpperInvariant();
                _lblConnBadge.Foreground = new SolidColorBrush(Color.FromRgb(253, 224, 71));
                _lblTelemetry.Text = _detectedPort.Contains(".exe") ? "Detectado: " + _detectedPort : "Esperando juego...";
                return;
            }

            try
            {
                IpcBlock blk;
                _acc.Read(0, out blk);
                if (blk.magic != 0x47544136)
                {
                    TryAutoInject(false);
                    return;
                }

                _acc.Write(12, ++_extHb); // ext_heartbeat

                if (blk.game_heartbeat != _lastGameHb)
                {
                    _lastGameHb = blk.game_heartbeat;
                    _staleTicks = 0;
                    _connected = true;
                }
                else if (++_staleTicks > 100)
                {
                    _connected = false;
                    // Check if a live game process needs injection (e.g., stale MMF from an earlier session)
                    Process live = FindTargetGameProcess();
                    if (live == null)
                    {
                        _detectedPort = "Esperando juego...";
                        ResetIpcState();
                        _lblConnBadge.Text = "● ESPERANDO JUEGO...";
                        _lblConnBadge.Foreground = new SolidColorBrush(Color.FromRgb(253, 224, 71));
                        _lblTelemetry.Text = "Universal · Abre el juego en cualquier port";
                        return;
                    }
                    else if (live.Id != _injectedPid)
                    {
                        TryAutoInject(false);
                    }
                }

                if (_connected)
                {
                    _lblConnBadge.Text = "● CONECTADO";
                    _lblConnBadge.Foreground = new SolidColorBrush(Color.FromRgb(74, 222, 128));
                    string portTag = _detectedPort.Contains(".exe") ? _detectedPort : "Universal";
                    _lblTelemetry.Text = blk.in_world != 0
                        ? string.Format(CultureInfo.InvariantCulture, "HP {0:0}/{1:0}  ·  ${2:N0}  ·  ★{3}  ·  {4:00}:{5:00}  ·  {6:0} FPS",
                            blk.health, blk.max_health, blk.cash, blk.wanted, blk.clock_hour, blk.clock_min, blk.fps)
                        : "Conectado (" + portTag + ") · En menú principal / cargando mundo...";

                    byte[] msgBuf = new byte[128];
                    for (int i = 0; i < 128; i++) msgBuf[i] = blk.status_msg[i];
                    int z = Array.IndexOf(msgBuf, (byte)0);
                    string sMsg = Encoding.UTF8.GetString(msgBuf, 0, z >= 0 ? z : 128).Trim();
                    if (!string.IsNullOrEmpty(sMsg) && sMsg != _lastStatusMsg)
                    {
                        _lastStatusMsg = sMsg;
                        ShowToast(sMsg);
                    }
                }
                else
                {
                    _lblConnBadge.Text = "● EN PAUSA / CARGANDO";
                    _lblConnBadge.Foreground = new SolidColorBrush(Color.FromRgb(251, 191, 36));
                    _lblTelemetry.Text = "Detectado (" + _detectedPort + ") · Esperando tick del juego...";
                }
            }
            catch
            {
                ResetIpcState();
            }
        }

        private void PushToggles()
        {
            if (!EnsureIpc()) return;
            try
            {
                IpcBlock blk;
                _acc.Read(0, out blk);
                blk.god_mode = (byte)(_godMode ? 1 : 0);
                blk.infinite_armor = (byte)(_infArmor ? 1 : 0);
                blk.infinite_stamina = (byte)(_infStamina ? 1 : 0);
                blk.no_ragdoll = (byte)(_noRagdoll ? 1 : 0);
                blk.never_wanted = (byte)(_neverWanted ? 1 : 0);
                blk.infinite_ammo = (byte)(_infAmmo ? 1 : 0);
                blk.no_reload = (byte)(_noReload ? 1 : 0);
                blk.unlimited_carry = (byte)(_unlimCarry ? 1 : 0);
                blk.noclip = (byte)(_noclip ? 1 : 0);
                blk.freeze_clock = (byte)(_freezeClock ? 1 : 0);
                blk.vehicle_invincible = (byte)(_vehInv ? 1 : 0);
                blk.vehicle_auto_repair = (byte)(_vehAutoRep ? 1 : 0);
                blk.run_speed_idx = _runSpeedIdx;
                blk.super_jump_idx = _superJumpIdx;
                blk.noclip_speed_idx = _noclipSpeedIdx;
                blk.vehicle_power_idx = _vehPowerIdx;
                blk.toggles_seq = ++_togglesSeq;
                _acc.Write(0, ref blk);
            }
            catch { }
        }

        private unsafe void SendCmd(uint id, ulong argU64 = 0, uint argU32 = 0, uint argU32B = 0, float f0 = 0, float f1 = 0, float f2 = 0, string str = "")
        {
            if (!EnsureIpc()) { ShowToast("Juego no conectado todavía"); return; }
            try
            {
                IpcBlock blk;
                _acc.Read(0, out blk);
                blk.cmd_id = id;
                blk.arg_u64 = argU64;
                blk.arg_u32 = argU32;
                blk.arg_u32_b = argU32B;
                blk.arg_f32[0] = f0;
                blk.arg_f32[1] = f1;
                blk.arg_f32[2] = f2;
                blk.arg_f32[3] = 0;
                byte[] sb = Encoding.UTF8.GetBytes(str ?? "");
                int len = Math.Min(sb.Length, 63);
                for (int i = 0; i < 64; i++) blk.arg_str[i] = i < len ? sb[i] : (byte)0;
                blk.cmd_seq = ++_cmdSeq;
                _acc.Write(0, ref blk);
            }
            catch { }
        }

        private void TeleportTo(float x, float y, float z, string name)
        {
            SendCmd(Cmd.TELEPORT_TO, f0: x, f1: y, f2: z);
            ShowToast("TP → " + name);
        }

        // ==================== CATALOG LOADERS ====================

        private string ResolveDataFile(string fileName)
        {
            return Path.Combine(DataDir, fileName);
        }

        private void ReloadCatalogs()
        {
            _lastCatalogLoad = DateTime.UtcNow;
            _vehicles = LoadSimpleCatalog(ResolveDataFile("modmenu_vehicles.txt"), true);
            _weapons = LoadSimpleCatalog(ResolveDataFile("modmenu_weapons.txt"), false);
            _apparel = LoadApparelCatalog(ResolveDataFile("modmenu_apparel.txt"));
            _worn = LoadApparelCatalog(ResolveDataFile("modmenu_worn.txt"));
            _garage = LoadGarage(ResolveDataFile("modmenu_garage.txt"));
        }

        private static List<CatalogItem> LoadSimpleCatalog(string path, bool is64)
        {
            var res = new List<CatalogItem>();
            if (!File.Exists(path)) return res;
            try
            {
                foreach (var line in File.ReadAllLines(path, Encoding.UTF8))
                {
                    var p = line.Split('|');
                    if (p.Length < 2) continue;
                    ulong h;
                    if (ulong.TryParse(p[0].Trim(), NumberStyles.HexNumber, CultureInfo.InvariantCulture, out h))
                    {
                        string name;
                        if (is64 && p.Length >= 3)
                        {
                            string make = p[1].Trim();
                            string model = p[2].Trim();
                            if (!string.IsNullOrEmpty(make) && !string.IsNullOrEmpty(model) && !model.StartsWith(make, StringComparison.OrdinalIgnoreCase))
                                name = make + " " + model;
                            else
                                name = !string.IsNullOrEmpty(model) ? model : make;
                        }
                        else
                        {
                            name = p[1].Trim();
                        }
                        if (string.IsNullOrWhiteSpace(name))
                            name = (is64 ? "Vehículo #" : "Arma #") + h.ToString("X8");
                        res.Add(new CatalogItem { Hash = h, Name = name });
                    }
                }
            }
            catch { }
            return res;
        }

        private static List<CatalogItem> LoadApparelCatalog(string path)
        {
            var res = new List<CatalogItem>();
            if (!File.Exists(path)) return res;
            try
            {
                foreach (var line in File.ReadAllLines(path, Encoding.UTF8))
                {
                    var p = line.Split('|');
                    if (p.Length < 2) continue;
                    ulong h;
                    if (!ulong.TryParse(p[0].Trim(), NumberStyles.HexNumber, CultureInfo.InvariantCulture, out h)) continue;
                    uint th = 0;
                    string name = p.Length >= 3 ? p[2].Trim() : p[1].Trim();
                    if (p.Length >= 3) uint.TryParse(p[1].Trim(), NumberStyles.HexNumber, CultureInfo.InvariantCulture, out th);
                    res.Add(new CatalogItem { Hash = h, TypeHash = th, Name = name });
                }
            }
            catch { }
            return res;
        }

        private static List<GarageEntry> LoadGarage(string path)
        {
            var res = new List<GarageEntry>();
            if (!File.Exists(path)) return res;
            try
            {
                foreach (var line in File.ReadAllLines(path, Encoding.UTF8))
                {
                    if (string.IsNullOrWhiteSpace(line) || line.StartsWith("#")) continue;
                    var p = line.Split('|');
                    if (p.Length < 5) continue;
                    ulong h; uint pwr;
                    if (ulong.TryParse(p[0].Trim(), NumberStyles.HexNumber, CultureInfo.InvariantCulture, out h) &&
                        uint.TryParse(p[2].Trim(), out pwr))
                    {
                        res.Add(new GarageEntry
                        {
                            Hash = h,
                            Alias = p[1].Trim(),
                            PowerPct = pwr,
                            Invincible = p[3].Trim() == "1",
                            AutoRepair = p[4].Trim() == "1"
                        });
                    }
                }
            }
            catch { }
            return res;
        }

        [STAThread]
        public static void Main()
        {
            var app = new Application();
            app.Run(new TrainerWindow());
        }
    }
}
