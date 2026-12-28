<#
.SYNOPSIS
Collects the files that every kit contains: the release exe and the license.

.DESCRIPTION
Returns the version of the exe, for the names of the kits. Nothing is built here.

.PARAMETER Destination
The folder for the files. It is emptied first, so that nothing from an earlier run is packed.
#>

#Requires -Version 7

param(
  [Parameter(Mandatory)] [string] $Destination
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$root = Resolve-Path (Join-Path $PSScriptRoot '..' '..')
$exe = Join-Path $root 'target' 'release' 'filnfol.exe'

if (-not (Test-Path $exe)) {
  throw 'There is no release build. Run distribution/make_release.ps1 instead.'
}

if (Test-Path $Destination) {
  Remove-Item $Destination -Recurse -Force
}
New-Item $Destination -ItemType Directory | Out-Null

Copy-Item $exe $Destination
# With the line endings of Windows, for older versions of Notepad
Get-Content (Join-Path $root 'LICENSE') | Set-Content (Join-Path $Destination 'LICENSE.txt')

(Get-Item $exe).VersionInfo.ProductVersion
