# Keep Cargo's build cache off the project drive unless a target is explicitly set.
$ErrorActionPreference = 'Stop'
$previous = $env:CARGO_TARGET_DIR
Push-Location $PSScriptRoot
try {
    if (-not $previous) {
        $env:CARGO_TARGET_DIR = Join-Path $env:LOCALAPPDATA 'PhosphorousBuild\target'
    } elseif (-not [System.IO.Path]::IsPathRooted($previous)) {
        $env:CARGO_TARGET_DIR = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot $previous))
    }
    npm.cmd run tauri -- build --no-bundle
    if ($LASTEXITCODE -ne 0) { throw 'Phosphorous build failed.' }
    $exe = Join-Path $env:CARGO_TARGET_DIR 'release\phosphorous.exe'
    New-Item -ItemType Directory -Path release -Force | Out-Null
    Copy-Item -LiteralPath $exe -Destination release\Phosphorous.exe -Force
    Get-Item -LiteralPath release\Phosphorous.exe
} finally {
    $env:CARGO_TARGET_DIR = $previous
    Pop-Location
}
