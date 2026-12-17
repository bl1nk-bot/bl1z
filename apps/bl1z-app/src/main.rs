//! จุดเริ่มต้นของแอป bl1z
//!
//! หน้าต่าง GPUI ถูกกันไว้หลังฟีเจอร์ `desktop` เพื่อให้ build ปกติ/workspace
//! ไม่ต้องใช้ system library ของ GPUI รัน GUI ด้วย:
//! รัน GUI: `cargo run -p bl1z-app --features desktop`

#[cfg(feature = "desktop")]
mod actions;
#[cfg(feature = "desktop")]
mod assets;
#[cfg(feature = "desktop")]
mod autocomplete;
#[cfg(feature = "desktop")]
mod editor;
#[cfg(feature = "desktop")]
mod icons;
#[cfg(feature = "desktop")]
mod keymap;
#[cfg(feature = "desktop")]
mod settings;
#[cfg(feature = "desktop")]
mod table;
#[cfg(feature = "desktop")]
mod theme;
#[cfg(feature = "desktop")]
mod themes;

#[cfg(not(feature = "desktop"))]
fn main() {
    println!(
        "{} (เปิด GUI ด้วย `--features desktop`)",
        mylist_core::PACKAGE_NAME
    );
}

#[cfg(feature = "desktop")]
fn main() {
    gui::run();
}

#[cfg(feature = "desktop")]
mod gui {
    use crate::assets;
    use crate::editor::EditorView;
    use gpui::component::Root;
    use gpui::prelude::*;
    use gpui::{TitlebarOptions, WindowBounds, WindowDecorations, WindowOptions, px, size};

    pub fn run() {
        let settings = crate::settings::Settings::load();
        let locale = settings.locale.clone();

        gpui_platform::application()
            .with_assets(assets::AppAssets)
            .run(move |cx| {
                // ธีมทั้งหมดมาจาก JSON ตาม settings.theme; ภาษาตาม settings.locale
                gpui::component::init(cx);
                crate::themes::init(cx, &settings);
                crate::keymap::bind(cx, &settings);

                let i18n = mylist_core::I18n::with_builtin(locale);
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

                let _window = cx
                    .open_window(window_options, |window, cx| {
                        let view = cx.new(|cx| EditorView::new(window, cx, settings.clone()));
                        cx.new(|cx| Root::new(view, window, cx))
                    })
                    .expect("open main window");
            });
    }
}
