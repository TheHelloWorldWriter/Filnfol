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

$output = Join-Path $PSScriptRoot '..' '..' 'target' 'distribution'
$files = Join-Path $output 'portable'
$version = & (Join-Path $PSScriptRoot '..' 'common' 'stage_release.ps1') -Destination $files `
  -Readme (Join-Path $PSScriptRoot 'README.txt')

# This file beside the exe is what makes the copy portable
Set-Content (Join-Path $files 'Filnfol.settings.json') '{}' -NoNewline

$zip = Join-Path $output "Filnfol-$version-windows-x64-portable.zip"
Compress-Archive (Join-Path $files '*') $zip -Force
$zip = Get-Item $zip
Write-Host ('Created {0} ({1:N1} MB)' -f $zip, ($zip.Length / 1MB))
