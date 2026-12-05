param(
    [string]$CertificateThumbprint = '',
    [string]$Publisher = 'CN=ZexArch'
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$stage = Join-Path $root 'target\msix\stage'
$assets = Join-Path $root 'target\msix\assets'
$tools = Join-Path $root 'target\tools'
$output = Join-Path $root 'target\green\ZexArch.Shell.msix'
New-Item -ItemType Directory -Force -Path (Join-Path $root 'target\green') | Out-Null

function Find-SdkTool([string]$name) {
    $roots = @()
    if ($env:WINDOWS_SDK_BIN) { $roots += $env:WINDOWS_SDK_BIN }
    $roots += 'C:\Program Files (x86)\Windows Kits\10\bin'
    $roots += (Join-Path $tools 'sdkbuildtools')
    foreach ($rootPath in $roots) {
        if (-not (Test-Path $rootPath)) { continue }
        $found = Get-ChildItem $rootPath -Recurse -Filter $name -ErrorAction SilentlyContinue |
            Where-Object { $_.FullName -match '\\x64\\' } |
            Sort-Object FullName -Descending |
            Select-Object -First 1 -ExpandProperty FullName
        if ($found) { return $found }
    }
    return $null
}

function Ensure-SdkTools {
    if (Find-SdkTool 'makeappx.exe') { return }
    New-Item -ItemType Directory -Force -Path $tools | Out-Null
    $zip = Join-Path $tools 'sdkbuildtools.zip'
    Write-Host 'Downloading Windows SDK BuildTools from NuGet...'
    Invoke-WebRequest 'https://www.nuget.org/api/v2/package/Microsoft.Windows.SDK.BuildTools' -OutFile $zip
    Expand-Archive -LiteralPath $zip -DestinationPath (Join-Path $tools 'sdkbuildtools') -Force
}

Ensure-SdkTools
$makeappx = Find-SdkTool 'makeappx.exe'
if (-not $makeappx) {
    throw 'makeappx.exe not found. Install the Windows SDK or set WINDOWS_SDK_BIN.'
}

if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Force -Path (Join-Path $stage 'Assets') | Out-Null
New-Item -ItemType Directory -Force -Path $assets | Out-Null

# Generate the PNG ladder from the existing icon source.
cargo run -q -p zex-icon-gen -- (Join-Path $root 'assets\icon\parcel.svg') $assets

Add-Type -AssemblyName System.Drawing
function Resize-Png([string]$source, [string]$destination, [int]$size) {
    $image = [System.Drawing.Image]::FromFile($source)
    try {
        $bitmap = New-Object System.Drawing.Bitmap $size, $size
        try {
            $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
            try {
                $graphics.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
                $graphics.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
                $graphics.DrawImage($image, 0, 0, $size, $size)
            } finally {
                $graphics.Dispose()
            }
            $bitmap.Save($destination, [System.Drawing.Imaging.ImageFormat]::Png)
        } finally {
            $bitmap.Dispose()
        }
    } finally {
        $image.Dispose()
    }
}

$master = Join-Path $assets '256x256.png'
Resize-Png $master (Join-Path $stage 'Assets\storelogo.png') 50
Resize-Png $master (Join-Path $stage 'Assets\Square150x150Logo.png') 150
Resize-Png $master (Join-Path $stage 'Assets\Square44x44Logo.png') 44

$manifest = Get-Content (Join-Path $root 'packaging\msix\AppxManifest.xml') -Raw
$manifest = $manifest.Replace('Publisher="CN=ZexArch"', "Publisher=`"$Publisher`"")
Set-Content -Path (Join-Path $stage 'AppxManifest.xml') -Value $manifest -Encoding UTF8

# /nv: manifest-only sparse package; binaries live in ExternalLocation.
& $makeappx pack /d $stage /p $output /o /nv
if ($LASTEXITCODE -ne 0) { throw "makeappx failed with $LASTEXITCODE" }

if ($CertificateThumbprint) {
    $signtool = Find-SdkTool 'signtool.exe'
    if (-not $signtool) { throw 'signtool.exe not found.' }
    & $signtool sign /sha1 $CertificateThumbprint /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 $output
    if ($LASTEXITCODE -ne 0) { throw "signtool failed with $LASTEXITCODE" }
}

"MSIX=$output"
"PUBLISHER=$Publisher"
"UNSIGNED=$(-not $CertificateThumbprint)"
