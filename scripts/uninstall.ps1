# ถอน bl1z ที่ติดตั้งด้วย install.ps1
#   .\scripts\uninstall.ps1           # เอาโปรแกรมออก เก็บการตั้งค่าไว้
#   .\scripts\uninstall.ps1 -Purge    # ลบการตั้งค่าและปลั๊กอินด้วย (ไม่แตะ vault)
param([switch]$Purge)
$ErrorActionPreference = 'Stop'

$dir = Join-Path $env:LOCALAPPDATA 'Programs\bl1z'
if (Test-Path $dir) { Remove-Item -Recurse -Force $dir }
$link = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\bl1z.lnk'
if (Test-Path $link) { Remove-Item -Force $link }

$path = [Environment]::GetEnvironmentVariable('Path', 'User')
$new = @($path -split ';' | Where-Object { $_ -and $_ -ne $dir }) -join ';'
[Environment]::SetEnvironmentVariable('Path', $new, 'User')

if ($Purge) {
    foreach ($data in '.config\bl1z', '.bl1z\plugins') {
        $full = Join-Path $env:USERPROFILE $data
        if (Test-Path $full) { Remove-Item -Recurse -Force $full }
    }
}
Write-Host 'removed bl1z'
