<#
.SYNOPSIS
  ถ่ายภาพหน้าจอ Mylist สำหรับเดโม/โปรโมต บน Windows (ไม่ต้องติดตั้งอะไรเพิ่ม)

.DESCRIPTION
  เปิดแอปจริงแล้วจับภาพหน้าต่างด้วย PrintWindow(PW_RENDERFULLCONTENT)
  ซึ่งจับได้แม้หน้าต่างถูกบังบางส่วน และได้ภาพจาก GPU compositor ตรง ๆ
  - สร้าง vault ตัวอย่างให้เองถ้าไม่ระบุ -Vault
  - เขียน settings.json ให้ชี้ไปที่ vault นั้น (ไม่แตะ config เดิมของผู้ใช้)
  - ค่าเริ่มต้นจับเฉพาะพื้นที่เนื้อหา (client area) ไม่เอาขอบหน้าต่าง

.EXAMPLE
  .\tools\demo\shots.ps1
  .\tools\demo\shots.ps1 -Preview -Out demo\shots
  .\tools\demo\shots.ps1 -Vault C:\notes -Shots 3 -Prompt
  .\tools\demo\shots.ps1 -Release -TitleBar
  .\tools\demo\shots.ps1 -ScreenCapture     # ถ้าภาพออกมาดำ (บางไดรเวอร์ GPU)
#>
[CmdletBinding()]
param(
    [string]$Out = "demo\shots",
    [string]$Vault,
    [switch]$Preview,
    [switch]$TitleBar,
    [switch]$Release,
    [switch]$NoBuild,
    [int]$Shots = 1,
    [int]$DelaySeconds = 2,
    [switch]$Prompt,
    [switch]$ScreenCapture
)

$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms

Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class Win32 {
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr hWnd, out RECT rect);
    [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr hWnd, ref POINT point);
    [StructLayout(LayoutKind.Sequential)]
    public struct POINT { public int X, Y; }
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hWnd, IntPtr hdc, uint flags);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int cmd);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
}
"@

[void][Win32]::SetProcessDPIAware()

function Write-Utf8([string]$Path, [string]$Text) {
    $dir = Split-Path -Parent $Path
    if ($dir -and -not (Test-Path $dir)) { New-Item -ItemType Directory -Path $dir -Force | Out-Null }
    # UTF-8 ไม่มี BOM: โน้ตภาษาไทยต้องอ่านได้ทั้งแอปและ editor อื่น
    [System.IO.File]::WriteAllText($Path, $Text, (New-Object System.Text.UTF8Encoding($false)))
}

function New-DemoVault([string]$Path) {
    New-Item -ItemType Directory -Path $Path -Force | Out-Null
    Write-Utf8 (Join-Path $Path "ยินดีต้อนรับ.md") @"
---
title: ยินดีต้อนรับ
tags:
  - mylist
  - เดโม
status: draft
---

# ยินดีต้อนรับสู่ Mylist

โน้ตทั้งหมดเป็นไฟล์ **Markdown ธรรมดา** บนเครื่องคุณ — ไม่มี cloud ไม่มีบัญชี
ลิงก์ไป [[โปรเจกต์]] และ [[โปรเจกต์|โครงการแรก]]

<callout icon="💡" color="yellow_bg">
	<p>หนึ่งบรรทัดคือหนึ่งบล็อก — แก้ในไฟล์ได้ตรง ๆ</p>
</callout>

| งาน | สถานะ |
| --- | --- |
| Preview | เสร็จ |
| บันทึกด้วย Ctrl+S | เสร็จ |

- [x] เปิด vault จากโฟลเดอร์
- [ ] เขียนโน้ตแรกของวันนี้
"@
    Write-Utf8 (Join-Path $Path "โปรเจกต์.md") @"
---
title: โปรเจกต์
owner: bl1nk
due: 2026-01-15
---

# โปรเจกต์

ตาราง property อยู่บน frontmatter ของไฟล์นี้เอง
"@
}

function Get-RepoRoot {
    $dir = $PSScriptRoot
    while ($dir -and -not (Test-Path (Join-Path $dir "Cargo.toml"))) {
        $dir = Split-Path -Parent $dir
    }
    if (-not $dir) { throw "หา repo root (Cargo.toml) ไม่เจอ" }
    return $dir
}

function Capture-Window([IntPtr]$Hwnd, [string]$Path, [switch]$IncludeFrame) {
    $win = New-Object Win32+RECT
    if (-not [Win32]::GetWindowRect($Hwnd, [ref]$win)) { throw "GetWindowRect ไม่สำเร็จ" }
    $winW = $win.Right - $win.Left
    $winH = $win.Bottom - $win.Top
    if ($winW -le 0 -or $winH -le 0) { throw "ขนาดหน้าต่างผิดปกติ: ${winW}x${winH}" }

    $full = New-Object System.Drawing.Bitmap($winW, $winH)
    $g = [System.Drawing.Graphics]::FromImage($full)
    try {
        if ($ScreenCapture) {
            # ทางสำรอง: คัดลอกจากหน้าจอตรง ๆ (หน้าต่างต้องอยู่หน้า ไม่ถูกบัง)
            $g.CopyFromScreen($win.Left, $win.Top, 0, 0, (New-Object System.Drawing.Size($winW, $winH)))
        } else {
            $hdc = $g.GetHdc()
            # 2 = PW_RENDERFULLCONTENT: จำเป็นกับหน้าต่างที่วาดด้วย GPU (DirectComposition)
            if (-not [Win32]::PrintWindow($Hwnd, $hdc, 2)) { throw "PrintWindow ไม่สำเร็จ" }
            $g.ReleaseHdc($hdc)
        }
    } finally {
        $g.Dispose()
    }

    $result = $full
    if (-not $IncludeFrame) {
        $client = New-Object Win32+RECT
        [void][Win32]::GetClientRect($Hwnd, [ref]$client)
        $origin = New-Object Win32+POINT
        $origin.X = 0; $origin.Y = 0
        [void][Win32]::ClientToScreen($Hwnd, [ref]$origin)
        $cropW = $client.Right - $client.Left
        $cropH = $client.Bottom - $client.Top
        $offsetX = $origin.X - $win.Left
        $offsetY = $origin.Y - $win.Top
        if ($cropW -gt 0 -and $cropH -gt 0) {
            $cropped = New-Object System.Drawing.Bitmap($cropW, $cropH)
            $cg = [System.Drawing.Graphics]::FromImage($cropped)
            $rect = New-Object System.Drawing.Rectangle(0, 0, $cropW, $cropH)
            $cg.DrawImage($full, $rect, (New-Object System.Drawing.Rectangle($offsetX, $offsetY, $cropW, $cropH)), [System.Drawing.GraphicsUnit]::Pixel)
            $cg.Dispose()
            $full.Dispose()
            $result = $cropped
        }
    }

    $result.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
    $result.Dispose()
}

