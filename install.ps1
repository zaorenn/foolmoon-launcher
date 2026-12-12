<#
  Installs FoolMoon, or updates it, from the latest GitHub release.

    irm https://raw.githubusercontent.com/zaorenn/foolmoon-launcher/main/install.ps1 | iex

  It installs for the current user only (no administrator rights), checks the download against
  the SHA-256 published with the release, and starts FoolMoon when it is done.
  -Installer <path> installs a setup file you already have; -NoLaunch leaves it closed.
#>
param([string]$Installer, [switch]$NoLaunch)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

$repo = 'zaorenn/foolmoon-launcher'

$downloaded = $false
if (-not $Installer) {
    $headers = @{ 'User-Agent' = 'foolmoon-install' }
    try {
        $release = Invoke-RestMethod "https://api.github.com/repos/$repo/releases/latest" -Headers $headers
    } catch {
        # A fresh beta repository has no stable release yet. Install its newest published beta;
        # once a stable release exists, the normal endpoint above takes precedence.
        $release = Invoke-RestMethod "https://api.github.com/repos/$repo/releases?per_page=20" -Headers $headers |
            Where-Object { -not $_.draft } | Select-Object -First 1
        if (-not $release) { throw 'There is no published FoolMoon release yet.' }
    }
    $asset = $release.assets | Where-Object { $_.name -like '*_x64-setup.exe' } | Select-Object -First 1
    if (-not $asset) { throw "The latest release ($($release.tag_name)) has no installer." }
    if ($asset.browser_download_url -notlike "https://github.com/$repo/releases/download/*") { throw 'The installer is not on the project page.' }

    # The checksum: the one GitHub lists for the file, else the .sha256 published next to it.
    $want = ''
    if ($asset.digest -like 'sha256:*') { $want = $asset.digest.Substring(7) }
    if (-not $want) {
        $sum = $release.assets | Where-Object { $_.name -eq "$($asset.name).sha256" } | Select-Object -First 1
        if (-not $sum) { throw 'The release lists no checksum for the installer, so it was not downloaded.' }
        $raw = (Invoke-WebRequest $sum.browser_download_url -UseBasicParsing).Content
        if ($raw -is [byte[]]) { $raw = [Text.Encoding]::UTF8.GetString($raw) }
        $want = ($raw.Trim() -split '\s+')[0]
    }
    $want = $want.Trim().ToUpperInvariant()
    if ($want -notmatch '^[0-9A-F]{64}$') { throw 'The published checksum is not readable.' }

    $tmp = Join-Path $env:TEMP ('foolmoon-install-' + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $tmp | Out-Null
    $Installer = Join-Path $tmp (Split-Path $asset.name -Leaf)
    $downloaded = $true
    Write-Host "Downloading FoolMoon $($release.tag_name) ($([math]::Round($asset.size / 1MB, 1)) MB)..."
    Invoke-WebRequest $asset.browser_download_url -OutFile $Installer -UseBasicParsing

    $got = (Get-FileHash $Installer -Algorithm SHA256).Hash
    if ($want -ne $got) {
        Remove-Item $tmp -Recurse -Force
        throw "The download does not match its published checksum, so it was deleted. Try again."
    }
    Write-Host 'Checksum OK.'
}

if (-not (Test-Path $Installer)) { throw "No installer at $Installer" }

Write-Host 'Installing...'
try {
    $run = Start-Process -FilePath $Installer -ArgumentList '/S' -Wait -PassThru
} finally {
    if ($downloaded) { Remove-Item (Split-Path $Installer) -Recurse -Force -ErrorAction SilentlyContinue }
}
if ($run.ExitCode -ne 0) { throw "The installer stopped with code $($run.ExitCode)." }

$dir = Join-Path $env:LOCALAPPDATA 'FoolMoon'
$exe = Get-ChildItem $dir -Filter '*.exe' -ErrorAction SilentlyContinue | Where-Object { $_.Name -notlike 'uninstall*' } | Select-Object -First 1
if (-not $exe) { throw "FoolMoon was not found in $dir after installing." }

Write-Host "FoolMoon is installed in $dir"
if (-not $NoLaunch) {
    Start-Process $exe.FullName
    Write-Host 'Started. Press the Windows key to open the launcher; the setup window walks you through the rest.'
}
