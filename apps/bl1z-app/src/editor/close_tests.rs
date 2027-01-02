//! เปิดหน้าต่างจริง (แบบ headless) แล้วปิดก่อน autosave ทำงาน ข้อความต้องอยู่ในไฟล์

use super::EditorView;
use crate::settings::Settings;
use gpui::component::Root;
use gpui::{AppContext, TestAppContext};
use std::path::Path;

#[gpui::test]
fn closing_the_window_saves_what_was_just_typed(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let vault = dir.path().join("vault");
    std::fs::create_dir_all(&vault).unwrap();
    std::fs::write(vault.join("a.md"), "old").unwrap();
    // ไม่ให้เทสต์แตะค่าตั้งของเครื่อง
    unsafe { std::env::set_var("XDG_CONFIG_HOME", dir.path()) };
    let mut settings = Settings::default();
    settings.workspace.root = Some(vault.to_string_lossy().into_owned());

    cx.update(gpui::component::init);
    let mut editor = None;
    let (_root, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| EditorView::new(window, cx, settings.clone()));
        editor = Some(view.clone());
        Root::new(view, window, cx)
    });
    let editor = editor.unwrap();

    cx.update(|window, cx| {
        editor.update(cx, |this, cx| {
            this.open_document(Path::new("a.md"), window, cx);
            this.editor.update(cx, |state, cx| state.focus(window, cx));
        });
    });
    cx.run_until_parked();
    // พิมพ์จริงผ่านคีย์บอร์ด (`set_value` ไม่นับเป็นการแก้)
    cx.simulate_input("typed ");
    assert_eq!(std::fs::read_to_string(vault.join("a.md")).unwrap(), "old");

    assert!(cx.simulate_close());
    assert_eq!(
        std::fs::read_to_string(vault.join("a.md")).unwrap(),
        "typed old"
    );
}
