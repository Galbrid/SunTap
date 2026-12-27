$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    & "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:winexe /platform:x64 /optimize+ /win32icon:sun.ico /out:SunTap.exe /r:System.Windows.Forms.dll,System.Drawing.dll Launcher.cs
    if ($LASTEXITCODE) { throw 'Launcher compilation failed' }
} finally { Pop-Location }
