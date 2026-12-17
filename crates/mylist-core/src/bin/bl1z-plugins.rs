//! CLI จัดการปลั๊กอิน bl1z: `bl1z-plugins <คำสั่ง>`
//!
//! ย้ายมาจาก `bl1z plugins` เพราะโฮสต้องอยู่ฝั่ง core ไม่ใช่ engine

fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    mylist_core::plugin_host::run_plugins(&args)
}
