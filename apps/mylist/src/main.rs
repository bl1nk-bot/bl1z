//! จุดเริ่มต้นของแอป mylist
//!
//! หน้าต่าง GPUI ถูกกันไว้หลังฟีเจอร์ `desktop` เพื่อให้ build ปกติ/workspace
//! ไม่ต้องใช้ system library ของ GPUI รัน GUI ด้วย:
//! `cargo run -p mylist --features desktop`

#[cfg(feature = "desktop")]
mod assets;
#[cfg(feature = "desktop")]
mod icons;
#[cfg(feature = "desktop")]
mod theme;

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
    use crate::{assets, icons, theme};
    use gpui::prelude::*;
    use gpui::{
        div, px, size, Application, Context, Render, TitlebarOptions, Window, WindowBounds,
        WindowDecorations, WindowOptions,
    };
    use gpui_component::Root;

    /// view ขั้นต่ำไว้ยืนยันว่า theme + icon ต่อกันครบ
    struct MylistView;

    impl Render for MylistView {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .bg(theme::CRUST)
                .text_color(theme::TEXT)
                .p(px(theme::SPACE_LG))
                .flex()
                .flex_col()
                .gap(px(theme::SPACE_SM))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(theme::SPACE_SM))
                        // มาร์กของแอป = Fluent Regular (outline)
                        .child(icons::app_mark().size(px(22.)).text_color(theme::ACCENT))
                        .child(div().text_size(px(18.)).child("Mylist")),
                )
                .child(nav_row(icons::AppIcon::Search, "Search"))
                .child(nav_row(icons::AppIcon::Agent, "Agent"))
                .child(nav_row(icons::AppIcon::Dashboard, "Dashboard"))
        }
    }

    fn nav_row(icon: icons::AppIcon, label: &'static str) -> impl IntoElement {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(theme::SPACE_SM))
            // ไอคอนในแอป = Fluent Filled
            .child(
                icons::in_app(icon)
                    .size(px(16.))
                    .text_color(theme::SUBTEXT0),
            )
            .child(label)
    }

    pub fn run() {
        Application::new()
            .with_assets(assets::AppAssets)
            .run(move |cx| {
                // 1) ลงทะเบียน gpui-component (widget + ไอคอน)
                gpui_component::init(cx);
                // 2) ใช้ palette ของเรา
                theme::apply(cx);

                // 3) ชื่อหน้าต่างจาก catalog YAML (เริ่มที่อังกฤษ แล้วค่อยสลับไทย)
                let i18n = mylist_core::I18n::with_builtin(mylist_core::i18n::LOCALE_EN);
                let title = i18n.t("app.window_title").to_string();

                let window_options = WindowOptions {
                    window_bounds: Some(WindowBounds::centered(size(px(900.), px(640.)), cx)),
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
                        let view = cx.new(|_cx| MylistView);
                        cx.new(|cx| Root::new(view, window, cx))
                    })
                    .expect("open main window");
            });
    }
}
