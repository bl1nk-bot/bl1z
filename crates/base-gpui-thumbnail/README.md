# base-gpui-thumbnail

Integration crate สำหรับรวม Obsidian Base linked-data กับ embedded GPUI offscreen rendering.

หน้าที่ของ crate นี้มีสองชั้น:

- `resolve_view` ใช้ `base-view::BaseFile` และ `base-view::Vault` เพื่อ resolve ไฟล์จริงจาก relative paths, ใช้ Base/view filters, `views[].order`, `sort` และ `limit` แล้วสร้าง `RenderPlan` แบบ deterministic
- feature `gpui-render` ใช้ `HeadlessAppContext` กับ `gpui_platform` / `gpui_renderer_wgpu` 0.3.0 จาก crates.io เพื่อ render `RenderPlan` เป็น `image::RgbaImage`
- preview ของ property link ใช้ URL-style text แบบขีดเส้นใต้; image link ไม่ถูก render ใน table thumbnail และจะ render เป็นภาพเฉพาะ card/open-file context ตาม `base-view::property_display`

ชั้น `base-view` ไม่ถูกผูกกับ GPUI และ Base schema ไม่ถูกสร้างซ้ำใน crate นี้

## ใช้งาน

```rust,ignore
let base = base_view::BaseFile::parse(base_yaml)?;
let vault = base_view::Vault::new(vault_root);
let plan = base_gpui_thumbnail::resolve_view(&base, "Thumbnail", &vault, &files)?;
let image = base_gpui_thumbnail::render_thumbnail(
    &plan,
    base_gpui_thumbnail::ThumbnailSize::new(320, 180),
)?;
image.save("thumbnail.png")?;
```

เปิด renderer ด้วย feature:

```text
cargo run -p base-gpui-thumbnail --features gpui-render --example render_probe
```

ผลลัพธ์เป็นภาพ offscreen สำหรับ thumbnail/cover/ภาพขนาดเล็ก ไม่ใช่ iframe replacement หรือหน้าต่าง desktop หลักของแอป
