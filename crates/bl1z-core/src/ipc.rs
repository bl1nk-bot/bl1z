//! ช่องทางคุยระหว่าง CLI กับแอปที่เปิดอยู่: unix socket หนึ่งบรรทัด JSON ต่อคำขอ
//!
//! คำขอ `{"argv":[...]}` คำตอบ `{"ok":bool,"out":"..."}`

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};

/// คำขอหนึ่งรายการที่แอปได้รับ: ส่งผลลัพธ์กลับทาง `reply`
pub struct Incoming {
    /// ชื่อคำสั่งตามด้วยอาร์กิวเมนต์
    pub argv: Vec<String>,
    /// ช่องตอบกลับ
    pub reply: Sender<Result<String, String>>,
}

/// ตำแหน่ง socket ของแอป
///
/// # Arguments
///
/// ไม่มี
///
/// # Returns
///
/// `<โฟลเดอร์ตั้งค่า>/app.sock`
///
/// # Examples
///
/// ```
/// assert!(bl1z_core::ipc::socket_path().ends_with("app.sock"));
/// ```
pub fn socket_path() -> PathBuf {
    crate::config::config_dir().join("app.sock")
}

#[cfg(unix)]
mod imp {
    use super::{Incoming, socket_path};
    use serde_json::{Value, json};
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::sync::mpsc::{Receiver, channel};
    use std::time::Duration;

    const WAIT: Duration = Duration::from_secs(30);

    pub fn request(argv: &[String]) -> Result<Option<Result<String, String>>, String> {
        let Ok(mut stream) = UnixStream::connect(socket_path()) else {
            return Ok(None);
        };
        let fail = |e: std::io::Error| format!("cannot talk to the app: {e}");
        stream.set_read_timeout(Some(WAIT)).map_err(fail)?;
        writeln!(stream, "{}", json!({ "argv": argv })).map_err(fail)?;
        let mut line = String::new();
        BufReader::new(stream).read_line(&mut line).map_err(fail)?;
        let reply: Value =
            serde_json::from_str(&line).map_err(|e| format!("bad reply from the app: {e}"))?;
        let out = reply["out"].as_str().unwrap_or_default().to_owned();
        Ok(Some(if reply["ok"] == true {
            Ok(out)
        } else {
            Err(out)
        }))
    }

    pub fn listen() -> std::io::Result<Receiver<Incoming>> {
        let path = socket_path();
        // แอปตัวอื่นรับอยู่แล้ว = ไม่แย่ง socket ของมัน
        if UnixStream::connect(&path).is_ok() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AddrInUse,
                "another app instance is already listening",
            ));
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        let listener = UnixListener::bind(&path)?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
        let (sender, receiver) = channel();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                if let Err(error) = serve(stream, &sender) {
                    crate::log::write(&format!("ipc: {error}"));
                }
            }
        });
        Ok(receiver)
    }

    fn serve(
        stream: UnixStream,
        sender: &std::sync::mpsc::Sender<Incoming>,
    ) -> std::io::Result<()> {
        stream.set_read_timeout(Some(WAIT))?;
        let mut line = String::new();
        BufReader::new(&stream).read_line(&mut line)?;
        if line.is_empty() {
            return Ok(());
        }
        let value: Value = serde_json::from_str(&line)?;
        let argv = value["argv"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        let (reply, answer) = channel();
        let result = sender
            .send(Incoming { argv, reply })
            .ok()
            .and_then(|()| answer.recv_timeout(WAIT).ok())
            .unwrap_or_else(|| Err("the app did not answer".to_owned()));
        let (ok, out) = match result {
            Ok(out) => (true, out),
            Err(out) => (false, out),
        };
        writeln!(&stream, "{}", json!({ "ok": ok, "out": out }))
    }
}

#[cfg(not(unix))]
mod imp {
    use super::Incoming;
    use std::sync::mpsc::Receiver;

    // shortcut: ยังไม่มี named pipe บน Windows คำสั่งที่ต้องใช้แอปจึงตอบว่าแอปไม่ได้รัน
    pub fn request(_argv: &[String]) -> Result<Option<Result<String, String>>, String> {
        Ok(None)
    }

    pub fn listen() -> std::io::Result<Receiver<Incoming>> {
        Err(std::io::ErrorKind::Unsupported.into())
    }
}

/// ส่งคำขอไปหาแอป
///
/// # Arguments
///
/// * `argv` - ชื่อคำสั่งตามด้วยอาร์กิวเมนต์
///
/// # Returns
///
/// `None` เมื่อแอปไม่ได้รัน; `Some(ผลของแอป)` เมื่อได้คำตอบ; error เมื่อคุยกันไม่สำเร็จ
///
/// # Examples
///
/// ```no_run
/// let reply = bl1z_core::ipc::request(&["ping".into()]).unwrap();
/// ```
pub fn request(argv: &[String]) -> Result<Option<Result<String, String>>, String> {
    imp::request(argv)
}

/// เปิดรับคำขอ (ฝั่งแอป)
///
/// # Arguments
///
/// ไม่มี
///
/// # Returns
///
/// ช่องรับคำขอ หรือ error เมื่อมีแอปอีกตัวรับอยู่หรือสร้าง socket ไม่ได้
///
/// # Examples
///
/// ```no_run
/// for incoming in bl1z_core::ipc::listen().unwrap() {
///     let _ = incoming.reply.send(Ok(incoming.argv.join(" ")));
/// }
/// ```
pub fn listen() -> std::io::Result<Receiver<Incoming>> {
    imp::listen()
}
