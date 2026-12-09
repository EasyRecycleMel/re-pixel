<#
.SYNOPSIS
  Builds RePixel for Windows and packages it.

.DESCRIPTION
  Writes, in dist\release\ (or $env:DIST), where every system's packages go:
    RePixel-<version>-windows-<arch>.msi           installs RePixel for the current user (no administrator prompt)
    RePixel-<version>-windows-<arch>-portable.zip  repixel.exe and repixel-cli.exe, to run without installing

  The programs carry the C runtime inside them (+crt-static), so nothing else has to be installed.

  Signing: when the shared Craft signing action has set CRAFT_SIGN_SCRIPT, the programs and the MSI are signed with
  it. Otherwise they are left unsigned, with a warning, and Windows asks people to confirm them once
  (More info > Run anyway).

  Needs: Rust with the MSVC toolchain and the target, the Windows SDK (its resource compiler puts the icon inside
  repixel.exe), and WiX 5:  dotnet tool install --global wix --version 5.0.2

.EXAMPLE
  pwsh packaging/windows/package.ps1 -Arch x64
  pwsh packaging/windows/package.ps1 -Arch arm64 -SkipBuild
#>
param(
  [ValidateSet('x64', 'arm64')] [string] $Arch = 'x64',
  [switch] $SkipBuild
)
$ErrorActionPreference = 'Stop'
$Root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path

function Invoke-Native([string] $What, [scriptblock] $Block) {
  Write-Output "==> $What"
  & $Block
  if ($LASTEXITCODE -ne 0) { throw "$What failed with exit code $LASTEXITCODE" }
}

function Write-Warn([string] $Message) {
  if ($env:GITHUB_ACTIONS) { Write-Output "::warning::$Message" } else { Write-Warning $Message }
}

function Invoke-Signing([string[]] $Files) {
  if ($env:CRAFT_SIGN_SCRIPT) {
    & $env:CRAFT_SIGN_SCRIPT @Files
    if ($LASTEXITCODE -ne 0) { throw "signing failed with exit code $LASTEXITCODE" }
  } else {
    Write-Warn "unsigned: $(($Files | ForEach-Object { Split-Path $_ -Leaf }) -join ', ')"
  }
}

# The version lives in one place: [workspace.package] in the root Cargo.toml.
$Version = $null
$inPackage = $false
foreach ($line in Get-Content (Join-Path $Root 'Cargo.toml')) {
  if ($line -match '^\s*\[') { $inPackage = ($line.Trim() -eq '[workspace.package]'); continue }
  if ($inPackage -and $line -match '^\s*version\s*=\s*"([^"]+)"') { $Version = $Matches[1]; break }
}
if (-not $Version) { throw 'could not read [workspace.package] version from Cargo.toml' }
# An MSI version is numbers only, so a pre-release part is dropped there.
$MsiVersion = ($Version -split '-')[0]

$Target = @{ x64 = 'x86_64-pc-windows-msvc'; arm64 = 'aarch64-pc-windows-msvc' }[$Arch]
$TargetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $Root 'target' }
$Dist = if ($env:DIST) { $env:DIST } else { Join-Path $Root 'dist\release' }
New-Item -ItemType Directory -Force -Path $Dist | Out-Null
$Name = "RePixel-$Version-windows-$Arch"
# The files are gathered outside dist\release, which holds only what is handed out.
$Stage = Join-Path $TargetDir "windows-package\$Name"

Write-Output "RePixel $Version for Windows $Arch ($Target)"
if (-not $SkipBuild) {
  # The C runtime inside the programs; the icon and version details inside repixel.exe are required (build.rs).
  [Environment]::SetEnvironmentVariable('CARGO_TARGET_' + ($Target.ToUpper() -replace '-', '_') + '_RUSTFLAGS', '-C target-feature=+crt-static')
  $env:REPIXEL_REQUIRE_WINRES = '1'
  Invoke-Native "cargo build ($Target)" { cargo build --release --locked -p repixel -p repixel-cli --target $Target }
}
$Bin = Join-Path $TargetDir "$Target\release"

Remove-Item -Recurse -Force $Stage -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force -Path $Stage | Out-Null
Copy-Item (Join-Path $Bin 'repixel.exe'), (Join-Path $Bin 'repixel-cli.exe') $Stage
foreach ($file in 'NOTICE', 'LICENSE-MIT', 'LICENSE-APACHE', 'ATTRIBUTION.md') {
  Copy-Item (Join-Path $Root $file) $Stage
}
Invoke-Signing @((Join-Path $Stage 'repixel.exe'), (Join-Path $Stage 'repixel-cli.exe'))

$Msi = Join-Path $Dist "$Name.msi"
Remove-Item -Force $Msi -ErrorAction SilentlyContinue
Invoke-Native 'wix build' {
  wix build (Join-Path $PSScriptRoot 'repixel.wxs') -arch $Arch -culture en-us `
    -d "Version=$MsiVersion" -d "BinDir=$Stage" -d "IconPath=$(Join-Path $Root 'assets\app-icon\repixel.ico')" `
    -o $Msi
}
Remove-Item -Force -ErrorAction SilentlyContinue ([IO.Path]::ChangeExtension($Msi, '.wixpdb'))
Invoke-Signing @($Msi)

$Zip = Join-Path $Dist "$Name-portable.zip"
Remove-Item -Force $Zip -ErrorAction SilentlyContinue
Compress-Archive -Path $Stage -DestinationPath $Zip

# The command-line program runs where this machine can run the build.
$hostArch = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }
if (($Arch -eq 'x64' -and $hostArch -eq 'AMD64') -or ($Arch -eq 'arm64' -and $hostArch -eq 'ARM64')) {
  Invoke-Native 'repixel-cli --version' { & (Join-Path $Stage 'repixel-cli.exe') --version }
}
Get-Item $Msi, $Zip | Format-Table Name, Length
