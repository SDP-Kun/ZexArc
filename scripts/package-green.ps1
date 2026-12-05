$ErrorActionPreference = 'Stop'
$root = 'D:\workspace\zex-arc'
$release = Join-Path $root 'target\release'
$stage = Join-Path $root 'target\green\ZexArch-0.1.0-win-x64'

if (Test-Path -LiteralPath $stage) {
    Remove-Item -LiteralPath $stage -Recurse -Force
}
New-Item -ItemType Directory -Path $stage -Force | Out-Null

Copy-Item -LiteralPath (Join-Path $release 'zex-arch-egui.exe') -Destination (Join-Path $stage 'ZexArch.exe')
Copy-Item -LiteralPath (Join-Path $release 'zex_shell_win.dll') -Destination (Join-Path $stage 'zex-shell-win-0.1.0.dll')
Copy-Item -LiteralPath (Join-Path $root 'scripts\README-portable.txt') -Destination (Join-Path $stage 'README.txt')
foreach ($file in 'LICENSE-MIT', 'LICENSE-APACHE', 'THIRD-PARTY-NOTICES.md', 'THIRD-PARTY-LICENSES.txt') {
    Copy-Item -LiteralPath (Join-Path $root $file) -Destination $stage
}
New-Item -ItemType Directory -Path (Join-Path $stage 'THIRD-PARTY-NOTICES') -Force | Out-Null
Copy-Item -LiteralPath (Join-Path $root 'THIRD-PARTY-NOTICES\unrar-rs-LICENSE.txt') -Destination (Join-Path $stage 'THIRD-PARTY-NOTICES')

$zip = Join-Path $root 'target\green\ZexArch-0.1.0-win-x64.zip'
if (Test-Path -LiteralPath $zip) {
    Remove-Item -LiteralPath $zip -Force
}
Compress-Archive -LiteralPath $stage -DestinationPath $zip -CompressionLevel Optimal

"STAGE=$stage"
"ZIP=$zip"
"ZIP_MB=" + [math]::Round((Get-Item -LiteralPath $zip).Length / 1MB, 2)
Get-ChildItem -LiteralPath $stage -Recurse | ForEach-Object {
    "{0,-46} {1,10}" -f $_.FullName.Substring($stage.Length + 1), $(if ($_.PSIsContainer) { '<DIR>' } else { $_.Length })
}
