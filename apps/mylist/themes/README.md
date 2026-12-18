# Themes

ธีมทุกไฟล์ในโฟลเดอร์นี้เป็นรูปแบบ **Zed (schema v0.2.0)** — ไฟล์เดียวกับที่ Zed ใช้ แก้ด้วย theme editor บนเว็บของ Zed ได้ตรง ๆ
ธีมตั้งต้น 21 ชุดมาจาก [GPUI Kit](https://github.com/longbridge/gpui-kit) (Apache-2.0) และถูกย้ายเป็นรูปแบบ Zed แล้ว

เพิ่มธีมของคุณ: วางไฟล์ `.json` ของ Zed ใน `<config>/mylist/themes/` แล้วกดปุ่ม **Restart to load new themes** ในแผงเลือกธีม
สีที่ธีมไม่กำหนด จะใช้สีพื้นหลังหลักหรือค่าที่ไลบรารี UI คำนวณให้ (ธีม VSCode ยังไม่รองรับ)

ข้อจำกัดของการย้ายธีมตั้งต้นมาเป็น Zed (Zed มีคีย์น้อยกว่าไลบรารี UI):
- สีปุ่มแต่ละสถานะ (hover/active) สี chart และสีข้อความบนปุ่มหลักไม่มีคีย์ใน Zed — ไลบรารีคำนวณให้เอง
- คีย์เดียวของ Zed (เช่น `text`) ใช้แทนหลายบทบาทของไลบรารี สีที่ต่างกันในธีมเดิมจึงรวมเป็นสีเดียว
- ธีมที่ใช้ gradient หรือชื่อสี Tailwind (Aurora) ถูกแปลงเป็นสี hex (gradient ใช้สีแรก)
- ธีม Mellifluous เดิมปิดเงา (`shadow: false`) — Zed ไม่มีคีย์นี้ จึงใช้ค่าเริ่มต้นของไลบรารี

| ไฟล์ | ธีม | ต้นทาง |
|---|---|---|
| `adventure.json` | Adventure | https://github.com/mbadolato/iTerm2-Color-Schemes |
| `alduin.json` | Alduin | https://github.com/AlessandroYorba/Alduin |
| `asciinema.json` | Asciinema | https://asciinema.org |
| `aurora.json` | Aurora | https://github.com/longbridge/gpui-kit |
| `ayu.json` | Ayu | https://github.com/zed-industries/zed/blob/e62dd2a0e584154886ff86cc1e9e3e060558b977/assets/themes/ayu |
| `catppuccin.json` | Catppuccin | https://github.com/catppuccin/catppuccin |
| `everforest.json` | Everforest | https://github.com/sainnhe/everforest |
| `fahrenheit.json` | Fahrenheit | https://github.com/mbadolato/iTerm2-Color-Schemes |
| `flexoki.json` | Flexoki | https://github.com/kepano/flexoki |
| `gruvbox.json` | Gruvbox | https://github.com/morhetz/gruvbox |
| `harper.json` | Harper | https://github.com/mbadolato/iTerm2-Color-Schemes |
| `hybrid.json` | Hybrid | https://github.com/w0ng/vim-hybrid |
| `jellybeans.json` | Jellybeans | https://github.com/nanotech/jellybeans.vim |
| `kibble.json` | Kibble | https://github.com/mbadolato/iTerm2-Color-Schemes |
| `macos-classic.json` | macOS Classic | https://github.com/huacnlee/zed-theme-macos-classic |
| `mellifluous.json` | Mellifluous | https://github.com/ramojus/mellifluous.nvim |
| `molokai.json` | Molokai | https://github.com/tomasr/molokai |
| `solarized.json` | Solarized | https://ethanschoonover.com/solarized |
| `spaceduck.json` | Spaceduck | https://github.com/pineapplegiant/spaceduck |
| `tokyonight.json` | Tokyo | https://github.com/folke/tokyonight.nvim |
| `twilight.json` | Twilight | https://macromates.com |
