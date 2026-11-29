param([Parameter(Mandatory = $true)][string]$Exe, [int]$Vueltas = 30)

Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Si2 {
    [StructLayout(LayoutKind.Sequential)] public struct MOUSEINPUT { public int dx, dy; public uint mouseData, dwFlags, time; public UIntPtr dwExtraInfo; }
    [StructLayout(LayoutKind.Sequential)] public struct INPUT { public uint type; public MOUSEINPUT mi; }
    [DllImport("user32.dll", SetLastError = true)] public static extern uint SendInput(uint n, INPUT[] p, int cb);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    public struct RECT { public int Left, Top, Right, Bottom; }
    public static void Click(int x, int y) {
        SetCursorPos(x, y);
        var p = new INPUT[2];
        p[0].type = 0; p[0].mi.dwFlags = 0x0002;
        p[1].type = 0; p[1].mi.dwFlags = 0x0004;
        SendInput(2, p, Marshal.SizeOf(typeof(INPUT)));
    }
}
"@

$crash = Join-Path $env:APPDATA "MicForge\logs\crash.log"
Remove-Item $crash -ErrorAction SilentlyContinue
$proc = Start-Process -FilePath $Exe -PassThru
Start-Sleep -Seconds 3
for ($wait = 0; $wait -lt 40; $wait++) {
    $proc.Refresh()
    if ($proc.MainWindowHandle -ne [IntPtr]::Zero) { break }
    Start-Sleep -Milliseconds 250
}
if ($proc.HasExited -or $proc.MainWindowHandle -eq [IntPtr]::Zero) { throw "No se pudo abrir la ventana" }
[void][Si2]::ShowWindow($proc.MainWindowHandle, 9)
[void][Si2]::SetWindowPos($proc.MainWindowHandle, [IntPtr](-1), 0, 0, 0, 0, 0x0001 -bor 0x0002)
[void][Si2]::SetForegroundWindow($proc.MainWindowHandle)
Start-Sleep -Milliseconds 400
$r = New-Object Si2+RECT
[void][Si2]::GetWindowRect($proc.MainWindowHandle, [ref]$r)
$keys = New-Object -ComObject WScript.Shell

function Click([int]$x, [int]$y) { [Si2]::Click($r.Left + $x, $r.Top + $y); Start-Sleep -Milliseconds 90 }
function Assert-Alive([string]$where) {
    $proc.Refresh()
    if ($proc.HasExited) { throw "Cierre en $where" }
    if (Test-Path $crash) { throw "CRASH en $where" }
}

# Selectores: tema, variante, acento, preset EQ, preset mic (offsets a 960x620).
$header = @(@(625, 38), @(760, 38), @(885, 38))
$presets = @(@(270, 155), @(745, 155))
foreach ($p in @($header[0], $header[1], $header[2], $presets[0], $presets[1])) {
    for ($i = 0; $i -lt $Vueltas; $i++) {
        Click $p[0] $p[1]
        Click ($p[0] + 30) ($p[1] + 48)
        Assert-Alive "selector $($p[0]) vuelta $i"
    }
}

# Cambio de tema con desplegable abierto: clic fuera + reabrir, y teclado.
for ($i = 0; $i -lt 10; $i++) {
    Click $presets[0][0] $presets[0][1]
    Click $header[0][0] $header[0][1]
    Click ($header[0][0] + 30) ($header[0][1] + 48)
    Assert-Alive "tema con desplegable abierto (clic) $i"
    Click $presets[1][0] $presets[1][1]
    $keys.SendKeys("{ESC}")
    Click $header[2][0] $header[2][1]
    $keys.SendKeys("{DOWN}")
    $keys.SendKeys("{ENTER}")
    Assert-Alive "tema con desplegable abierto (teclado) $i"
}
Start-Sleep -Seconds 2
$result = [pscustomobject]@{ Selectores = 5; Vueltas = $Vueltas; Clics = 5 * $Vueltas * 2; Viva = (-not $proc.HasExited); CrashLog = (Test-Path $crash) }
Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
$result | Format-List
