# ติดตั้ง

## ติดตั้งด้วยสคริปต์

สคริปต์โหลดไฟล์จาก GitHub Releases ตรวจ checksum แล้วติดตั้งให้ผู้ใช้ปัจจุบัน ไม่ต้องใช้ sudo

```bash
scripts/install.sh              # Linux, macOS
scripts/uninstall.sh            # เก็บการตั้งค่าไว้ ใส่ --purge เพื่อลบ
```

```powershell
.\scripts\install.ps1           # Windows
.\scripts\uninstall.ps1         # ใส่ -Purge เพื่อลบการตั้งค่า
```

ระบุรุ่นด้วย `VERSION=<tag>` (`-Version <tag>` บน Windows)

> ตอนนี้ยังไม่มี release ที่มีไฟล์เหล่านี้ ระหว่างนี้บนลินุกซ์และ macOS ใช้ `scripts/install.sh --source` (ต้องมี Rust ได้เฉพาะ CLI/TUI) ส่วนด้านล่างคือการติดตั้งจากไฟล์เอง

## Windows (x64)

แตกไฟล์ `bl1z-<รุ่น>-windows-x64.zip` แล้วเปิด `bl1z.exe`
ไฟล์ยังไม่ได้เซ็นรับรอง ถ้า SmartScreen เตือน เลือก *More info* → *Run anyway*

## macOS

เลือก `arm64` (ชิป Apple) หรือ `x64` (Intel) แตก zip แล้วลาก `bl1z.app` ไปที่ Applications
แอปยังไม่ได้ notarize ครั้งแรกให้คลิกขวาที่แอป → *Open*

## Ubuntu และ Debian

ใช้ได้กับ Ubuntu 22.04 ขึ้นไป และ Debian 12 ขึ้นไป

```bash
sudo apt install ./bl1z-<รุ่น>-amd64.deb
```

ลินุกซ์อื่นใช้ `bl1z-<รุ่น>-linux-amd64.tar.gz` ต้องมีไดรเวอร์ Vulkan

## Nix

```bash
# ก่อน merge เข้า main ต้องระบุ branch
nix run "github:bl1nk-bot/bl1z?ref=claude-cloud/awesome-turing-n4zxtr"
```

## Container และ Helm

สำหรับรันคำสั่ง CLI กับ vault ไม่ใช่หน้าจอแอป ยังไม่มี image สาธารณะ ต้องสร้างและ push เข้า registry ของคุณเอง

```bash
docker/pack.sh 0.1.0-alpha.1
docker run --rm -v "$PWD/vault:/vault" bl1z:0.1.0-alpha.1 files

helm install report deploy/helm/bl1z \
  --set image.repository=<registry>/bl1z --set image.tag=0.1.0-alpha.1 \
  --set vault.existingClaim=<pvc> --set 'args={tasks,todo}'
```

ใส่ `--set schedule='0 * * * *'` เพื่อรันตามเวลา

## บิลด์จากซอร์ส

ดู [สำหรับผู้พัฒนา](development.md)
