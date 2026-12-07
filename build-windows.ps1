[CmdletBinding()]
param([string]$IsccPath)
$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
        throw 'Instala Rust estable para Windows x64 (MSVC) y las herramientas C++ de Visual Studio. Consulta README.md.'
    }
    if (-not $IsccPath) {
        $found = Get-Command ISCC.exe -ErrorAction SilentlyContinue
        if ($found) { $IsccPath = $found.Source }
        else {
            $IsccPath = @(
                "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
                "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
            ) | Where-Object { Test-Path $_ } | Select-Object -First 1
        }
    }
    if (-not $IsccPath -or -not (Test-Path -LiteralPath $IsccPath)) {
        throw 'Instala Inno Setup 6.3 o posterior o indica su ruta con -IsccPath.'
    }
    $target = 'x86_64-pc-windows-msvc'
    if (-not (Test-Path Cargo.lock)) {
        & cargo generate-lockfile
        if ($LASTEXITCODE -ne 0) { throw 'No se pudieron resolver las dependencias.' }
    }
    # Compilando una etiqueta vX.Y.Z, esa es la versión de la app y del instalador; así sabe si hay una más nueva.
    $define = @()
    if ($env:GITHUB_REF_TYPE -eq 'tag' -and $env:GITHUB_REF_NAME -match '^v(\d+\.\d+\.\d+)$') {
        $env:VOICENEST_VERSION = $Matches[1]
        $define = @("/DVersion=$($Matches[1])")
    }
    & cargo test --locked --target $target
    if ($LASTEXITCODE -ne 0) { throw 'Fallaron las pruebas de VoiceNest.' }
    & cargo build --locked --release --target $target
    if ($LASTEXITCODE -ne 0) { throw 'Falló la compilación.' }
    & $IsccPath @define 'installer\VoiceNest.iss'
    if ($LASTEXITCODE -ne 0) { throw 'Falló la creación del instalador.' }
    Get-Item 'dist\VoiceNest-Setup-x64.exe'
} finally { Pop-Location }
