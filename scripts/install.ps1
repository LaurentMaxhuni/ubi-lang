# Installs the Ubi CLI: irm <url>/install.ps1 | iex
# UBI_VERSION picks a release tag. UBI_INSTALL_DIR picks the folder.
# UBI_NO_MODIFY_PATH=1 leaves the user PATH alone.
& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

    $repo = 'https://github.com/LaurentMaxhuni/ubi-lang'
    $dir = if ($env:UBI_INSTALL_DIR) { $env:UBI_INSTALL_DIR } else { Join-Path $env:LOCALAPPDATA 'Programs\ubi' }
    if (-not [Environment]::Is64BitOperatingSystem) { throw 'Ubi needs 64-bit Windows.' }

    $tag = $env:UBI_VERSION
    if (-not $tag) {
        # Previews are prereleases, which GitHub's releases/latest link skips.
        $feed = (New-Object Net.WebClient).DownloadString("$repo/releases.atom")
        $match = [regex]::Match($feed, '<link rel="alternate"[^>]*/releases/tag/(v[0-9][^"]*)"')
        if (-not $match.Success) { throw "No release found at $repo/releases" }
        $tag = $match.Groups[1].Value
    }

    $name = "ubi-$tag-windows-x64.zip"
    $tmp = Join-Path ([IO.Path]::GetTempPath()) ('ubi-' + [guid]::NewGuid())
    New-Item -ItemType Directory $tmp | Out-Null
    try {
        $zip = Join-Path $tmp $name
        Write-Host "Downloading $name"
        Invoke-WebRequest -UseBasicParsing "$repo/releases/download/$tag/$name" -OutFile $zip
        Invoke-WebRequest -UseBasicParsing "$repo/releases/download/$tag/$name.sha256" -OutFile "$zip.sha256"
        $expected = ((Get-Content "$zip.sha256" -Raw).Trim() -split '\s+')[0]
        if ((Get-FileHash $zip -Algorithm SHA256).Hash -ne $expected) { throw "Checksum mismatch for $name" }
        Expand-Archive $zip $tmp
        $version = & (Join-Path $tmp 'ubi.exe') --version
        if ($LASTEXITCODE -ne 0) { throw 'This build does not run on your system.' }
        New-Item -ItemType Directory -Force $dir | Out-Null
        $dir = (Resolve-Path $dir).ProviderPath
        # Fails if ubi.exe is running. Close it and run the installer again.
        Copy-Item (Join-Path $tmp 'ubi.exe') $dir -Force
        Write-Host "Installed $version to $dir\ubi.exe"
    } finally {
        Remove-Item $tmp -Recurse -Force
    }

    if ($env:UBI_NO_MODIFY_PATH) { return }
    if (($env:Path -split ';') -notcontains $dir) { $env:Path = "$env:Path;$dir" }
    # Read the raw value so entries such as %USERPROFILE%\bin stay unexpanded.
    $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $true)
    try {
        $path = [string]$key.GetValue('Path', '', 'DoNotExpandEnvironmentNames')
        if (($path -split ';') -notcontains $dir) {
            $new = (@($path.TrimEnd(';'), $dir) | Where-Object { $_ }) -join ';'
            $key.SetValue('Path', $new, 'ExpandString')
            # Changing any user variable tells Explorer to reload the environment.
            [Environment]::SetEnvironmentVariable('UBI_PATH_REFRESH', '1', 'User')
            [Environment]::SetEnvironmentVariable('UBI_PATH_REFRESH', $null, 'User')
            Write-Host 'Added it to your user PATH. Other open terminals need a restart.'
        }
    } finally {
        $key.Close()
    }
}
