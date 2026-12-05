param(
    [string]$MsixPath = '',
    [string]$ExternalLocation = ''
)

$ErrorActionPreference = 'Stop'
$root = 'D:\workspace\zex-arc'
if (-not $MsixPath) {
    $MsixPath = Join-Path $root 'target\green\ZexArch.Shell.msix'
}
if (-not $ExternalLocation) {
    $ExternalLocation = Join-Path $root 'target\green\ZexArch-0.1.0-win-x64'
}
if (-not (Test-Path $MsixPath)) {
    throw "MSIX not found: $MsixPath"
}
if (-not (Test-Path $ExternalLocation)) {
    throw "External location not found: $ExternalLocation"
}

Add-AppxPackage -Path $MsixPath -ExternalLocation $ExternalLocation
& (Join-Path $ExternalLocation 'ZexArch.exe') --register-shell
"Installed: $MsixPath"
"External:  $ExternalLocation"
