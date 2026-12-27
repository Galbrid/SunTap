$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    if (!(Test-Path .venv/Scripts/python.exe)) {
        py -3 -m venv .venv
        if ($LASTEXITCODE) { python -m venv .venv }
        if ($LASTEXITCODE) { throw 'Install Python 3.13 with the Python launcher.' }
    }
    & .venv/Scripts/python.exe -m pip install -e .
    if ($LASTEXITCODE) { throw 'Python dependency installation failed.' }
    npm.cmd ci
    if ($LASTEXITCODE -or !(Test-Path node_modules/electron/dist/electron.exe)) { throw 'Electron installation failed.' }
    & ./build.ps1
} catch {
    [Console]::Error.WriteLine("SunTap setup: " + $_.Exception.Message)
    exit 1
} finally { Pop-Location }

