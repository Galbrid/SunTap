$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    npm.cmd run build
    if ($LASTEXITCODE) { throw 'UI build failed' }
    $target = 'release'
    New-Item -ItemType Directory -Force $target | Out-Null
    Copy-Item node_modules/electron/dist/* $target -Recurse -Force
    Move-Item "$target/electron.exe" "$target/SunTap.exe" -Force
    $appDir = "$target/resources/app"
    New-Item -ItemType Directory -Force "$appDir/dist" | Out-Null
    Copy-Item main.cjs,history.cjs,preload.cjs,login.cjs,provider.cjs,index.html,package.json,sun.png,cursor.png,cursor.css $appDir
    Copy-Item dist/ui.js,dist/ui.css "$appDir/dist"
} finally { Pop-Location }
