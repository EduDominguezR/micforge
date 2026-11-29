param(
    [ValidateSet("release", "small", "tiny")] [string] $Profile = "release",
    [ValidateSet("normal", "minimizada")] [string] $Estado = "normal",
    [int] $Segundos = 60
)
$ErrorActionPreference = "Stop"
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class MicForgeMem {
    [StructLayout(LayoutKind.Sequential)]
    public struct PROCESS_MEMORY_COUNTERS_EX {
        public uint cb;
        public uint PageFaultCount;
        public UIntPtr PeakWorkingSetSize;
        public UIntPtr WorkingSetSize;
        public UIntPtr QuotaPeakPagedPoolUsage;
        public UIntPtr QuotaPagedPoolUsage;
        public UIntPtr QuotaPeakNonPagedPoolUsage;
        public UIntPtr QuotaNonPagedPoolUsage;
        public UIntPtr PagefileUsage;
        public UIntPtr PeakPagefileUsage;
        public UIntPtr PrivateUsage;
    }
    [DllImport("psapi.dll")]
    public static extern bool GetProcessMemoryInfo(IntPtr hProcess, out PROCESS_MEMORY_COUNTERS_EX counters, uint cb);
}
'@

$exe = (Resolve-Path "target/$Profile/micforge.exe").Path
$p = @(Get-Process micforge -ErrorAction SilentlyContinue | Where-Object Path -eq $exe)
if ($p.Count -ne 1) { throw "Abre exactamente una instancia de $exe" }
$p = $p[0]
$size = [System.Runtime.InteropServices.Marshal]::SizeOf([type][MicForgeMem+PROCESS_MEMORY_COUNTERS_EX])
$rows = for ($i = 0; $i -lt $Segundos; $i++) {
    $p.Refresh()
    if ($p.HasExited) { throw "MicForge terminó durante la medición" }
    $c = New-Object MicForgeMem+PROCESS_MEMORY_COUNTERS_EX
    $ok = [MicForgeMem]::GetProcessMemoryInfo($p.Handle, [ref] $c, $size)
    if (-not $ok) { throw "GetProcessMemoryInfo falló" }
    [pscustomobject]@{
        Hora = (Get-Date -Format o); PID = $p.Id; Perfil = $Profile; Estado = $Estado
        WorkingSetBytes = $c.WorkingSetSize.ToUInt64()
        PrivateBytes = $c.PrivateUsage.ToUInt64()
        CPUSeconds = $p.TotalProcessorTime.TotalSeconds
    }
    Start-Sleep -Seconds 1
}
$out = "medicion-$Profile-$Estado.csv"
$rows | Export-Csv $out -NoTypeInformation
[pscustomobject]@{
    Muestras = $rows.Count
    WS_Min = ($rows.WorkingSetBytes | Measure-Object -Minimum).Minimum
    WS_Max = ($rows.WorkingSetBytes | Measure-Object -Maximum).Maximum
    WS_Avg = [math]::Round(($rows.WorkingSetBytes | Measure-Object -Average).Average)
    PB_Min = ($rows.PrivateBytes | Measure-Object -Minimum).Minimum
    PB_Max = ($rows.PrivateBytes | Measure-Object -Maximum).Maximum
    PB_Avg = [math]::Round(($rows.PrivateBytes | Measure-Object -Average).Average)
    CSV = $out
}
