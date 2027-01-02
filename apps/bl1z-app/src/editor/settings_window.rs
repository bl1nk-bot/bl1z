//! หน้าต่างตั้งค่า แยกจากหน้าต่างเขียน; สถานะและการทำงานยังอยู่ที่ [`EditorView`]

use super::EditorView;
use super::settings_page::Page;
use gpui::component::Root;
use gpui::component::input::{InputEvent, InputState};
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Entity, FocusHandle, KeyDownEvent, TitlebarOptions, Window,
    WindowBounds, WindowOptions, div, px, size,
};

struct SettingsWindow {
    editor: Entity<EditorView>,
    focus: FocusHandle,
}

impl Render for SettingsWindow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page: AnyElement = self
            .editor
            .update(cx, |editor, cx| editor.settings_view(cx));
        div()
            .size_full()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape"
                    && !this
                        .editor
                        .update(cx, |editor, cx| editor.settings_back(cx))
                {
                    window.remove_window();
                }
            }))
            .child(page)
    }
}

impl EditorView {
    /// เปิดหน้าต่างตั้งค่า หรือดึงอันที่เปิดอยู่ขึ้นมา
    pub(super) fn open_settings(&mut self, cx: &mut Context<Self>) {
        if let Some(handle) = self.settings_window
            && handle
                .update(cx, |_, window, _| window.activate_window())
                .is_ok()
        {
            return;
        }
        let editor = cx.entity();
        let title = self.i18n.t("settings.title").to_owned();
        // เปิดหลังจบ update ของ editor: หน้าต่างใหม่วาดทันทีและต้องอ่าน editor
        cx.defer(move |cx| open(editor, title, cx));
    }

    /// รันงานที่ต้องใช้หน้าต่างเขียน (กล่องเลือกโฟลเดอร์ การกู้คืนไฟล์) จากหน้าต่างตั้งค่า
    pub(super) fn in_main_window(
        &self,
        cx: &mut Context<Self>,
        work: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let (editor, main) = (cx.entity(), self.main_window);
        cx.defer(move |cx| {
            // หน้าต่างหลักปิดไปแล้ว = ไม่มีที่ให้ทำ
            let _ = main.update(cx, |_, window, cx| {
                window.activate_window();
                editor.update(cx, |editor, cx| work(editor, window, cx));
            });
        });
    }
}

fn open(editor: Entity<EditorView>, title: String, cx: &mut App) {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::centered(None, size(px(860.), px(620.)), cx)),
        titlebar: Some(TitlebarOptions {
            title: Some(title.into()),
            ..Default::default()
        }),
        ..Default::default()
    };
    let target = editor.clone();
    let opening = cx.open_window(options, move |window, cx| {
        target.update(cx, |editor, cx| {
            let placeholder = editor.i18n.t("settings.search").to_owned();
            let search = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
            editor.settings_sub = Some(cx.subscribe(&search, |_, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            }));
            editor.settings_search = Some(search);
            editor.settings_page = Page::Appearance;
        });
        let view = cx.new(|cx| {
            cx.observe(&target, |_, _, cx| cx.notify()).detach();
            let focus = cx.focus_handle();
            focus.focus(window, cx);
            SettingsWindow {
                editor: target.clone(),
                focus,
            }
        });
        cx.new(|cx| Root::new(view, window, cx))
    });
    cx.spawn(async move |cx| match opening.await {
        Ok(handle) => editor.update(cx, |editor, _| {
            editor.settings_window = Some(handle.into());
        }),
        Err(error) => bl1z_core::log::write(&format!("เปิดหน้าต่างตั้งค่าไม่ได้: {error:#}")),
    })
    .detach();
}
