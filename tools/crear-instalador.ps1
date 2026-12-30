param(
    [string]$Version = '0.1.0',
    [string]$Executable,
    [switch]$ForceBuild,
    [switch]$WithInstaller
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
if ($ForceBuild -or -not $Executable) {
    & (Join-Path $PSScriptRoot 'compilar.ps1')
    $Executable = 'C:\mfbuild\target\release\micforge.exe'
}
$Executable = (Resolve-Path -LiteralPath $Executable).Path
$candidate = Join-Path $env:TEMP ('opencode\micforge\candidato-' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff') + "-$PID")
New-Item -ItemType Directory -Path $candidate | Out-Null
$exe = Join-Path $candidate 'MicForge.exe'
Copy-Item -LiteralPath $Executable -Destination $exe

Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
function Add-ZipFile($archive, [string]$file, [string]$entry) {
    [IO.Compression.ZipFileExtensions]::CreateEntryFromFile(
        $archive, $file, $entry, [IO.Compression.CompressionLevel]::Optimal
    ) | Out-Null
}

$portable = [IO.Compression.ZipFile]::Open((Join-Path $candidate 'MicForge-Portable.zip'), 'Create')
try {
    Add-ZipFile $portable $exe 'MicForge.exe'
    foreach ($name in 'config.example.toml', 'LEEME.md') {
        Add-ZipFile $portable (Join-Path $root $name) $name
    }
    $licenses = @(Get-ChildItem (Join-Path $root 'assets\fonts') -File |
        Where-Object { $_.Name -like '*-OFL.txt' -or $_.Name -eq 'LICENSE' })
    if ($licenses.Count -eq 0) { throw 'No se encontraron las licencias de las fuentes.' }
    foreach ($license in $licenses) {
        Add-ZipFile $portable $license.FullName ('licenses/' + $license.Name)
    }
} finally {
    $portable.Dispose()
}

$paths = @(
    '.cargo', '.github', '.gitattributes', '.gitignore', 'assets', 'installer', 'src', 'tests', 'tools',
    'CHANGELOG.md', 'Cargo.lock', 'Cargo.toml', 'INFORME_TECNICO.md', 'LEEME.md', 'README.md',
    'build.rs', 'config.example.toml', 'rust-toolchain.toml', 'versions.toml',
    'docs/MEMORIA.md', 'docs/auditoria.md', 'docs/decisiones.md', 'docs/manual-windows-checklist.md',
    'docs/informe-autoinstalacion.md', 'docs/instalador.md', 'docs/mediciones/2026-12-29-ronda-2.md',
    'docs/pendientes-auditoria.md', 'docs/vb-cable-seguridad.md'
)
$files = @(git -C $root -c core.quotepath=false ls-files -- $paths)
if ($LASTEXITCODE -ne 0 -or '.cargo/config.toml' -cnotin $files) {
    throw 'No se pudo enumerar el árbol de fuentes con su configuración de Cargo.'
}
$source = [IO.Compression.ZipFile]::Open((Join-Path $candidate 'MicForge-Source.zip'), 'Create')
try {
    foreach ($file in $files) {
        if ($file -cne '.cargo/config.toml' -and
            $file -match '^tools/archivo/|(^|/)(config\.toml|target|\.git|Capturas|dist|logs)(/|$)|\.(exe|csv|log|zip)$') {
            continue
        }
        Add-ZipFile $source (Join-Path $root $file) $file
    }
} finally {
    $source.Dispose()
}

if ($WithInstaller) {
    $iscc = @(
        (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'),
        (Join-Path $env:ProgramFiles 'Inno Setup 6\ISCC.exe')
    ) | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
    if (-not $iscc) { throw 'Inno Setup 6 no está disponible.' }
    & $iscc "/O$candidate" "/DAppVersion=$Version" "/DMicForgeExe=$exe" (Join-Path $root 'installer\MicForge.iss')
    if ($LASTEXITCODE -ne 0) { throw "ISCC falló ($LASTEXITCODE)" }
}

Get-ChildItem -LiteralPath $candidate -File | Sort-Object Name | ForEach-Object {
    '{0}  {1}' -f (Get-FileHash -LiteralPath $_.FullName).Hash, $_.Name
} | Set-Content -LiteralPath (Join-Path $candidate 'SHA256SUMS.txt') -Encoding ascii
Write-Host "Candidato local: $candidate"
