using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Media;
using System.Runtime.InteropServices;
using System.Text.Json;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;
using Forms = System.Windows.Forms;

namespace Praline;

internal sealed class Pet : Window
{
    [StructLayout(LayoutKind.Sequential)] struct NativeRect { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out NativeRect rect);
    [DllImport("user32.dll")] static extern bool IsIconic(IntPtr h);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    readonly Canvas layer = new();
    readonly Image sprite = new(), dish = new(), toy = new();
    readonly Forms.NotifyIcon icon = new();
    readonly Dictionary<string, BitmapSource> cache = new();
    readonly Queue<string> recent = new();
    readonly Queue<(string clip, double duration)> queue = new();
    static readonly string root = AppContext.BaseDirectory;
    static readonly string home = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Praline");
    Dictionary<string, int> frames = new();
    Dictionary<string, double[][]> grips = new();
    Vector grabOffset;
    readonly Window settings = new() { Title = "Praline", Width = 406, Height = 562, ResizeMode = ResizeMode.NoResize, Topmost = true, ShowInTaskbar = false, Background = Brushes.WhiteSmoke, WindowStartupLocation = WindowStartupLocation.CenterScreen };
    readonly TextBlock stats = new() { FontSize = 14, LineHeight = 24, TextWrapping = TextWrapping.Wrap };
    readonly System.Diagnostics.Stopwatch clock = System.Diagnostics.Stopwatch.StartNew();
    readonly SoundPlayer voice = new();
    readonly Random dice = new();
    Companion mind = new();
    string breed = "Roux", clip = "idle", snack = "", play = "Aucun", lastHit = "", trial = "";
    bool paused, drag, muted, closing, hit, perches = true;
    double x, y, fromX, fromY, toX, toY, t, span = 1, scale = 1.6, last, saved, ready, nextScan, ground, duration, peak, alpha;
    double dishX, ballX, ballV, startNeed, consumed, previousX, turnAt;
    int dir = 1, swings, sign;
    IntPtr ledge, destination;
    Rect area;
    Point prev;
    string Diary => Path.Combine(home, breed + ".json");
    [STAThread]
    public static void Main(string[] args)
    {
        if (args.Contains("--test"))
        {
            foreach (var name in new[] { "Roux", "Maine" })
            {
                var info = JsonSerializer.Deserialize<Dictionary<string, int>>(File.ReadAllText(Path.Combine(root, "Frames", name, "clips.json")))!;
                foreach (var (clip, count) in info) for (int i = 0; i < count; i++)
                    if (!File.Exists(Path.Combine(root, "Frames", name, $"{clip}-{i}.png"))) throw new FileNotFoundException(clip);
            }
            return;
        }
        using var guard = new System.Threading.Mutex(true, "Local\\PralineDesktopCat", out bool unique);
        if (!unique) return;
        var app = new Application { ShutdownMode = ShutdownMode.OnMainWindowClose };
        app.Run(new Pet());
    }
    BitmapSource Png(string file)
    {
        if (cache.TryGetValue(file, out var found)) return found;
        using var input = File.OpenRead(Path.Combine(root, file));
        var png = BitmapFrame.Create(input, BitmapCreateOptions.PreservePixelFormat, BitmapCacheOption.OnLoad);
        png.Freeze();
        if (recent.Count >= 96) cache.Remove(recent.Dequeue());
        recent.Enqueue(file);
        return cache[file] = png;
    }
    public Pet()
    {
        WindowStyle = WindowStyle.None;
        AllowsTransparency = true;
        Background = Brushes.Transparent;
        ShowInTaskbar = false; ShowActivated = false; Topmost = true; ResizeMode = ResizeMode.NoResize;
        Content = layer;
        foreach (var img in new[] { sprite, dish, toy })
        {
            layer.Children.Add(img);
            RenderOptions.SetBitmapScalingMode(img, BitmapScalingMode.HighQuality);
        }
        dish.IsHitTestVisible = false;
        sprite.RenderTransformOrigin = new Point(.5, .5);
        sprite.MouseRightButtonDown += (_, e) =>
        {
            if (paused) return;
            Clear();
            var mouse = Pointer();
            var neck = grips["lift"][0];
            grabOffset = new Vector(x - mouse.X + dir * neck[0] * scale, y - mouse.Y - neck[1] * scale);
            drag = true;
            sprite.CaptureMouse();
            Start("lift", .30);
            e.Handled = true;
        };
        sprite.MouseRightButtonUp += (_, _) => Release();
        sprite.LostMouseCapture += (_, _) => Release();
        sprite.MouseLeftButtonDown += (_, _) => Petting();
        toy.MouseLeftButtonDown += (_, _) => { ballV = 230 * dir; };
        area = SystemParameters.WorkArea;
        x = area.Left + area.Width * .43;
        y = ground = area.Bottom;
        if (File.Exists(Path.Combine(home, "settings.json")))
        {
            try
            {
                var conf = JsonSerializer.Deserialize<Preferences>(File.ReadAllText(Path.Combine(home, "settings.json")));
                if (conf != null)
                {
                    breed = conf.Cat == "Maine" ? "Maine" : "Roux"; scale = Math.Clamp(conf.Size, 1, 2.25); muted = conf.Muted; perches = conf.Windows;
                }
            }
            catch (JsonException) { }
        }
        LoadCat();
        Panel();
        using var bitmap = new System.Drawing.Bitmap(Path.Combine(root, "Portraits", breed + ".png"));
        using var small = new System.Drawing.Bitmap(bitmap, 64, 48);
        var handle = small.GetHicon();
        icon.Icon = (System.Drawing.Icon)System.Drawing.Icon.FromHandle(handle).Clone();
        DestroyIcon(handle);
        icon.Text = "Praline"; icon.Visible = true;
        icon.MouseClick += (_, _) => Dispatcher.Invoke(() => { if (settings.IsVisible) settings.Hide(); else { Info(); settings.Show(); settings.Activate(); } });
        Closing += (_, _) => { closing = true; Save(); settings.Close(); icon.Dispose(); voice.Dispose(); };
        Loaded += (_, _) =>
        {
            var timer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(16) };
            timer.Tick += (_, _) => Tick();
            timer.Start(); Tick();
        };
    }
    [DllImport("user32.dll")] static extern bool DestroyIcon(IntPtr h);
    record Preferences(string Cat, double Size, bool Muted, bool Windows);
    void Save()
    {
        try
        {
            mind.Save(Diary);
            File.WriteAllText(Path.Combine(home, "settings.json"), JsonSerializer.Serialize(new Preferences(breed, scale, muted, perches)));
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { icon.Text = "Praline · Sauvegarde indisponible"; }
        saved = clock.Elapsed.TotalSeconds;
    }
    void LoadCat()
    {
        grips = JsonSerializer.Deserialize<Dictionary<string, double[][]>>(File.ReadAllText(Path.Combine(root, "Frames", breed, "grip.json")))!;
        frames = JsonSerializer.Deserialize<Dictionary<string, int>>(File.ReadAllText(Path.Combine(root, "Frames", breed, "clips.json")))!;
        mind = Companion.Load(Diary); Clear(); Start("idle", 1.3);
    }
    void Panel()
    {
        settings.Closing += (_, e) => { if (!closing) { e.Cancel = true; settings.Hide(); } };
        StackPanel box = new() { Margin = new Thickness(22) };
        settings.Content = box;
        var title = new TextBlock { Text = "Praline", FontSize = 24, FontWeight = FontWeights.SemiBold };
        box.Children.Add(title);
        ComboBox Pick(string[] names, int index, Action<int> change)
        {
            var picker = new ComboBox { ItemsSource = names, SelectedIndex = index, Height = 31, Margin = new Thickness(0, 7, 0, 0), VerticalContentAlignment = VerticalAlignment.Center };
            picker.SelectionChanged += (_, _) => change(picker.SelectedIndex);
            box.Children.Add(picker);
            return picker;
        }
        Pick(["Chat de gouttière roux", "Maine Coon"], breed == "Roux" ? 0 : 1, i =>
        {
            Save(); breed = i == 0 ? "Roux" : "Maine"; LoadCat(); Recall(); Save(); Info();
        });
        Pick(["Petit", "Moyen", "Grand"], scale <= 1 ? 0 : scale < 2 ? 1 : 2, i => { scale = new[] { 1, 1.6, 2.25 }[i]; Recall(); });
        stats.Margin = new Thickness(0, 12, 0, 7); stats.Height = 148; box.Children.Add(stats);
        void Row(params (string label, Action act)[] items)
        {
            var row = new System.Windows.Controls.Primitives.UniformGrid { Rows = 1, Margin = new Thickness(0, 7, 0, 0) };
            foreach (var item in items)
            {
                var btn = new Button { Content = item.label, Height = 34, Margin = new Thickness(2, 0, 2, 0) };
                btn.Click += (_, _) => { item.act(); Info(); };
                row.Children.Add(btn);
            }
            box.Children.Add(row);
        }
        Row(("Nourrir", () => Offer("repas")), ("Donner à boire", () => Offer("eau")), ("Cataire", () => Offer("cataire")));
        Pick(["Sans jouet", "Laser", "Pelote", "Plume"], 0, i => { play = new[] { "Aucun", "Laser", "Pelote", "Plume" }[i]; ballX = x + 60 * scale; ballV = 0; settings.Hide(); });
        var sounds = new CheckBox { Content = "Sons du chat", IsChecked = !muted, Margin = new Thickness(0, 10, 0, 3) };
        sounds.Click += (_, _) => { muted = sounds.IsChecked != true; if (muted) voice.Stop(); };
        box.Children.Add(sounds);
        var windows = new CheckBox { Content = "Sauter sur les fenêtres", IsChecked = perches };
        windows.Click += (_, _) => { perches = windows.IsChecked == true; if (!perches) Recall(); };
        box.Children.Add(windows);
        box.Children.Add(new TextBlock { Text = "Clic gauche pour caresser · Clic droit pour porter", Margin = new Thickness(0, 12, 0, 4), Foreground = Brushes.DimGray });
        Row(("Pause / Reprise", () => { paused = !paused; voice.Stop(); }), ("Rappeler", Recall), ("Quitter", Close));
    }
    void Info()
    {
        string mood = paused ? "En pause" : snack == "repas" ? "À table" : snack == "eau" ? "Désaltération" : snack == "cataire" ? "Cataire" : mind.Stress > .86 ? "Agacé" : mind.Water < .2 ? "Assoiffé" : mind.Food < .2 ? "Affamé" : mind.Energy < .26 ? "Fatigué" : mind.Trust > .5 ? "En confiance" : "Curieux";
        stats.Text = $"{mood}    {(mind.Wait > 0 ? "·  Cataire dans " + Math.Ceiling(mind.Wait) + " s" : "")}\nSatiété  {mind.Food:P0}      Hydratation  {mind.Water:P0}\nÉnergie  {mind.Energy:P0}      Confiance  {mind.Trust:P0}\n" + mind.Summary();
    }
    void Sound(string name)
    {
        if (muted) return;
        voice.SoundLocation = Path.Combine(root, "Sons", name + ".wav");
        voice.Play();
    }
    void Clear() { queue.Clear(); snack = ""; trial = ""; dish.Source = null; }
    void Recall() { drag = false; sprite.ReleaseMouseCapture(); Clear(); x = area.Left + area.Width * .48; y = ground = area.Bottom; ledge = 0; Start("idle", 1.2); }
    void Start(string film, double seconds) { clip = film; span = seconds; t = 0; }
    void Add(string film, double seconds) => queue.Enqueue((film, seconds));
    void Next() { if (queue.TryDequeue(out var a)) Start(a.clip, a.duration); else Start("idle", 1.5); }
    bool Free => !drag && snack == "" && queue.Count == 0 && clip is "idle" or "walk" or "run" or "look";
    void Petting()
    {
        if (paused || drag || snack != "" || clip is "fall" or "jump" or "launch" or "recoil") return;
        var mouse = Pointer();
        double side = (mouse.X - x) * dir / scale;
        string spot = side > 15 ? "la tête" : side < -31 ? "la queue" : (y - mouse.Y) / scale < 31 ? "le ventre" : "le dos";
        double favor = mind.Predict(spot);
        mind.Stress += (spot == "la tête" ? .16 : spot == "le dos" ? .25 : .63) * (1 - .42 * favor);
        bool annoyed = mind.Stress > 1 + .38 * mind.Trust;
        mind.Learn(spot, annoyed ? -.91 : spot is "le ventre" or "la queue" ? -.36 : .90);
        Clear();
        mind.Trust = Math.Clamp(mind.Trust + (annoyed ? -.17 : .07), 0, 1);
        Start(annoyed ? "recoil" : spot == "la tête" ? "nuzzle" : spot == "le dos" ? "arch" : spot == "le ventre" ? "belly" : "flick", annoyed ? .72 : 1.26 + favor * .32);
        if (annoyed) Sound("Feulement"); else if (spot is "la tête" or "le dos") Sound("Ronron");
        Save();
    }
    void Offer(string what)
    {
        if (snack != "" || drag || what == "cataire" && mind.Wait > 0 || what == "repas" && mind.Food > .996 || what == "eau" && mind.Water > .996) return;
        if (clip is "jump" or "launch" or "fall" || ledge != 0) Recall();
        paused = false; Clear(); settings.Hide(); snack = what;
        startNeed = what == "repas" ? mind.Food : mind.Water; consumed = 0;
        var sign = x > area.Left + area.Width / 2 ? -1 : 1;
        if (dir != sign) Add("turn", .43);
        var route = Math.Max(0, Math.Min(125, Math.Max(x - area.Left, area.Right - x) / scale - 76));
        toX = x + sign * route * scale;
        dishX = toX + sign * scale * (what == "cataire" ? 37 : 49);
        if (what == "repas") { Add("eager", .43); Sound("Miaou"); }
        var urgency = 1 + (.5 - startNeed) * .55 + .29 * mind.Predict("les repas", 1 - startNeed);
        Add(what == "repas" ? "run" : "walk", Math.Max(.22, route / (what == "repas" ? 220 * urgency : 103)));
        if (what == "cataire")
        {
            Add("sniff", 1.4); Add("rub", 1.9); Sound("Ronron");
            var lively = dice.NextDouble() < .19 + mind.Energy * .45 + .18 * mind.Predict("la cataire");
            Add(lively ? "curl" : "settle", 1.2); Add(lively ? "wriggle" : "loaf", 2.3); Add(lively ? "uncurl" : "rise", 1.3);
        }
        else Add(what == "repas" ? "eat" : "drink", 4.4);
        fromX = x; Next();
    }
    Point Pointer()
    {
        var p = Forms.Cursor.Position;
        double dpi = VisualTreeHelper.GetDpi(this).DpiScaleX;
        return new Point(p.X / dpi, p.Y / dpi);
    }
    void Release()
    {
        if (!drag) return;
        drag = false; sprite.ReleaseMouseCapture();
        Fly(Within(x), area.Bottom, 0, true);
    }
    double Within(double value) => Math.Clamp(value, area.Left + scale * 49, area.Right - scale * 49);
    bool Edge(IntPtr id, out Rect bounds)
    {
        bounds = Rect.Empty;
        if (id == 0 || !IsWindowVisible(id) || IsIconic(id) || !GetWindowRect(id, out var b)) return false;
        double dpi = VisualTreeHelper.GetDpi(this).DpiScaleX;
        bounds = new Rect(b.Left / dpi, b.Top / dpi, Math.Max(0, b.Right - b.Left) / dpi, Math.Max(0, b.Bottom - b.Top) / dpi);
        return bounds.Width > 160 * scale && bounds.Top > area.Top + 94 * scale && bounds.Top < area.Bottom - 40;
    }
    void Fly(double end, double top, IntPtr id, bool drop = false)
    {
        Clear(); fromX = x; fromY = y; toX = end; toY = top; destination = id;
        peak = drop ? 0 : Math.Min(72 * scale, Math.Max(0, Math.Min(y, top) - area.Top - 101 * scale));
        double a = Math.Sqrt(Math.Max(0, fromY - toY) + peak), b = Math.Sqrt(Math.Max(0, toY - fromY) + peak);
        alpha = a / (a + b + .001);
        duration = Math.Max(.25, Math.Sqrt(2 / 2340.0) * (a + b));
        if (!drop)
        {
            if ((toX - x) * dir < 0) Add("turn", .43);
            Add("launch", .36 + Math.Min(.32, Math.Abs(y - top) / 780));
        }
        Add(drop ? "fall" : "jump", duration); Add("land", .37); Next();
    }
    void Roam()
    {
        if (ledge != 0) { Fly(Within(x + dir * 148 * scale), area.Bottom, 0); return; }
        var front = GetForegroundWindow();
        if (perches && Edge(front, out var edge) && area.Bottom - edge.Top < 302 * scale && dice.NextDouble() < .76)
        {
            var stop = Within(Math.Clamp(x + dir * 65 * scale, edge.Left + 60 * scale, edge.Right - 60 * scale));
            if (Math.Abs(x - stop) < 310 * scale) { Fly(stop, edge.Top, front); return; }
        }
        if (mind.Energy < .3 || dice.Next(8) == 0) { Add("settle", 1.6); Add("loaf", 7); Add("rise", 1.5); Next(); return; }
        if (dice.Next(4) == 0) { Start(dice.Next(2) == 0 ? "groom" : "stretch", 3.9); return; }
        fromX = x; toX = Within(x + (x > area.Left + area.Width / 2 ? -1 : 1) * scale * dice.Next(102, 318));
        if ((toX - x) * dir < 0) Add("turn", .47);
        bool run = dice.Next(3) == 0;
        Add(run ? "run" : "walk", Math.Max(.45, Math.Abs(toX - x) / scale / (run ? 251 : 105))); Next();
    }
    void Tick()
    {
        double now = clock.Elapsed.TotalSeconds, dt = Math.Min(.05, now - last); last = now;
        if (now > saved + 15) Save();
        if (settings.IsVisible) Info();
        if (paused && !drag) return;
        area = SystemParameters.WorkArea;
        mind.Age(dt, clip is "sleep" or "loaf");
        var p = Pointer(); double moved = (p - prev).Length; prev = p;
        if (drag && grips.TryGetValue(clip, out var grip))
        {
            var nape = grip[Math.Min(grip.Length - 1, (int)(grip.Length * (clip == "lift" ? t / span : t / 1.4 % 1)))];
            double smooth = clip == "lift" ? Math.Pow(Math.Max(0, 1 - t / .18), 2) : 0;
            x = p.X - dir * nape[0] * scale + grabOffset.X * smooth;
            y = p.Y + nape[1] * scale + grabOffset.Y * smooth;
        }
        if (ledge != 0 && now > nextScan && clip is not ("fall" or "jump" or "launch") && !drag)
        {
            nextScan = now + .2;
            if (!Edge(ledge, out var edge) || Math.Abs(edge.Top - ground) > 3 || x < edge.Left || x > edge.Right) Fly(Within(x), area.Bottom, 0, true);
        }
        var focus = p;
        if (play == "Pelote")
        {
            ballX += ballV * dt; ballV *= Math.Exp(-dt * 1.65);
            if (ballX > area.Right - 16 || ballX < area.Left + 16) { ballV *= -.7; ballX = Math.Clamp(ballX, area.Left + 16, area.Right - 16); }
            focus = new Point(ballX, area.Bottom - 10 * scale);
        }
        if (play == "Plume") focus = new Point(p.X + 19 * Math.Sin(8 * now), p.Y + 47 * scale);
        var dx = (focus.X - x) / scale; var dy = (y - focus.Y) / scale;
        if (!settings.IsVisible && Free && now > ready)
        {
            var change = p.X - previousX;
            if (Math.Abs(change) > 13)
            {
                if (now - turnAt > .61) swings = 0;
                if (sign != Math.Sign(change)) { swings++; turnAt = now; sign = Math.Sign(change); }
                previousX = p.X;
            }
            bool call = swings >= 4;
            if (call || play != "Aucun" && (moved > 1 || play == "Pelote") || moved > 1 && Math.Abs(dx) < 85 && dy > 0 && dy < 108)
            {
                swings = 0;
                string cue = play == "Aucun" ? "le pointeur" : play == "Pelote" ? "la pelote" : play == "Plume" ? "la plume" : "le laser";
                double interest = mind.Predict(cue);
                ready = now + 2.25 - .52 * interest;
                if (dx * dir < 0) Add("turn", .43);
                Add("focus", .64 - .2 * interest);
                if (Math.Abs(dx) > 64 && ledge == 0)
                {
                    fromX = x; toX = Within(focus.X - Math.Sign(dx) * 46 * scale);
                    Add("run", Math.Max(.32, Math.Abs(toX - x) / (248 * scale)));
                }
                string action = dy < 25 ? "catch" : dy > 63 ? "reach" : "swat";
                if (lastHit == action && dice.Next(2) == 0) Add("look", .37);
                Add(action, action == "reach" ? 1.07 : .54 + dice.NextDouble() * .19);
                lastHit = action; trial = cue; hit = false; Next();
            }
        }
        t += dt;
        double f = Math.Min(1, t / span);
        double ease = f * f * (3 - 2 * f), phase = f;
        if (clip is "walk" or "run")
        {
            x = fromX + (toX - fromX) * ease;
            phase = Math.Abs(x - fromX) / (scale * (clip == "walk" ? 60 : 144)) % 1;
        }
        else if (clip is "jump" or "fall")
        {
            x = fromX + (toX - fromX) * f;
            y = fromY + (toY - fromY) * f - 1170 * duration * duration * f * (1 - f);
            if (clip == "jump") phase = f < alpha ? .5 * f / alpha : .5 + .5 * (f - alpha) / (1 - alpha);
        }
        else if (clip is "eat" or "drink")
        {
            consumed = Math.Clamp((f - .16) / .67, 0, 1);
            if (clip == "eat") mind.Food = Math.Min(1, startNeed + .56 * consumed); else mind.Water = Math.Min(1, startNeed + .68 * consumed);
        }
        else if (clip is "swat" or "reach" or "catch" && !hit && f > .25 && f < .64 && Math.Abs(dx - 46 * dir) < 16 && Math.Abs(dy - (clip == "reach" ? 91 : clip == "catch" ? 15 : 39)) < 19)
        {
            hit = true; if (play == "Pelote") ballV = dir * scale * 180;
        }
        if (clip == "held") phase = t / 1.4 % 1;
        if (clip is "rise" or "uncurl") phase = 1 - phase;
        if (clip == "idle") phase = t / 1.65 % 1;
        string name = clip == "rise" ? "settle" : clip == "uncurl" ? "curl" : clip;
        int n = frames[name];
        sprite.Source = Png($"Frames/{breed}/{name}-{Math.Clamp((int)(phase * n), 0, n - 1)}.png");
        Width = 500 * scale; Height = 216 * scale; Left = x - 250 * scale; Top = y - 165 * scale;
        void Place(Image item, double px, double py, double w, double h)
        {
            item.Width = w * scale; item.Height = h * scale;
            Canvas.SetLeft(item, (250 + px - w / 2) * scale); Canvas.SetTop(item, (165 - py - h / 2) * scale);
        }
        Place(sprite, 0, 60, 192, 144); sprite.RenderTransform = new ScaleTransform(dir, 1);
        if (snack != "")
        {
            dish.Source = Png($"Jouets/{snack}-{(int)(consumed * 12)}.png");
            Place(dish, (dishX - x) / scale, snack == "cataire" ? 5 : 9, 38, 38);
        }
        else dish.Source = null;
        if (snack == "" && play != "Aucun" && Math.Abs(dx) < 233 && dy < 150 && dy > -36)
        {
            toy.Source = play == "Laser" ? Laser() : Png($"Jouets/{(play == "Pelote" ? "laine" : "plume")}-{(int)(now * 21) % 48}.png");
            double w = play == "Laser" ? 7 : play == "Pelote" ? 25 : 42; Place(toy, dx, dy, w, w);
        }
        else toy.Source = null;
        if (f >= 1 && clip != "held")
        {
            if (clip == "turn") dir = -dir;
            if (clip == "lift") { Start("held", 1.4); return; }
            if (clip is "jump" or "fall") { y = ground = toY; ledge = destination; }
            if (clip is "swat" or "reach" or "catch" && trial != "")
            {
                mind.Learn(trial, hit ? .94 : -.34); mind.Attempts++; if (hit) mind.Hits++; trial = ""; Save();
            }
            if (queue.Count > 0) Next();
            else if (snack != "")
            {
                if (snack == "cataire") { mind.Wait = 90; mind.Stress = 0; }
                mind.Learn(snack == "repas" ? "les repas" : snack == "eau" ? "l’eau" : "la cataire", .77, 1 - startNeed);
                mind.Trust = Math.Min(1, mind.Trust + .036); snack = ""; Save(); Start("idle", 1.4);
            }
            else if (clip == "idle") Roam();
            else Start("idle", 1.2 + dice.NextDouble() * 1.8);
        }
    }
    static DrawingImage Laser() => new(new GeometryDrawing(Brushes.Crimson, new Pen(Brushes.MistyRose, 1), new EllipseGeometry(new Point(4, 4), 3, 3)));
}
