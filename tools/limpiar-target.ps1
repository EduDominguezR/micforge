[CmdletBinding(SupportsShouldProcess, DefaultParameterSetName = 'Incremental')]
param(
    [Parameter(Mandatory, ParameterSetName = 'Perfil')]
    [ValidatePattern('^[a-zA-Z0-9][a-zA-Z0-9_-]*$')]
    [string]$Perfil,
    [Parameter(ParameterSetName = 'Incremental')][switch]$Incremental,
    [Parameter(Mandatory, ParameterSetName = 'Sweep')][switch]$Sweep,
    [Parameter(Mandatory, ParameterSetName = 'Todo')][switch]$Todo,
    [Parameter(Mandatory, ParameterSetName = 'Espacio')][switch]$ComprobarEspacio
)

$ErrorActionPreference = 'Stop'
$root = 'C:\mfbuild\target'

function Assert-CargoIdle {
    if (Get-Process cargo,rustc,link -ErrorAction SilentlyContinue) {
        throw 'Hay una compilacion activa. No se limpio nada en este paso.'
    }
}

function Assert-NoReparsePoint($Item) {
    if ($Item.Attributes -band [IO.FileAttributes]::ReparsePoint) {
        throw "No se admite un enlace o punto de reanalisis: $($Item.FullName)"
    }
}

function Get-BuildTree([string]$Path) {
    foreach ($item in Get-ChildItem -LiteralPath $Path -Force) {
        Assert-NoReparsePoint $item
        $item
        if ($item.PSIsContainer) { Get-BuildTree $item.FullName }
    }
}

$before = (Get-PSDrive -Name C).Free
'Libre antes: {0:N2} GiB ({1} bytes)' -f ($before / 1GB), $before
if ($ComprobarEspacio) {
    if ($before -lt 5000000000) { Write-Warning 'C: tiene menos de 5 GB libres. Revisa el espacio antes de compilar o testear.' }
    return
}

Assert-CargoIdle
foreach ($path in 'C:\mfbuild', $root) {
    $item = Get-Item -LiteralPath $path -Force
    if (!$item.PSIsContainer) { throw "No es una carpeta: $path" }
    Assert-NoReparsePoint $item
}

try {
    $tree = @(Get-BuildTree $root)
    $releasePattern = '(?i)(^|\\)release($|\\)'
    if ($Sweep) {
        if ($tree | Where-Object { $_.PSIsContainer -and $_.FullName -match $releasePattern }) {
            throw 'Sweep se omite: puede afectar release, que solo se permite limpiar con -Todo.'
        }
        if (!(Get-Command cargo-sweep -CommandType Application -ErrorAction SilentlyContinue)) {
            throw 'cargo-sweep no esta instalado.'
        }
        if ($PSCmdlet.ShouldProcess($root, 'cargo sweep --time 7')) {
            $cargoEnv = @{
                CARGO_TARGET_DIR = $root
                CARGO_INCREMENTAL = '0'
                CARGO_PROFILE_DEV_DEBUG = '0'
                CARGO_PROFILE_TEST_DEBUG = '0'
                CARGO_PROFILE_DEV_BUILD_OVERRIDE_DEBUG = '0'
            }
            $previousEnv = @{}
            Write-Host 'cargo +stable-x86_64-pc-windows-gnu sweep --time 7'
            Push-Location (Join-Path $PSScriptRoot '..')
            try {
                foreach ($name in $cargoEnv.Keys) {
                    $previousEnv[$name] = [Environment]::GetEnvironmentVariable($name)
                    [Environment]::SetEnvironmentVariable($name, $cargoEnv[$name])
                }
                Assert-CargoIdle
                cargo +stable-x86_64-pc-windows-gnu sweep --time 7
                if ($LASTEXITCODE -ne 0) { throw "cargo sweep termino con codigo $LASTEXITCODE" }
            } finally {
                foreach ($name in $previousEnv.Keys) {
                    [Environment]::SetEnvironmentVariable($name, $previousEnv[$name])
                }
                Pop-Location
            }
        }
        return
    }

    if ($Todo) {
        if (!$PSCmdlet.ShouldProcess($root, 'Borrar todo el contenido, incluido release')) { return }
        if (!$PSCmdlet.ShouldContinue('Se perdera la cache y el proximo build recompilara todo. Continuar?', "Limpiar $root")) { return }
        $paths = @(Get-ChildItem -LiteralPath $root -Force)
    } elseif ($Perfil) {
        if ($Perfil -ieq 'release') { throw 'Para limpiar release se requiere -Todo.' }
        $path = Join-Path $root $Perfil
        if ($tree | Where-Object {
            $_.PSIsContainer -and $_.FullName.StartsWith($path + '\', [StringComparison]::OrdinalIgnoreCase) -and $_.Name -ieq 'release'
        }) { throw 'El perfil contiene un release; se requiere -Todo.' }
        $paths = @(Get-Item -LiteralPath $path -Force -ErrorAction SilentlyContinue)
        if ($paths -and !$paths[0].PSIsContainer) { throw "No es una carpeta de perfil: $path" }
    } else {
        $paths = @($tree | Where-Object { $_.PSIsContainer -and $_.Name -ieq 'incremental' -and $_.FullName -notmatch $releasePattern })
    }

    foreach ($item in $paths) {
        $path = $item.FullName
        if (!$path.StartsWith($root + '\', [StringComparison]::OrdinalIgnoreCase)) { throw "Ruta fuera del target: $path" }
        if ($Todo -or $PSCmdlet.ShouldProcess($path, 'Remove-Item -Recurse -Force')) {
            Write-Host "Remove-Item -LiteralPath '$path' -Recurse -Force"
            Assert-CargoIdle
            Remove-Item -LiteralPath $path -Recurse -Force
        }
    }
} finally {
    $after = (Get-PSDrive -Name C).Free
    'Libre despues: {0:N2} GiB ({1} bytes). Diferencia: {2} bytes.' -f ($after / 1GB), $after, ($after - $before)
}
