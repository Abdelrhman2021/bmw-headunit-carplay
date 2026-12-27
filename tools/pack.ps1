# NBT CarPlay: release build -> Authenticode (E-Sys MAX's Artifact Signing, as MAX Diag) -> zip with the
# exe, README, LICENSE, NOTICE, the upstream permission text and the complete source (GPL-3.0: source with every copy)
# -> sha256. Nothing is uploaded. Run from anywhere:  pwsh -File tools\pack.ps1 [-NoSign]
param([switch]$NoSign)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$version = (Select-String -LiteralPath (Join-Path $root 'Cargo.toml') -Pattern '^version = "(.+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
$exeName = 'NBT-CarPlay.exe'
Push-Location $root
try {
    $env:AWS_LC_SYS_PREBUILT_NASM = '1'
    # no build machine paths in the exe: the user folder (cargo's registry) and this folder become short neutral names
    # (rustc applies the last prefix that matches, so the deeper one comes last)
    $env:RUSTFLAGS = "--remap-path-prefix=$($env:USERPROFILE)=~ --remap-path-prefix=$root=max-screen-nbt"
    # the same for the C code of the crypto library (its __FILE__ names): MSVC trims the user folder off
    $env:CFLAGS = "/d1trimfile:$($env:USERPROFILE)\"
    cargo build --release
    if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }
    # car-link.exe: the customer's side of a remote install (std only, its own small crate)
    cargo build --release --manifest-path car-link\Cargo.toml
    if ($LASTEXITCODE -ne 0) { throw 'cargo build car-link failed' }
} finally { Pop-Location }
$out = Join-Path $root "dist\NBT-CarPlay-$version"
if (Test-Path $out) { Remove-Item -Recurse -Force $out }
New-Item -ItemType Directory -Force (Join-Path $out 'notices') | Out-Null
Copy-Item (Join-Path $root "target\release\$exeName") $out
Copy-Item (Join-Path $root 'car-link\target\release\car-link.exe') $out
if ($NoSign) {
    Write-Host "  NOT signed (-NoSign: a local check build, never shipped)" -ForegroundColor Yellow
} else {
    $tool = Join-Path $env:USERPROFILE '.dotnet\tools\sign.exe'
    $azure = 'C:\Program Files\Microsoft SDKs\Azure\CLI2\wbin'
    if (($env:PATH -split ';') -notcontains $azure) { $env:PATH = "$azure;$env:PATH" }
    foreach ($e in @(@($exeName, 'NBT CarPlay'), @('car-link.exe', 'NBT CarPlay car link'))) {
        & $tool code artifact-signing -ase 'https://eus.codesigning.azure.net' -asa 'esysmaxsign' -ascp 'esysmaxpublic' -act azure-cli -d $e[1] -u 'https://esysmax.com' -b $out $e[0] -v warning
        if ($LASTEXITCODE -ne 0) { throw 'Artifact Signing failed (az login expired?)' }
        $sig = Get-AuthenticodeSignature -LiteralPath (Join-Path $out $e[0])
        if ($sig.Status -ne 'Valid' -or -not $sig.TimeStamperCertificate) { throw "$($e[0]) is not validly signed and timestamped ($($sig.Status))" }
        Write-Host ("  signed   $($e[0])  " + $sig.SignerCertificate.GetNameInfo('SimpleName', $false))
    }
}
# every app's official package, unchanged and sha256-checked by the app itself, in a folder of its own (not part of
# the GPL program: each keeps its own licence, see notices\PACKAGES.txt), so every Install works with no internet
$pk = Join-Path $out 'packages'
New-Item -ItemType Directory $pk | Out-Null
Copy-Item (Join-Path $root "target\release\$exeName") $pk
# a Downloads folder of its own: the copies must land here, not be found in this PC's Downloads
$home0 = $env:USERPROFILE; $env:USERPROFILE = $pk
try { $p = Start-Process -FilePath (Join-Path $pk $exeName) -ArgumentList 'prefetch' -Wait -PassThru -WindowStyle Hidden } finally { $env:USERPROFILE = $home0 }
Remove-Item (Join-Path $pk $exeName)
if ($p.ExitCode -ne 0 -or (Get-ChildItem $pk -File).Count -ne 8) { throw 'the 8 app packages could not be fetched and checked (internet on?)' }
Copy-Item (Join-Path $root 'notices\PACKAGES.txt') (Join-Path $pk 'README.txt')
Copy-Item (Join-Path $root 'notices\nbt-aacp-NOTICE.md') $pk # its zip carries no notices
foreach ($f in 'README.md', 'LICENSE', 'NOTICE.md') { Copy-Item (Join-Path $root $f) $out }
foreach ($f in 'PERMISSION-valinet-binary-releases.txt', 'PERMISSION-hutool-nbt-ssh.txt', 'nbt-aacp-NOTICE.md') { Copy-Item (Join-Path $root "notices\$f") (Join-Path $out 'notices') }
# the complete corresponding source
$src = Join-Path $env:TEMP "max-screen-nbt-src-$version"
if (Test-Path $src) { Remove-Item -Recurse -Force $src }
New-Item -ItemType Directory $src | Out-Null
foreach ($f in 'src', 'radxa', 'icon', 'notices', 'unlock', 'tools', '.cargo', 'build.rs', 'Cargo.toml', 'Cargo.lock', 'README.md', 'LICENSE', 'NOTICE.md') {
    Copy-Item -Recurse (Join-Path $root $f) $src
}
New-Item -ItemType Directory (Join-Path $src 'car-link') | Out-Null
foreach ($f in 'src', 'Cargo.toml', 'Cargo.lock') { Copy-Item -Recurse (Join-Path $root "car-link\$f") (Join-Path $src 'car-link') }
Compress-Archive -Path (Join-Path $src '*') -DestinationPath (Join-Path $out "NBT-CarPlay-$version-source.zip") -Force
Remove-Item -Recurse -Force $src
$zip = Join-Path $root "dist\NBT-CarPlay-$version.zip"
Compress-Archive -Path (Join-Path $out '*') -DestinationPath $zip -Force
$hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $zip).Hash.ToLowerInvariant()
"$hash  NBT-CarPlay-$version.zip" | Set-Content -Encoding ascii -LiteralPath "$zip.sha256"
Write-Host "Built $zip ($((Get-Item $zip).Length) bytes)"
Write-Host "sha256 $hash"
