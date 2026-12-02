# Assert every file in tauri.conf.json `bundle.resources` exists and is non-empty.
#
# Run from anywhere:
#   pwsh tools/check-bundle-resources.ps1
$ErrorActionPreference = 'Stop'

$root = Split-Path -Parent $PSScriptRoot
$configPath = Join-Path $root 'apps/desktop/src-tauri/tauri.conf.json'
$baseDir = Split-Path -Parent $configPath
$config = Get-Content -LiteralPath $configPath -Raw | ConvertFrom-Json

$problems = [System.Collections.Generic.List[string]]::new()
$resources = $config.bundle.resources
$count = 0

foreach ($property in $resources.PSObject.Properties) {
    $count++
    $source = Join-Path $baseDir $property.Name
    if (-not (Test-Path -LiteralPath $source -PathType Leaf)) {
        $problems.Add("missing bundle resource: $source")
        continue
    }
    if ((Get-Item -LiteralPath $source).Length -eq 0) {
        $problems.Add("empty bundle resource: $source")
    }
}

if ($problems.Count -gt 0) {
    $problems | ForEach-Object { Write-Error $_ }
    exit 1
}

Write-Host "bundle resources: $count files present and non-empty"
