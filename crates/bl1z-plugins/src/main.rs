//! CLI จัดการปลั๊กอิน bl1z: `bl1z-plugins <คำสั่ง>`
//!
//! ย้ายมาจาก `bl1z plugins`: โฮสเป็น crate ของตัวเอง ไม่อยู่ในเอนจินหรือ core

fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    bl1z_plugins::run_plugins(&args)
}
