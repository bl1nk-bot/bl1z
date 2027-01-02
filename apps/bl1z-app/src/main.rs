//! จุดเริ่มต้นของแอป bl1z
//!
//! หน้าต่าง GPUI ถูกกันไว้หลังฟีเจอร์ `desktop` เพื่อให้ build ปกติ/workspace
//! ไม่ต้องใช้ system library ของ GPUI รัน GUI ด้วย:
//! รัน GUI: `cargo run -p bl1z-app --features desktop`

mod cli;
mod system_fonts;

#[cfg(feature = "desktop")]
mod actions;
#[cfg(feature = "desktop")]
mod assets;
#[cfg(feature = "desktop")]
mod autocomplete;
#[cfg(feature = "desktop")]
mod editor;
#[cfg(feature = "desktop")]
mod fonts;
#[cfg(feature = "desktop")]
mod formula_editor;
#[cfg(feature = "desktop")]
mod icons;
#[cfg(feature = "desktop")]
mod keymap;
#[cfg(feature = "desktop")]
mod metrics;
#[cfg(feature = "desktop")]
mod palette;
#[cfg(feature = "desktop")]
mod preview;
#[cfg(feature = "desktop")]
mod register;
#[cfg(feature = "desktop")]
mod settings;
#[cfg(feature = "desktop")]
mod table;
#[cfg(feature = "desktop")]
mod themes;
#[cfg(feature = "desktop")]
mod views;

/// มีคำสั่ง = รัน CLI (ไม่เปิดหน้าต่าง) ไม่มีคำสั่ง = เปิดแอป
fn main() -> std::process::ExitCode {
    // ต้องย้ายโฟลเดอร์ตั้งค่าเดิม (mylist) ก่อน CLI หรือ socket จะสร้างโฟลเดอร์ใหม่ทับโอกาส
    #[cfg(feature = "desktop")]
    if let Err(error) = settings::Settings::adopt_legacy_config_dir() {
        eprintln!("error: ย้ายโฟลเดอร์ตั้งค่าเดิมไม่สำเร็จ: {error}");
        return std::process::ExitCode::FAILURE;
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "--gui") {
        run_app(true);
        return std::process::ExitCode::SUCCESS;
    }
    if !args.is_empty() {
        return cli::run(&args);
    }
    // พิมพ์ `bl1z` ในเทอร์มินัลหรือส่งท่อเข้ามา = TUI; เปิดจากไอคอน (stdin ว่าง) = หน้าต่าง
    if !opened_from_explorer() && stdin_is_interactive() {
        return cli::terminal_ui(None);
    }
    run_app(false);
    std::process::ExitCode::SUCCESS
}

/// Windows: ดับเบิลคลิกจะได้ console ใหม่ที่มีเราคนเดียว ต้องเปิดหน้าต่าง ไม่ใช่ TUI
#[cfg(windows)]
fn opened_from_explorer() -> bool {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetConsoleProcessList(processes: *mut u32, count: u32) -> u32;
        fn FreeConsole() -> i32;
    }
    let mut processes = [0u32; 2];
    // SAFETY: ส่ง buffer พร้อมขนาดจริงของมัน; FreeConsole ไม่มีพารามิเตอร์
    unsafe {
        let alone = GetConsoleProcessList(processes.as_mut_ptr(), 2) == 1;
        if alone {
            FreeConsole();
        }
        alone
    }
}

#[cfg(not(windows))]
fn opened_from_explorer() -> bool {
    false
}

fn stdin_is_interactive() -> bool {
    use std::io::IsTerminal;
    if std::io::stdin().is_terminal() {
        return true;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::FileTypeExt;
        std::fs::metadata("/dev/stdin")
            .is_ok_and(|m| m.file_type().is_fifo() || m.file_type().is_file())
    }
    #[cfg(not(unix))]
    false
}

#[cfg(not(feature = "desktop"))]
fn run_app(_from_cli: bool) {
    println!("bl1z (เปิด GUI ด้วย `--features desktop`)");
}

#[cfg(feature = "desktop")]
fn run_app(from_cli: bool) {
    gui::run(from_cli);
}

#[cfg(feature = "desktop")]
mod gui {
    use crate::assets;
    use crate::editor::EditorView;
    use gpui::component::Root;
    use gpui::prelude::*;
    use gpui::{TitlebarOptions, WindowBounds, WindowDecorations, WindowOptions, px, size};

    pub fn run(from_cli: bool) {
        // จอง socket ก่อนเปิดหน้าต่าง: CLI สองตัวพร้อมกันต้องได้หน้าต่างเดียว
        let requests = match bl1z_core::ipc::listen() {
            Ok(requests) => Some(requests),
            Err(error) if from_cli && error.kind() == std::io::ErrorKind::AddrInUse => return,
            Err(error) => {
                bl1z_core::log::write(&format!("CLI cannot reach this window: {error}"));
                None
            }
        };
        let settings = match crate::settings::Settings::load() {
            Ok(settings) => settings,
            Err(error) => {
                // ไฟล์ตั้งค่าเสีย = หยุดพร้อมบอก path/บรรทัด ไม่ใช่รันด้วยค่าดีฟอลต์เงียบ ๆ
                bl1z_core::log::write(&error.to_string());
                std::process::exit(1);
            }
        };
        // ย้ายข้อมูล metadata เดิมของ vault ไปไว้ใน .bl1z (ย้ายแล้วลบต้นฉบับ)
        if let Some(root) = settings.workspace.root.as_deref()
            && let Err(error) = bl1z_core::migrate_legacy(std::path::Path::new(root))
        {
            bl1z_core::log::write(&error.to_string());
        }
        let locale = settings.locale.clone();

        gpui_platform::application()
            .with_assets(assets::AppAssets)
            .run(move |cx| {
                let mut requests = requests;
                // ธีมทั้งหมดมาจาก JSON ตาม settings.theme; ภาษาตาม settings.locale
                gpui::component::init(cx);
                // ฟอนต์: ฝังมากับไบนารีและลงทะเบียนตรงนี้ — ไม่พึ่ง fontconfig ของเครื่อง
                crate::fonts::install(cx, &settings);
                crate::themes::init(cx, &settings);
                crate::keymap::bind(cx, &settings);

                let i18n = bl1z_core::I18n::with_builtin(locale);
                let title = i18n.t("app.window_title").to_string();

                let window_options = WindowOptions {
                    window_bounds: Some(WindowBounds::centered(None, size(px(900.), px(640.)), cx)),
                    titlebar: Some(TitlebarOptions {
                        title: Some(title.into()),
                        appears_transparent: true,
                        traffic_light_position: None,
                    }),
                    window_decorations: Some(WindowDecorations::Client),
                    ..Default::default()
                };

                // gpui 0.3: open_window คืน Task (async) แทน Result
                // เปิดหน้าต่างหลักไม่ได้ต้องจบแอป (เดิม .expect ทำให้ crash ดัง ๆ)
                let opening = cx.open_window(window_options, move |window, cx| {
                    let view = cx.new(|cx| EditorView::new(window, cx, settings.clone()));
                    view.update(cx, |view, cx| view.serve_cli(requests.take(), window, cx));
                    cx.new(|cx| Root::new(view, window, cx))
                });
                cx.spawn(async move |cx| {
                    if let Err(err) = opening.await {
                        bl1z_core::log::write(&format!("เปิดหน้าต่างหลักไม่ได้: {err:#}"));
                        cx.update(|cx| cx.quit());
                    }
                })
                .detach();
            });
    }
}