# ---------- 1) เตรียม vault + config ----------
$repo = Get-RepoRoot
if (-not $Vault) {
    $Vault = Join-Path $env:TEMP ("mylist-demo-vault-" + [guid]::NewGuid().ToString("N").Substring(0, 8))
    New-DemoVault $Vault
    Write-Host "สร้าง vault ตัวอย่าง: $Vault" -ForegroundColor DarkGray
} elseif (-not (Test-Path $Vault)) {
    New-DemoVault $Vault
    Write-Host "สร้าง vault ใหม่: $Vault" -ForegroundColor DarkGray
}

$configHome = Join-Path $env:TEMP ("mylist-demo-config-" + [guid]::NewGuid().ToString("N").Substring(0, 8))
$settings = @{
    locale    = "th"
    workspace = @{ root = $Vault }
} | ConvertTo-Json -Depth 5
Write-Utf8 (Join-Path $configHome "mylist\settings.json") $settings

if (-not (Test-Path (Join-Path $repo $Out))) { New-Item -ItemType Directory -Path (Join-Path $repo $Out) -Force | Out-Null }
$outDir = Join-Path $repo $Out

# ---------- 2) build ----------
$profileArgs = @("build", "-p", "mylist", "--features", "desktop")
$exe = Join-Path $repo "target\debug\mylist.exe"
if ($Release) {
    $profileArgs += "--release"
    $exe = Join-Path $repo "target\release\mylist.exe"
}
if (-not $NoBuild) {
    Write-Host "→ build: cargo $($profileArgs -join ' ')" -ForegroundColor Cyan
    Push-Location $repo
    try { & cargo @profileArgs; if ($LASTEXITCODE -ne 0) { throw "cargo build ล้มเหลว" } }
    finally { Pop-Location }
}
if (-not (Test-Path $exe)) { throw "ไม่พบ $exe (ลองเอา -NoBuild ออก)" }

# ---------- 3) เปิดแอป ----------
# config_dir() ของแอปอ่าน XDG_CONFIG_HOME ก่อน → ตั้งให้ชี้ที่ config ชั่วคราวของสคริปต์
$env:XDG_CONFIG_HOME = $configHome
Write-Host "→ เปิดแอป (config ชั่วคราว: $configHome)" -ForegroundColor Cyan
$proc = Start-Process -FilePath $exe -PassThru
try {
    $deadline = (Get-Date).AddSeconds(30)
    while ((Get-Date) -lt $deadline) {
        Start-Sleep -Milliseconds 250
        $proc.Refresh()
        if ($proc.HasExited) { throw "แอปปิดตัวเองทันที (ดู log ที่ $configHome)" }
        if ($proc.MainWindowHandle -ne 0) { break }
    }
    if ($proc.MainWindowHandle -eq 0) { throw "ไม่พบหน้าต่างของแอปภายใน 30 วินาที" }
    [void][Win32]::ShowWindow($proc.MainWindowHandle, 5)
    [void][Win32]::SetForegroundWindow($proc.MainWindowHandle)

    if ($Preview) {
        Start-Sleep -Milliseconds 500
        Write-Host "→ ส่ง Ctrl+Shift+V (สลับไปโหมดดูตัวอย่าง)" -ForegroundColor Cyan
        [System.Windows.Forms.SendKeys]::SendWait("^+v")
    }

    for ($i = 1; $i -le $Shots; $i++) {
        if ($Prompt) {
            Read-Host "จัดหน้าจอให้พร้อมภาพที่ $i แล้วกด Enter" | Out-Null
        }
        Start-Sleep -Seconds $DelaySeconds
        $proc.Refresh()
        $name = if ($Shots -gt 1) { "shot-$i.png" } else { "shot.png" }
        $path = Join-Path $outDir $name
        Capture-Window -Hwnd $proc.MainWindowHandle -Path $path -IncludeFrame:$TitleBar
        $size = [math]::Round((Get-Item $path).Length / 1KB, 1)
        Write-Host ("  ✓ {0} ({1} KB)" -f $path, $size) -ForegroundColor Green
    }
} finally {
    if (-not $proc.HasExited) { $proc.CloseMainWindow() | Out-Null; Start-Sleep -Milliseconds 500 }
    if (-not $proc.HasExited) { $proc.Kill() }
}

Write-Host ""
Write-Host "เสร็จ — ภาพอยู่ที่ $outDir" -ForegroundColor Cyan
Get-ChildItem $outDir -Filter *.png | ForEach-Object { Write-Host ("  " + $_.Name) }
