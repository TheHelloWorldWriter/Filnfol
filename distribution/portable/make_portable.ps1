<#
.SYNOPSIS
Packs the existing release build as the portable kit.

.DESCRIPTION
Zips the exe with its README, the license and the settings file that makes a copy portable into
target/distribution/Filnfol-<version>-windows-x64-portable.zip. Nothing is built here; run
make_release.ps1 to build and pack.
#>

#Requires -Version 7

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$root = Resolve-Path (Join-Path $PSScriptRoot '..' '..')
$exe = Join-Path $root 'target' 'release' 'filnfol.exe'
$output = Join-Path $root 'target' 'distribution'
$files = Join-Path $output 'portable'

if (-not (Test-Path $exe)) {
  throw 'There is no release build. Run distribution/make_release.ps1 instead.'
}
$version = (Get-Item $exe).VersionInfo.ProductVersion

# Start empty, so that nothing from an earlier run is packed
if (Test-Path $files) {
  Remove-Item $files -Recurse -Force
}
New-Item $files -ItemType Directory | Out-Null

Copy-Item $exe $files
# With the line endings of Windows, for older versions of Notepad
Get-Content (Join-Path $PSScriptRoot 'README.txt') | Set-Content (Join-Path $files 'README.txt')
Get-Content (Join-Path $root 'LICENSE') | Set-Content (Join-Path $files 'LICENSE.txt')
# This file beside the exe is what makes the copy portable
Set-Content (Join-Path $files 'Filnfol.settings.json') '{}' -NoNewline

$zip = Join-Path $output "Filnfol-$version-windows-x64-portable.zip"
Compress-Archive (Join-Path $files '*') $zip -Force
Write-Host ('Created {0} ({1:N1} MB)' -f $zip, ((Get-Item $zip).Length / 1MB))
