//! CLI จัดการปลั๊กอิน bl1z: `bl1z-plugins <คำสั่ง>`
//!
//! ย้ายมาจาก `bl1z plugins`: โฮสอยู่ใน crate `plugin` ไม่อยู่ในเอนจินหรือ core

fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    plugin::formula::run_plugins(&args)
}
