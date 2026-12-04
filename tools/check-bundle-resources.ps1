# Assert every file shipped by the portable package exists and is non-empty.
#
# Run from anywhere:
#   pwsh tools/check-bundle-resources.ps1
$ErrorActionPreference = 'Stop'

$root = Split-Path -Parent $PSScriptRoot
$files = @(
    'THIRD-PARTY-NOTICES.md',
    'THIRD-PARTY-LICENSES.txt',
    'LICENSE-MIT',
    'LICENSE-APACHE',
    'THIRD-PARTY-NOTICES/unrar-rs-LICENSE.txt',
    'scripts/README-portable.txt'
)

$problems = [System.Collections.Generic.List[string]]::new()

foreach ($relative in $files) {
    $path = Join-Path $root $relative
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
        $problems.Add("missing package resource: $path")
        continue
    }
    if ((Get-Item -LiteralPath $path).Length -eq 0) {
        $problems.Add("empty package resource: $path")
    }
}

if ($problems.Count -gt 0) {
    $problems | ForEach-Object { Write-Error $_ }
    exit 1
}

Write-Host "package resources: $($files.Count) files present and non-empty"
