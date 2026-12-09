<#
.SYNOPSIS
  Installs a RePixel MSI silently, checks it, runs the installed command-line program, and uninstalls it.

.DESCRIPTION
  For CI and for checking an installer by hand on a Windows machine that has no RePixel installed. It checks:
    - the programs and notices land in %LOCALAPPDATA%\Programs\RePixel, with a Start menu shortcut;
    - the installed repixel-cli.exe runs (--version, commands);
    - uninstalling removes the programs and the shortcut.
  The window is not opened: that needs a person looking at it.

.EXAMPLE
  pwsh packaging/windows/test-install.ps1 -Msi target\dist\RePixel-0.1.5-windows-x64.msi
#>
param([Parameter(Mandatory)] [string] $Msi)
$ErrorActionPreference = 'Stop'

$Msi = (Resolve-Path $Msi).Path
$Folder = Join-Path $env:LOCALAPPDATA 'Programs\RePixel'
$Shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'RePixel.lnk'
$Log = Join-Path ([IO.Path]::GetTempPath()) 'repixel-msi.log'

function Invoke-Msi([string] $Action) {
  $process = Start-Process msiexec.exe -ArgumentList $Action, "`"$Msi`"", '/qn', '/l*v', "`"$Log`"" -Wait -PassThru
  if ($process.ExitCode -ne 0) {
    Get-Content $Log -Tail 40
    throw "msiexec $Action failed with exit code $($process.ExitCode)"
  }
}

Write-Output "==> installing $(Split-Path $Msi -Leaf)"
Invoke-Msi '/i'
foreach ($file in 'repixel.exe', 'repixel-cli.exe', 'NOTICE', 'LICENSE-MIT', 'LICENSE-APACHE', 'ATTRIBUTION.md') {
  if (-not (Test-Path (Join-Path $Folder $file))) { throw "$file was not installed in $Folder" }
}
if (-not (Test-Path $Shortcut)) { throw "there is no Start menu shortcut at $Shortcut" }

$Cli = Join-Path $Folder 'repixel-cli.exe'
Write-Output '==> running the installed repixel-cli'
& $Cli --version
if ($LASTEXITCODE -ne 0) { throw "repixel-cli --version failed with exit code $LASTEXITCODE" }
& $Cli commands | Out-Null
if ($LASTEXITCODE -ne 0) { throw "repixel-cli commands failed with exit code $LASTEXITCODE" }

Write-Output '==> uninstalling'
Invoke-Msi '/x'
foreach ($path in (Join-Path $Folder 'repixel.exe'), (Join-Path $Folder 'repixel-cli.exe'), $Shortcut) {
  if (Test-Path $path) { throw "$path is still there after uninstalling" }
}
Write-Output 'installed, ran and uninstalled cleanly'
