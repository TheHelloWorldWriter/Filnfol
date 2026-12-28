<#
.SYNOPSIS
Packs the existing release build as the installer.

.DESCRIPTION
Compiles filnfol.iss with the exe, its README and the license into
target/distribution/Filnfol-<version>-windows-x64-setup.exe. Nothing is built here; run
make_release.ps1 to build and pack.

.PARAMETER Iscc
The compiler of Inno Setup 7. By default, the one installed for the current user.
#>

#Requires -Version 7

param(
  [string] $Iscc = (Join-Path $env:LOCALAPPDATA 'Programs' 'Inno Setup 7' 'ISCC.exe')
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

if (-not (Test-Path $Iscc)) {
  throw "Inno Setup 7 was not found at $Iscc. Install it, or pass the path of ISCC.exe with -Iscc."
}

$output = Join-Path $PSScriptRoot '..' '..' 'target' 'distribution'
$files = Join-Path $output 'installer'
$version = & (Join-Path $PSScriptRoot '..' 'common' 'stage_release.ps1') -Destination $files
$output = Resolve-Path $output

# With the line endings of Windows, for older versions of Notepad
Get-Content (Join-Path $PSScriptRoot 'README.txt') | Set-Content (Join-Path $files 'README.txt')

& $Iscc "--define=AppVersion=$version" "--define=FilesDir=$(Resolve-Path $files)" `
  "--output-dir=$output" '--quiet' (Join-Path $PSScriptRoot 'filnfol.iss') | Out-Host
if ($LASTEXITCODE -ne 0) {
  throw "Inno Setup failed with exit code $LASTEXITCODE"
}

$setup = Get-Item (Join-Path $output "Filnfol-$version-windows-x64-setup.exe")
Write-Host ('Created {0} ({1:N1} MB)' -f $setup, ($setup.Length / 1MB))
