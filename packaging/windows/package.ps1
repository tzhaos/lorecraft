# Builds and packages LoreCraft for Windows (MSI + portable ZIP) using official
# ArtCraft / craft-update asset naming conventions:
#   lorecraft-<version>-windows-<arch>.msi
#   lorecraft-<version>-windows-<arch>-portable.zip

param(
    [ValidateSet("x64", "arm64")]
    [string]$Arch = "x64",
    [string]$Version = "",
    [switch]$Checksums
)

$ErrorActionPreference = "Stop"
$RepoRoot = Resolve-Path (Join-Path $PSScriptRoot "..\..")
Set-Location $RepoRoot

if ([string]::IsNullOrWhiteSpace($Version)) {
    if (-not [string]::IsNullOrWhiteSpace($env:LORECRAFT_VERSION)) {
        $Version = $env:LORECRAFT_VERSION
    } elseif (-not [string]::IsNullOrWhiteSpace($env:VERSION)) {
        $Version = $env:VERSION
    } else {
        $cargoToml = Get-Content (Join-Path $RepoRoot "Cargo.toml") -Raw
        if ($cargoToml -match '(?ms)^\[workspace\.package\].*?^version\s*=\s*"([^"]+)"') {
            $Version = $Matches[1]
        } else {
            throw "Could not resolve version from Cargo.toml"
        }
    }
}
$Version = $Version.TrimStart("v")

$Target = if ($Arch -eq "arm64") { "aarch64-pc-windows-msvc" } else { "x86_64-pc-windows-msvc" }
$WixArch = if ($Arch -eq "arm64") { "arm64" } else { "x64" }

# WiX ProductVersion requires numeric Major.Minor.Patch (no prerelease suffix).
$MsiVersion = ($Version -split '-')[0]

Write-Host ">>> Building LoreCraft v$Version for Windows $Arch ($Target)"
cargo build --release --locked --target $Target -p lorecraft -p lorecraft-cli
if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }

$TargetDir = Join-Path $RepoRoot "target\$Target\release"
$GuiExe = Join-Path $TargetDir "lorecraft.exe"
$CliExe = Join-Path $TargetDir "lorecraft-cli.exe"
if (-not (Test-Path $GuiExe)) { throw "Missing $GuiExe" }
if (-not (Test-Path $CliExe)) { throw "Missing $CliExe" }

# Optional Authenticode signing when official craft-common-actions signing script is configured.
if (-not [string]::IsNullOrWhiteSpace($env:CRAFT_SIGN_SCRIPT) -and (Test-Path $env:CRAFT_SIGN_SCRIPT)) {
    Write-Host ">>> Signing Windows executables via CRAFT_SIGN_SCRIPT"
    & $env:CRAFT_SIGN_SCRIPT $GuiExe $CliExe
    if ($LASTEXITCODE -ne 0) { throw "Signing executables failed" }
}

$DistDir = Join-Path $RepoRoot "dist\release"
New-Item -ItemType Directory -Force -Path $DistDir | Out-Null

# 1. Portable ZIP (exact layout expected by craft-update Windows self-update: exe + portable.txt at top level).
$StageDir = Join-Path $RepoRoot "target\package-stage\windows-$Arch"
if (Test-Path $StageDir) { Remove-Item -Recurse -Force $StageDir }
New-Item -ItemType Directory -Force -Path $StageDir | Out-Null

Copy-Item $GuiExe (Join-Path $StageDir "lorecraft.exe")
Copy-Item $CliExe (Join-Path $StageDir "lorecraft-cli.exe")
Set-Content -Path (Join-Path $StageDir "portable.txt") -Value "LoreCraft portable mode marker for craft-update self-updating." -Encoding UTF8
foreach ($doc in @("LICENSE-MIT", "LICENSE-APACHE", "NOTICE", "ATTRIBUTION.md", "README.md", "CHANGELOG.md")) {
    $src = Join-Path $RepoRoot $doc
    if (Test-Path $src) { Copy-Item $src (Join-Path $StageDir $doc) }
}

$ZipName = "lorecraft-$Version-windows-$Arch-portable.zip"
$ZipPath = Join-Path $DistDir $ZipName
if (Test-Path $ZipPath) { Remove-Item -Force $ZipPath }
Compress-Archive -Path (Join-Path $StageDir "*") -DestinationPath $ZipPath -CompressionLevel Optimal
Write-Host ">>> Created $ZipPath"

# 2. Windows Installer (.msi) via WiX 5 when available.
$WixExe = Get-Command wix -ErrorAction SilentlyContinue
if ($null -ne $WixExe) {
    $MsiName = "lorecraft-$Version-windows-$Arch.msi"
    $MsiPath = Join-Path $DistDir $MsiName
    if (Test-Path $MsiPath) { Remove-Item -Force $MsiPath }
    $WxsPath = Join-Path $PSScriptRoot "lorecraft.wxs"
    $IconPath = Join-Path $RepoRoot "assets\app-icon\lorecraft.ico"
    & wix build $WxsPath `
        -arch $WixArch `
        -d "ProductVersion=$MsiVersion" `
        -d "GuiExe=$GuiExe" `
        -d "CliExe=$CliExe" `
        -d "AppIcon=$IconPath" `
        -d "LicenseMit=$(Join-Path $RepoRoot 'LICENSE-MIT')" `
        -d "LicenseApache=$(Join-Path $RepoRoot 'LICENSE-APACHE')" `
        -d "NoticeFile=$(Join-Path $RepoRoot 'NOTICE')" `
        -o $MsiPath
    if ($LASTEXITCODE -ne 0) { throw "wix build failed" }
    $WixPdb = [System.IO.Path]::ChangeExtension($MsiPath, ".wixpdb")
    if (Test-Path $WixPdb) { Remove-Item -Force $WixPdb }
    if (-not [string]::IsNullOrWhiteSpace($env:CRAFT_SIGN_SCRIPT) -and (Test-Path $env:CRAFT_SIGN_SCRIPT)) {
        & $env:CRAFT_SIGN_SCRIPT $MsiPath
        if ($LASTEXITCODE -ne 0) { throw "Signing MSI failed" }
    }
    Write-Host ">>> Created $MsiPath"
} else {
    Write-Warning "wix CLI not found on PATH; skipping MSI generation (portable ZIP was created)."
}

if ($Checksums) {
    $SumPath = Join-Path $DistDir "SHA256SUMS.txt"
    $lines = Get-ChildItem -Path $DistDir -File |
        Where-Object { $_.Name -ne "SHA256SUMS.txt" } |
        Sort-Object Name |
        ForEach-Object {
            $hash = (Get-FileHash -Path $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
            "$hash  $($_.Name)"
        }
    Set-Content -Path $SumPath -Value $lines -Encoding UTF8
    Write-Host ">>> Created $SumPath"
}
