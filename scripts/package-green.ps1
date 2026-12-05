$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$release = Join-Path $root 'target\release'
$stage = Join-Path $root 'target\green\ZexArch-0.1.0-win-x64'

if (Test-Path -LiteralPath $stage) {
    try {
        Remove-Item -LiteralPath $stage -Recurse -Force
    } catch {
        # Explorer 可能仍加载旧 DLL。把已加载文件移出 stage 后重试，新 DLL 立即生效；
        # 锁定文件等 Explorer 重启后可手动清理。
        $locks = Join-Path $root 'target\green\locks'
        New-Item -ItemType Directory -Path $locks -Force | Out-Null
        Get-ChildItem -LiteralPath $stage -Recurse -File -ErrorAction SilentlyContinue |
            Where-Object { $_.Name -like 'zex-shell-win-*.dll*' } |
            ForEach-Object {
                Move-Item -LiteralPath $_.FullName -Destination $locks -Force -ErrorAction SilentlyContinue
            }
        Remove-Item -LiteralPath $stage -Recurse -Force
    }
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
