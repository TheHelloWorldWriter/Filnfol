<#
.SYNOPSIS
Builds the release exe and packs it as the portable kit.
#>

#Requires -Version 7

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

Push-Location (Join-Path $PSScriptRoot '..')
try {
  cargo build --release --locked --package filnfol
  if ($LASTEXITCODE -ne 0) {
    throw "The build failed with exit code $LASTEXITCODE"
  }
} finally {
  Pop-Location
}

& (Join-Path $PSScriptRoot 'portable' 'make_portable.ps1')
