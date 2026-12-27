param([string]$App, [string]$OutputPath)
$ErrorActionPreference='Stop'
$pack=Join-Path $PSScriptRoot '../target/narrator.zip'
Copy-Item -LiteralPath $App -Destination $OutputPath -Force
$src=[IO.File]::OpenRead($pack)
try {
    $dst=[IO.File]::Open((Resolve-Path -LiteralPath $OutputPath).Path,[IO.FileMode]::Append)
    try { $src.CopyTo($dst) } finally { $dst.Dispose() }
} finally { $src.Dispose() }
