param(
    [Parameter(Mandatory = $true)][string]$Exe,
    [string]$Output = (Join-Path $env:TEMP "micforge-restore"),
    [int[]]$Cases = (0..6),
    [ValidateSet("Taskbar", "Tray")][string[]]$Routes = @("Taskbar", "Tray"),
    [int]$Cycles = 50,
    [int]$LongCycles = 3,
    [int]$LongSeconds = 300,
    [int]$MinMs = 1000,
    [int]$MaxMs = 3000
)

$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies System.Drawing @"
using System;
using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
public static class RestoreProbe {
    [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr value);
    [DllImport("user32.dll")] public static extern bool ShowWindowAsync(IntPtr w, int command);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr w);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr w, IntPtr after, int x, int y, int width, int height, uint flags);
    public static bool Raise(IntPtr w) { return SetWindowPos(w, new IntPtr(-1), 0, 0, 0, 0, 0x13); }
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr w);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr w);
    [DllImport("user32.dll")] public static extern int GetWindowLongW(IntPtr w, int index);
    [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr w, uint msg, IntPtr wp, IntPtr lp);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string name, string title);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr w, out int pid);
    [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr w, out RECT r);
    [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr w, ref POINT p);
    public static IntPtr MainWindow() { return FindWindow(null, "MicForge"); }
    [StructLayout(LayoutKind.Sequential)] struct RECT { public int l,t,r,b; }
    [StructLayout(LayoutKind.Sequential)] struct POINT { public int x,y; }
    public static Rectangle Area(IntPtr w) {
        RECT r; POINT p = new POINT();
        if (!GetClientRect(w, out r) || !ClientToScreen(w, ref p)) throw new InvalidOperationException("Client rect");
        return new Rectangle(p.x, p.y, r.r, r.b);
    }
    public static Bitmap Capture(Rectangle area) {
        var bitmap = new Bitmap(area.Width, area.Height, PixelFormat.Format32bppRgb);
        using (var g = Graphics.FromImage(bitmap)) g.CopyFromScreen(area.Location, Point.Empty, area.Size);
        return bitmap;
    }
    static int[] Pixels(Bitmap bitmap) {
        var r = new Rectangle(0, 0, bitmap.Width, bitmap.Height);
        var data = bitmap.LockBits(r, ImageLockMode.ReadOnly, PixelFormat.Format32bppRgb);
        try {
            var values = new int[bitmap.Width * bitmap.Height];
            Marshal.Copy(data.Scan0, values, 0, values.Length);
            return values;
        } finally { bitmap.UnlockBits(data); }
    }
    public static double Compare(Bitmap reference, Bitmap frame, Bitmap desktop, out int badPoints) {
        int w=reference.Width, h=reference.Height, equal=0, tested=0;
        var r=Pixels(reference); var f=Pixels(frame); var d=Pixels(desktop);
        badPoints=0;
        int[,] points={{2,2},{98,2},{2,98},{98,98},{50,50},{27,40},{77,70}};
        for(int i=0;i<points.GetLength(0);i++) {
            int j=(h*points[i,1]/100)*w+w*points[i,0]/100;
            int pixel=f[j]&0xffffff, expected=r[j]&0xffffff;
            if(pixel!=expected && (pixel==0 || pixel==(d[j]&0xffffff))) badPoints++;
        }
        for(int y=0;y<h;y++) for(int x=0;x<w;x++) {
            int j=y*w+x;
            // Motor detenido: solo excluir el área de medidores, no todo el panel.
            if(x > w*.61 && y > h*.37 && y < h*.50) continue;
            tested++;
            if(((r[j]^f[j])&0xffffff)==0) equal++;
        }
        return (double)equal/tested;
    }
}
"@

[void][RestoreProbe]::SetProcessDpiAwarenessContext([IntPtr](-4))
$Exe = (Resolve-Path $Exe).Path
$Output = (New-Item -ItemType Directory -Force $Output).FullName
$combos = @("Pizarra", "Calido", "NightCity", "Edgerunners", "RGB", "Matrix", "Sangre")
$themes = @(0, 0, 1, 1, 2, 2, 2)
$variants = @(0, 1, 0, 1, 0, 1, 2)
$oldAppData = $env:APPDATA
$oldBackend = $env:SLINT_BACKEND
$profile = Join-Path $Output ([Guid]::NewGuid().ToString("N"))
$config = New-Item -ItemType Directory -Path (Join-Path $profile "MicForge") -Force
$csv = Join-Path $Output "cycles.csv"
if (Test-Path $csv) { throw "Usa un directorio de salida nuevo: $csv ya existe" }

function Wait-State([scriptblock]$Check) {
    $deadline = [DateTime]::UtcNow.AddSeconds(6)
    do {
        if (& $Check) { return }
        Start-Sleep -Milliseconds 8
    } while ([DateTime]::UtcNow -lt $deadline)
    throw "No se alcanzo el estado Win32 esperado"
}

