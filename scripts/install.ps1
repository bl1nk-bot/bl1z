# ติดตั้ง bl1z จาก GitHub Releases (Windows x64) โดยไม่ต้องใช้สิทธิ์แอดมิน
#   .\scripts\install.ps1                 # release ล่าสุดที่มีไฟล์ Windows (รวม prerelease)
#   .\scripts\install.ps1 -Version <tag>
param([string]$Version)
$ErrorActionPreference = 'Stop'

$repo = 'bl1nk-bot/bl1z'
$api = "https://api.github.com/repos/$repo/releases"
$api = if ($Version) { "$api/tags/$Version" } else { "${api}?per_page=20" }
$releases = Invoke-RestMethod -Uri $api -UseBasicParsing
$asset = $releases | ForEach-Object { $_.assets } |
    Where-Object { $_.name -like 'bl1z-*-windows-*64.zip' } | Select-Object -First 1
if (-not $asset) { throw "no release of $repo has a Windows file yet" }

$tmp = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid())
New-Item -ItemType Directory $tmp | Out-Null
try {
    $zip = Join-Path $tmp $asset.name
    Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $zip -UseBasicParsing

    # ไม่ติดตั้งไฟล์ที่ตรวจ checksum ไม่ได้
    $sums = Join-Path $tmp 'sums'
    try { Invoke-WebRequest -Uri "$($asset.browser_download_url).sha256" -OutFile $sums -UseBasicParsing }
    catch { throw "the release has no checksum for $($asset.name)" }
    $want = ((Get-Content $sums -Raw).Trim() -split '\s+')[0]
    if ((Get-FileHash $zip -Algorithm SHA256).Hash -ne $want) { throw "checksum mismatch for $($asset.name)" }

    $dir = Join-Path $env:LOCALAPPDATA 'Programs\bl1z'
    New-Item -ItemType Directory -Force $dir | Out-Null
    Expand-Archive -Path $zip -DestinationPath $dir -Force

    $path = [Environment]::GetEnvironmentVariable('Path', 'User')
    if (($path -split ';') -notcontains $dir) {
        $new = (@($path -split ';' | Where-Object { $_ }) + $dir) -join ';'
        [Environment]::SetEnvironmentVariable('Path', $new, 'User')
    }
    $link = (New-Object -ComObject WScript.Shell).CreateShortcut(
        (Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\bl1z.lnk'))
    $link.TargetPath = Join-Path $dir 'bl1z.exe'
    $link.Save()
    Write-Host "installed $($asset.name) -> $dir (open a new terminal to use bl1z)"
}
finally {
    Remove-Item -Recurse -Force $tmp
}
