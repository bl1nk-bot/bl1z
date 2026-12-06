//! mylist desktop entry point.
//!
//! The native GPUI window lives behind the `desktop` feature so that default
//! and workspace builds do not require GPUI's system libraries. Build/run the
//! GUI with: `cargo run -p mylist --features desktop`.

#[cfg(feature = "desktop")]
mod assets;
#[cfg(feature = "desktop")]
mod icons;
#[cfg(feature = "desktop")]
mod theme;

#[cfg(not(feature = "desktop"))]
fn main() {
    println!(
        "{} (build with `--features desktop` to run the GUI)",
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

    /// Minimal view that proves the theme tokens + icon set are wired.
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
                        // app mark = Fluent Regular (outline)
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
            // in-app icon = Fluent Filled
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
                // 1) register gpui-component (widgets, icon assets)
                gpui_component::init(cx);
                // 2) apply our palette to the global gpui-component theme
                theme::apply(cx);

                // 3) localized app title from mylist-core's YAML catalogs
                let i18n = mylist_core::I18n::with_builtin(mylist_core::i18n::LOCALE_TH);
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
