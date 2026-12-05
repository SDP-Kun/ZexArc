param(
    [string]$Output = ''
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$stage = Join-Path $root 'target\green\ZexArch-0.1.0-win-x64'
$msi = if ($Output) { $Output } else { Join-Path $root 'target\green\ZexArch-0.1.0-x64.msi' }

if (-not (Test-Path (Join-Path $stage 'ZexArch.exe'))) {
    throw "Green build not found: $stage. Run scripts/package-green.ps1 first."
}

$wix = Get-Command wix -ErrorAction SilentlyContinue
if (-not $wix) {
    Write-Host 'Installing WiX Toolset 5...'
    dotnet tool install --global wix --version 5.0.2 | Out-Null
    $env:PATH = "$env:USERPROFILE\.dotnet\tools;$env:PATH"
    $wix = Get-Command wix
}

Push-Location (Join-Path $root 'packaging\msi')
try {
    & $wix.Source build 'ZexArch.wxs' -arch x64 -o $msi
} finally {
    Pop-Location
}
if ($LASTEXITCODE -ne 0) {
    throw "wix build failed with $LASTEXITCODE"
}

"MSI=$msi"
