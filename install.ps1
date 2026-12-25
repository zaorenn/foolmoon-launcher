<#
  Installs FoolMoon, or updates it, from the latest GitHub release.

    irm https://raw.githubusercontent.com/zaorenn/foolmoon-launcher/main/install.ps1 | iex

  It installs for the current user only (no administrator rights), checks the download against
  the SHA-256 published with the release and the signature made with the project's own key, and starts FoolMoon when it is done.
  -Installer <path> installs a setup file you already have; -NoLaunch leaves it closed.
#>
param([string]$Installer, [switch]$NoLaunch)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

$repo = 'zaorenn/foolmoon-launcher'

# The public half of the key every release is signed with (the same one FoolMoon checks its updates with).
$updateKey = 'dddaa1007d26ed9b8606584f2d61b883423fa2689a315d41f5609485fc9895fb'

# Ed25519, checked as RFC 8032 describes it. Windows PowerShell has nothing for it; only public values are worked with here.
$ed25519 = @'
using System;
using System.Numerics;
using System.Security.Cryptography;
public static class FoolMoonSignature {
    static readonly BigInteger P = BigInteger.Pow(2, 255) - 19;
    static readonly BigInteger L = BigInteger.Pow(2, 252) + BigInteger.Parse("27742317777372353535851937790883648493");
    static readonly BigInteger D = Mod(-121665 * Inv(121666));
    static readonly BigInteger I = BigInteger.ModPow(2, (P - 1) / 4, P);
    static BigInteger Mod(BigInteger a) { a %= P; return a.Sign < 0 ? a + P : a; }
    static BigInteger Inv(BigInteger a) { return BigInteger.ModPow(Mod(a), P - 2, P); }
    static BigInteger Num(byte[] b, int at, int n) { var c = new byte[n + 1]; Array.Copy(b, at, c, 0, n); return new BigInteger(c); }
    static BigInteger[] Point(byte[] b, int at) {
        var c = new byte[32]; Array.Copy(b, at, c, 0, 32);
        int sign = c[31] >> 7; c[31] &= 127;
        BigInteger y = Num(c, 0, 32);
        if (y >= P) return null;
        BigInteger xx = Mod((y * y - 1) * Inv(D * y * y + 1));
        BigInteger x = BigInteger.ModPow(xx, (P + 3) / 8, P);
        if (Mod(x * x - xx) != 0) x = Mod(x * I);
        if (Mod(x * x - xx) != 0) return null;
        if (x.IsZero && sign == 1) return null;
        if ((x.IsEven ? 0 : 1) != sign) x = P - x;
        return new BigInteger[] { x, y, 1, Mod(x * y) };
    }
    static BigInteger[] Add(BigInteger[] p, BigInteger[] q) {
        BigInteger a = Mod((p[1] - p[0]) * (q[1] - q[0])), b = Mod((p[1] + p[0]) * (q[1] + q[0]));
        BigInteger c = Mod(2 * p[3] * q[3] * D), d = Mod(2 * p[2] * q[2]);
        BigInteger e = b - a, f = d - c, g = d + c, h = b + a;
        return new BigInteger[] { Mod(e * f), Mod(g * h), Mod(f * g), Mod(e * h) };
    }
    static BigInteger[] Mul(BigInteger n, BigInteger[] p) {
        var r = new BigInteger[] { 0, 1, 1, 0 };
        while (n > 0) { if (!n.IsEven) r = Add(r, p); p = Add(p, p); n >>= 1; }
        return r;
    }
    static byte[] Hex(string s) {
        var b = new byte[s.Length / 2];
        for (int i = 0; i < b.Length; i++) b[i] = Convert.ToByte(s.Substring(2 * i, 2), 16);
        return b;
    }
    public static bool Ok(string keyHex, string sigHex, byte[] text) {
        byte[] key = Hex(keyHex), sig = Hex(sigHex);
        if (key.Length != 32 || sig.Length != 64) return false;
        BigInteger[] a = Point(key, 0), r = Point(sig, 0);
        BigInteger s = Num(sig, 32, 32);
        if (a == null || r == null || s >= L) return false;
        var all = new byte[64 + text.Length];
        Array.Copy(sig, 0, all, 0, 32); Array.Copy(key, 0, all, 32, 32); Array.Copy(text, 0, all, 64, text.Length);
        byte[] hash; using (var sha = SHA512.Create()) hash = sha.ComputeHash(all);
        BigInteger k = Num(hash, 0, 64) % L;
        BigInteger by = Mod(4 * Inv(5));
        var yb = by.ToByteArray(); var b32 = new byte[32]; Array.Copy(yb, b32, Math.Min(32, yb.Length));
        BigInteger[] left = Mul(s, Point(b32, 0)), right = Add(r, Mul(k, a));
        return Mod(left[0] * right[2] - right[0] * left[2]) == 0 && Mod(left[1] * right[2] - right[1] * left[2]) == 0;
    }
}
'@

function Test-Signature([string]$Name, [string]$Sha, [string]$Signature) {
    if ($Signature -notmatch '^[0-9a-fA-F]{128}$') { return $false }
    if (-not ('FoolMoonSignature' -as [type])) {
        if ($PSVersionTable.PSVersion.Major -ge 6) { Add-Type -TypeDefinition $ed25519 }
        else { Add-Type -TypeDefinition $ed25519 -ReferencedAssemblies System.Numerics }
    }
    return [FoolMoonSignature]::Ok($updateKey, $Signature, [Text.Encoding]::UTF8.GetBytes("FoolMoon update`n$Name`n$Sha`n"))
}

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

    # The signature: a changed release page could list a changed checksum too, but not this.
    $sigAsset = $release.assets | Where-Object { $_.name -eq "$($asset.name).sig" } | Select-Object -First 1
    $signed = $false
    if ($sigAsset -and $sigAsset.browser_download_url -like "https://github.com/$repo/releases/download/*") {
        $raw = (Invoke-WebRequest $sigAsset.browser_download_url -UseBasicParsing).Content
        if ($raw -is [byte[]]) { $raw = [Text.Encoding]::UTF8.GetString($raw) }
        $signed = Test-Signature $asset.name $got.ToLowerInvariant() $raw.Trim()
    }
    if (-not $signed) {
        Remove-Item $tmp -Recurse -Force
        throw "The installer's signature did not check out, so it was deleted and not run."
    }
    Write-Host 'Signature OK.'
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
