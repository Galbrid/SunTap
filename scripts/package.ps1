# Build the single executable used by setup and portable launches.
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    python scripts/pack-voice.py
    if ($LASTEXITCODE) {throw "Voice packaging failed"}
    cargo rustc --locked --release -p buadive-app --bin suntapbeta -j 2 -- -C target-feature=+crt-static -C link-arg=/NODEFAULTLIB:MSVCRT
    if ($LASTEXITCODE -ne 0) { throw 'Release build failed' }
    $app = Join-Path $PWD 'target\release\suntapbeta.exe'
    $setup = Join-Path $PWD 'target\release\SunTap-Beta-Setup.exe'
    & "$PSScriptRoot/bundle.ps1" -App $app -OutputPath $setup
    & $setup --version
    if ($LASTEXITCODE -ne 0) { throw 'Installer version check failed' }
    Get-FileHash -LiteralPath $setup -Algorithm SHA256
} finally {
    Pop-Location
}
