# Ubi terminal setup preview, Windows x64, build 512d08e.
& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    if (-not [Environment]::Is64BitOperatingSystem) { throw 'Ubi needs 64-bit Windows.' }
    $tmp = Join-Path ([IO.Path]::GetTempPath()) ('ubi-' + [guid]::NewGuid())
    New-Item -ItemType Directory -Path $tmp | Out-Null
    try {
        $zip = Join-Path $tmp 'ubi.zip'
        Write-Host 'Downloading Ubi setup for Windows x64...'
        Invoke-WebRequest -UseBasicParsing 'https://ubi-lang.vercel.app/ubi-512d08e-windows-x64.zip' -OutFile $zip
        $expected = 'f48681995d6639972c72700e93ee913270a60dcf929a67e40ce0bc528d12a160'
        if ((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash -ne $expected) {
            throw 'Ubi download failed checksum verification.'
        }
        Expand-Archive -LiteralPath $zip -DestinationPath $tmp
        & (Join-Path $tmp 'ubi.exe') setup
        if ($LASTEXITCODE -eq 130) { Write-Host 'Setup cancelled.'; return }
        if ($LASTEXITCODE -ne 0) { throw 'Ubi setup did not finish.' }
    } finally {
        Remove-Item -LiteralPath $tmp -Recurse -Force
    }
}
