param(
    [string]$MsixPath = '',
    [string]$ExternalLocation = ''
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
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
$process = Start-Process -FilePath (Join-Path $ExternalLocation 'ZexArch.exe') `
    -ArgumentList '--register-shell' -Wait -PassThru
if ($process.ExitCode -ne 0) {
    throw "ZexArch --register-shell failed with $($process.ExitCode)"
}
"Installed: $MsixPath"
"External:  $ExternalLocation"
