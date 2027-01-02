//! กดคีย์จริงใน TUI ผ่าน pty แล้วตรวจผลจากหน้าจอ ไฟล์ใน vault และประวัติ
#![cfg(unix)]

use portable_pty::{CommandBuilder, PtySize, native_pty_system};
use std::io::{Read, Write};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

const TAB: &str = "\t";
const SHIFT_TAB: &str = "\x1b[Z";
const ESC: &str = "\x1b";
const UP: &str = "\x1b[A";
const DOWN: &str = "\x1b[B";
const RIGHT: &str = "\x1b[C";
const CTRL_D: &str = "\x04";
const CTRL_R: &str = "\x12";

struct Screen {
    writer: Box<dyn Write + Send>,
    output: Receiver<Vec<u8>>,
    seen: String,
}

impl Screen {
    fn send(&mut self, keys: &str) {
        self.writer.write_all(keys.as_bytes()).unwrap();
        self.writer.flush().unwrap();
        // แยกจังหวะ: Escape เดี่ยวต้องไม่ถูกอ่านรวมกับคีย์ถัดไปเป็น Alt
        std::thread::sleep(Duration::from_millis(60));
    }

    /// รอจนข้อความขึ้นจอ แล้วเริ่มสะสมใหม่
    fn expect(&mut self, wanted: &str) {
        let start = Instant::now();
        while !self.seen.contains(wanted) {
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "no {wanted:?} in {:?}",
                self.seen
            );
            let Ok(chunk) = self.output.recv_timeout(Duration::from_millis(100)) else {
                continue;
            };
            let text = String::from_utf8_lossy(&chunk);
            // crossterm ถามตำแหน่ง cursor ต้องตอบเหมือนเทอร์มินัลจริง
            if text.contains("\x1b[6n") {
                self.send("\x1b[1;1R");
            }
            self.seen.push_str(&text);
        }
        self.seen.clear();
    }
}

#[test]
fn documented_keys_work_in_a_real_terminal() {
    let vault = tempfile::tempdir().unwrap();
    let config = tempfile::tempdir().unwrap();
    let pty = native_pty_system()
        .openpty(PtySize {
            rows: 24,
            cols: 100,
            pixel_width: 0,
            pixel_height: 0,
        })
        .unwrap();
    let mut command = CommandBuilder::new(env!("CARGO_BIN_EXE_bl1z"));
    command.arg(format!("vault={}", vault.path().display()));
    command.env("XDG_CONFIG_HOME", config.path());
    command.env("BL1Z_NO_LAUNCH", "1");
    command.env("TERM", "xterm");
    let mut child = pty.slave.spawn_command(command).unwrap();
    drop(pty.slave);
    let mut reader = pty.master.try_clone_reader().unwrap();
    let (sender, output) = channel();
    std::thread::spawn(move || {
        let mut buffer = [0; 4096];
        while let Ok(n @ 1..) = reader.read(&mut buffer) {
            if sender.send(buffer[..n].to_vec()).is_err() {
                break;
            }
        }
    });
    let mut screen = Screen {
        writer: pty.master.take_writer().unwrap(),
        output,
        seen: String::new(),
    };

    screen.expect("bl1z> ");
    screen.send("create name=Zed content=hi\r");
    screen.expect("Zed.md");
    // โหมดคำแนะนำ: Tab เข้า, ↓ เลื่อน, Tab รับ, Enter รัน
    screen.send("daily:");
    screen.send(TAB);
    screen.expect("> daily:path");
    for _ in 0..3 {
        screen.send(DOWN);
    }
    screen.send(TAB);
    screen.send("\r");
    screen.expect("missing required parameter `content=`");
    // Shift+Tab ออกจากโหมดคำแนะนำ แล้ว Escape ล้างบรรทัด
    screen.send("ta");
    screen.send(TAB);
    screen.send(SHIFT_TAB);
    screen.send(ESC);
    screen.send("files\r");
    screen.expect("Zed.md");
    // → รับคำแนะนำ, ↑ เรียกประวัติ, Ctrl+R ค้นประวัติ
    screen.send("fil");
    screen.send(RIGHT);
    screen.send("\r");
    screen.expect("Zed.md");
    screen.send(UP);
    screen.send("\r");
    screen.expect("Zed.md");
    screen.send(CTRL_R);
    screen.send("crea");
    screen.expect("reverse-i-search");
    screen.send(ESC);
    screen.send(CTRL_D);
    // อ่านจนโปรแกรมจบ ไม่ให้ pty เต็ม
    assert!(child.wait().unwrap().success());

    assert_eq!(
        std::fs::read_to_string(vault.path().join("Zed.md")).unwrap(),
        "hi"
    );
    assert_eq!(
        std::fs::read_to_string(config.path().join("bl1z/cli_history")).unwrap(),
        "create name=Zed content=hi\ndaily:prepend\nfiles\n"
    );
}
