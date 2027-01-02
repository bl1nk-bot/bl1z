//! `bl1z dev:screenshot`: ภาพของหน้าต่างแอปเป็น PNG แบบ base64
//!
//! GPUI จับภาพเองไม่ได้นอก test build จึงอ่านพิกเซลของหน้าต่างจาก X11

use gpui::Window;

pub fn png_base64(window: &Window) -> Result<String, String> {
    #[cfg(target_os = "linux")]
    {
        x11(window)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = window;
        Err("coming soon: screenshots work on Linux (X11) only".into())
    }
}

#[cfg(target_os = "linux")]
fn x11(window: &Window) -> Result<String, String> {
    use base64::Engine;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{ConnectionExt, ImageFormat};

    let id = match HasWindowHandle::window_handle(window)
        .map_err(|e| e.to_string())?
        .as_raw()
    {
        RawWindowHandle::Xcb(handle) => handle.window.get(),
        _ => return Err("coming soon: screenshots work on X11 only, not Wayland".into()),
    };
    let fail = |e: &dyn std::fmt::Display| format!("cannot capture the window: {e}");
    let (connection, _) = x11rb::connect(None).map_err(|e| fail(&e))?;
    let size = connection
        .get_geometry(id)
        .map_err(|e| fail(&e))?
        .reply()
        .map_err(|e| fail(&e))?;
    let reply = connection
        .get_image(
            ImageFormat::Z_PIXMAP,
            id,
            0,
            0,
            size.width,
            size.height,
            u32::MAX,
        )
        .map_err(|e| fail(&e))?
        .reply()
        .map_err(|e| fail(&e))?;
    connection.flush().map_err(|e| fail(&e))?;
    let (width, height) = (u32::from(size.width), u32::from(size.height));
    if reply.data.len() < (width * height * 4) as usize {
        return Err(fail(&"unsupported pixel format"));
    }
    // X11 ส่ง BGRX
    let rgb: Vec<u8> = reply
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .take((width * height) as usize)
        .flat_map(|p| [p[2], p[1], p[0]])
        .collect();
    let picture = image::RgbImage::from_raw(width, height, rgb).ok_or("bad image size")?;
    let mut png = std::io::Cursor::new(Vec::new());
    picture
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|e| fail(&e))?;
    Ok(base64::engine::general_purpose::STANDARD.encode(png.into_inner()))
}
