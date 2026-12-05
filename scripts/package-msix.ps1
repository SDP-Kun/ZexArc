param(
    [string]$CertificateThumbprint = ''
)

$ErrorActionPreference = 'Stop'
$root = 'D:\workspace\zex-arc'
$stage = Join-Path $root 'target\msix\stage'
$assets = Join-Path $root 'target\msix\assets'
$output = Join-Path $root 'target\green\ZexArch.Shell.msix'

function Find-SdkTool([string]$name) {
    $kits = 'C:\Program Files (x86)\Windows Kits\10\bin'
    if (-not (Test-Path $kits)) { return $null }
    Get-ChildItem $kits -Recurse -Filter $name -ErrorAction SilentlyContinue |
        Where-Object { $_.FullName -match '\\x64\\' } |
        Sort-Object FullName -Descending |
        Select-Object -First 1 -ExpandProperty FullName
}

$makeappx = Find-SdkTool 'makeappx.exe'
if (-not $makeappx) {
    throw 'makeappx.exe not found. Install the Windows SDK or add its x64 bin folder to PATH.'
}

if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Force -Path (Join-Path $stage 'Assets') | Out-Null
New-Item -ItemType Directory -Force -Path $assets | Out-Null

# Generate the PNG ladder from the existing icon source.
cargo run -q -p zex-icon-gen -- (Join-Path $root 'assets\icon\parcel.svg') $assets
Copy-Item (Join-Path $assets '48x48.png') (Join-Path $stage 'Assets\storelogo.png')
Copy-Item (Join-Path $assets '128x128.png') (Join-Path $stage 'Assets\Square150x150Logo.png')
Copy-Item (Join-Path $assets '48x48.png') (Join-Path $stage 'Assets\Square44x44Logo.png')

Copy-Item (Join-Path $root 'packaging\msix\AppxManifest.xml') (Join-Path $stage 'AppxManifest.xml')

& $makeappx pack /d $stage /p $output /o
if ($LASTEXITCODE -ne 0) { throw "makeappx failed with $LASTEXITCODE" }

if ($CertificateThumbprint) {
    $signtool = Find-SdkTool 'signtool.exe'
    if (-not $signtool) { throw 'signtool.exe not found.' }
    & $signtool sign /sha1 $CertificateThumbprint /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 $output
    if ($LASTEXITCODE -ne 0) { throw "signtool failed with $LASTEXITCODE" }
}

"MSIX=$output"
"UNSIGNED=$(-not $CertificateThumbprint)"
