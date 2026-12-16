# MAX Screen for NBT: release build -> Authenticode (E-Sys MAX's Artifact Signing, as MAX Diag) -> zip with the
# exe, README, LICENSE, NOTICE, the upstream permission text and the complete source (GPL-3.0: source with every copy)
# -> sha256. Nothing is uploaded. Run from anywhere:  pwsh -File tools\pack.ps1 [-NoSign]
param([switch]$NoSign)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$version = (Select-String -LiteralPath (Join-Path $root 'Cargo.toml') -Pattern '^version = "(.+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
$exeName = 'MAX-Screen-for-NBT.exe'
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
} finally { Pop-Location }
$out = Join-Path $root "dist\MAX-Screen-for-NBT-$version"
if (Test-Path $out) { Remove-Item -Recurse -Force $out }
New-Item -ItemType Directory -Force (Join-Path $out 'notices') | Out-Null
Copy-Item (Join-Path $root "target\release\$exeName") $out
if ($NoSign) {
    Write-Host "  NOT signed (-NoSign: a local check build, never shipped)" -ForegroundColor Yellow
} else {
    $tool = Join-Path $env:USERPROFILE '.dotnet\tools\sign.exe'
    $azure = 'C:\Program Files\Microsoft SDKs\Azure\CLI2\wbin'
    if (($env:PATH -split ';') -notcontains $azure) { $env:PATH = "$azure;$env:PATH" }
    & $tool code artifact-signing -ase 'https://eus.codesigning.azure.net' -asa 'esysmaxsign' -ascp 'esysmaxpublic' -act azure-cli -d 'MAX Screen for NBT' -u 'https://esysmax.com' -b $out $exeName -v warning
    if ($LASTEXITCODE -ne 0) { throw 'Artifact Signing failed (az login expired?)' }
    $sig = Get-AuthenticodeSignature -LiteralPath (Join-Path $out $exeName)
    if ($sig.Status -ne 'Valid' -or -not $sig.TimeStamperCertificate) { throw "$exeName is not validly signed and timestamped ($($sig.Status))" }
    Write-Host ("  signed   $exeName  " + $sig.SignerCertificate.GetNameInfo('SimpleName', $false))
}
foreach ($f in 'README.md', 'LICENSE', 'NOTICE.md') { Copy-Item (Join-Path $root $f) $out }
Copy-Item (Join-Path $root 'notices\PERMISSION-valinet-binary-releases.txt') (Join-Path $out 'notices')
# the complete corresponding source
$src = Join-Path $env:TEMP "max-screen-nbt-src-$version"
if (Test-Path $src) { Remove-Item -Recurse -Force $src }
New-Item -ItemType Directory $src | Out-Null
foreach ($f in 'src', 'radxa', 'icon', 'notices', 'tools', '.cargo', 'build.rs', 'Cargo.toml', 'Cargo.lock', 'README.md', 'LICENSE', 'NOTICE.md') {
    Copy-Item -Recurse (Join-Path $root $f) $src
}
Compress-Archive -Path (Join-Path $src '*') -DestinationPath (Join-Path $out "MAX-Screen-for-NBT-$version-source.zip") -Force
Remove-Item -Recurse -Force $src
$zip = Join-Path $root "dist\MAX-Screen-for-NBT-$version.zip"
Compress-Archive -Path (Join-Path $out '*') -DestinationPath $zip -Force
$hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $zip).Hash.ToLowerInvariant()
"$hash  MAX-Screen-for-NBT-$version.zip" | Set-Content -Encoding ascii -LiteralPath "$zip.sha256"
Write-Host "Built $zip ($((Get-Item $zip).Length) bytes)"
Write-Host "sha256 $hash"
