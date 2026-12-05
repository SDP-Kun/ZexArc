$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot

# Prefer the portable exe; fall back to direct HKCU cleanup if it is missing or fails.
$exe = Join-Path $root 'target\green\ZexArch-0.1.0-win-x64\ZexArch.exe'
$fallback = $true
if (Test-Path $exe) {
    $process = Start-Process -FilePath $exe -ArgumentList '--uninstall-shell' -Wait -PassThru
    if ($process.ExitCode -eq 0) {
        $fallback = $false
    } else {
        Write-Warning "ZexArch --uninstall-shell exited with $($process.ExitCode); cleaning registry directly."
    }
}
if ($fallback) {
    $guid = '{7B3C9A4E-2F6D-4C8B-9E1A-5D2F8C7A6B10}'
    Remove-Item -LiteralPath "HKCU:\Software\Classes\CLSID\$guid" -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath 'HKCU:\Software\Classes\*\shell\ZexArch' -Recurse -Force -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath 'HKCU:\Software\Classes\Directory\shell\ZexArch' -Recurse -Force -ErrorAction SilentlyContinue
    foreach ($ext in 'zip','7z','rar','tar','gz','bz2','xz','zst','tgz','tbz2','txz') {
        Remove-Item -LiteralPath "HKCU:\Software\Classes\SystemFileAssociations\.$ext\shell\ZexArch" -Recurse -Force -ErrorAction SilentlyContinue
        Remove-Item -LiteralPath "HKCU:\Software\Classes\ZexArch.$ext" -Recurse -Force -ErrorAction SilentlyContinue
        Remove-ItemProperty -Path "HKCU:\Software\Classes\.$ext\OpenWithProgids" -Name "ZexArch.$ext" -Force -ErrorAction SilentlyContinue
    }
}

Get-AppxPackage -Name 'ZexArch.Shell' -ErrorAction SilentlyContinue | Remove-AppxPackage
"Shell integration removed."
