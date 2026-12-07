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
    & cargo test --locked --target $target
    if ($LASTEXITCODE -ne 0) { throw 'Fallaron las pruebas de VoiceNest.' }
    & cargo build --locked --release --target $target
    if ($LASTEXITCODE -ne 0) { throw 'Falló la compilación.' }
    & $IsccPath 'installer\VoiceNest.iss'
    if ($LASTEXITCODE -ne 0) { throw 'Falló la creación del instalador.' }
    Get-Item 'dist\VoiceNest-Setup-x64.exe'
} finally { Pop-Location }