try {
    $env:APPDATA = $profile
    $env:SLINT_BACKEND = "winit-software"
    foreach ($case in $Cases) { foreach ($route in $Routes) {
        $tray = ($route -eq "Tray").ToString().ToLowerInvariant()
        @"
theme = $($themes[$case])
variant = $($variants[$case])
theme_schema = 1
auto_start_audio = false
minimize_to_tray = $tray
close_to_tray = false
"@ | Set-Content (Join-Path $config.FullName "config.toml") -Encoding ASCII
        $p = Start-Process $Exe -WorkingDirectory (Split-Path $Exe) -PassThru
        $reference = $desktop = $null
        try {
            Wait-State {
                $w = [RestoreProbe]::MainWindow()
                $owner = 0
                [void][RestoreProbe]::GetWindowThreadProcessId($w, [ref]$owner)
                $owner -eq $p.Id -and [RestoreProbe]::IsWindowVisible($w)
            }
            $first = $hwnd = [RestoreProbe]::MainWindow()
            $notify = [RestoreProbe]::FindWindow("MicForgeDesktopNotifications", "MicForge notifications")
            if ($route -eq "Tray") {
                $owner = 0
                [void][RestoreProbe]::GetWindowThreadProcessId($notify, [ref]$owner)
                if ($owner -ne $p.Id) { throw "No se encontro el callback de bandeja del proceso" }
            }
            [void][RestoreProbe]::SetForegroundWindow($hwnd)
            Start-Sleep -Seconds 3
            $area = [RestoreProbe]::Area($hwnd)
            Write-Host "$($combos[$case]) $route : cliente $area, HWND $hwnd"
            if (![RestoreProbe]::Raise($hwnd)) { throw "No se pudo elevar la ventana de prueba" }
            Start-Sleep -Milliseconds 400
            $reference = [RestoreProbe]::Capture($area)
            $reference.Save((Join-Path $Output "$($combos[$case])-$route-ref.png"))
            $failures = 0
            $longFailures = 0
            foreach ($cycle in 1..($Cycles + $LongCycles)) {
                [void][RestoreProbe]::ShowWindowAsync($hwnd, 6)
                if ($route -eq "Tray") { Wait-State { ![RestoreProbe]::IsWindowVisible($hwnd) } }
                else { Wait-State { [RestoreProbe]::IsIconic($hwnd) } }
                $long = $cycle -gt $Cycles
                $p.Refresh()
                $cpu = $p.TotalProcessorTime.TotalMilliseconds
                $duration = [Diagnostics.Stopwatch]::StartNew()
                if ($long) { Start-Sleep -Seconds $LongSeconds }
                else { Start-Sleep -Milliseconds (Get-Random -Minimum $MinMs -Maximum ($MaxMs + 1)) }
                $p.Refresh()
                $cpuPercent = ($p.TotalProcessorTime.TotalMilliseconds - $cpu) * 100 / $duration.Elapsed.TotalMilliseconds
                if ($desktop) { $desktop.Dispose() }
                $desktop = [RestoreProbe]::Capture($area)
                $backgroundPoints = 0
                if ([RestoreProbe]::Compare($reference, $desktop, $desktop, [ref]$backgroundPoints) -ge 0.995) {
                    throw "La referencia no se distingue del escritorio"
                }
                if ($route -eq "Tray") { [void][RestoreProbe]::PostMessageW($notify, 0x8001, [IntPtr]1, [IntPtr]0x0202) }
                else { [void][RestoreProbe]::ShowWindowAsync($hwnd, 9) }
                Wait-State {
                    $w = [RestoreProbe]::MainWindow()
                    $w -ne [IntPtr]::Zero -and [RestoreProbe]::IsWindowVisible($w) -and ![RestoreProbe]::IsIconic($w)
                }
                $hwnd = [RestoreProbe]::MainWindow()
                if (![RestoreProbe]::Raise($hwnd)) { throw "No se pudo elevar la ventana restaurada" }
                if (![RestoreProbe]::Area($hwnd).Equals($area)) {
                    throw "La ventana restaurada cambió de geometría; la comparación no sería válida"
                }
                $bad = 0
                $similarity = 1.0
                foreach ($delay in @(40, 300)) {
                    Start-Sleep -Milliseconds $delay
                    $frame = [RestoreProbe]::Capture($area)
                    try {
                        $points = 0
                        $score = [RestoreProbe]::Compare($reference, $frame, $desktop, [ref]$points)
                        if (($score -lt 0.995 -or $points -gt 0) -and $failures + $longFailures -lt 3) {
                            $frame.Save((Join-Path $Output "$($combos[$case])-$route-$cycle-$delay.png"))
                        }
                        $bad = [Math]::Max($bad, $points)
                        $similarity = [Math]::Min($similarity, $score)
                    } finally { $frame.Dispose() }
                }
                $failed = $bad -gt 0 -or $similarity -lt 0.995
                if ($failed) { if ($long) { $longFailures++ } else { $failures++ } }
                $p.Refresh()
                [pscustomobject]@{
                    theme=$combos[$case]; route=$route; cycle=$cycle; long=$long; failed=$failed
                    equal=$similarity; points=$bad; sameHwnd=($first -eq $hwnd)
                    exStyle=("{0:X8}" -f [RestoreProbe]::GetWindowLongW($hwnd, -20))
                    idleCpuPct=$cpuPercent; private=$p.PrivateMemorySize64; ws=$p.WorkingSet64
                } | Export-Csv $csv -Append -NoTypeInformation
            }
            Write-Host "$($combos[$case]) $route : $failures/$Cycles; largos $longFailures/$LongCycles"
        } finally {
            if ($reference) { $reference.Dispose() }
            if ($desktop) { $desktop.Dispose() }
            if (!$p.HasExited) {
                [void]$p.CloseMainWindow()
                if (!$p.WaitForExit(3000)) { Stop-Process -Id $p.Id }
            }
            $p.Dispose()
        }
    }}
} finally {
    $env:APPDATA = $oldAppData
    $env:SLINT_BACKEND = $oldBackend
}
