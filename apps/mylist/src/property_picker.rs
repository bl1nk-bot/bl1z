//! กล่องเลือกว่าวิวจะเห็น property ไหน

use crate::palette::Palette;
use gpui::prelude::*;
use gpui::{div, px, AnyElement, App, SharedString, Window};
use std::rc::Rc;

/// property หนึ่งตัวในกล่อง
pub struct Choice {
    pub column: String,
    pub label: String,
    pub shown: bool,
}

/// วาดรายการติ๊กเลือก; คลิกแถวใดเรียก `on_toggle` ด้วยชื่อคอลัมน์
pub fn panel(
    choices: Vec<Choice>,
    on_toggle: Rc<dyn Fn(&str, &mut Window, &mut App)>,
    app: &App,
) -> AnyElement {
    let colors = Palette::from(app);
    let rows = choices.into_iter().map(|choice| {
        let on_toggle = on_toggle.clone();
        let mark = if choice.shown { "✓" } else { "" };
        div()
            .id(SharedString::from(format!("property-{}", choice.column)))
            .flex()
            .gap(px(crate::metrics::SPACE_SM))
            .cursor_pointer()
            .child(div().w(px(14.)).child(mark))
            .child(SharedString::from(choice.label))
            .on_click(move |_, window, cx| on_toggle(&choice.column, window, cx))
    });
    div()
        .id("properties")
        .flex()
        .flex_col()
        .flex_shrink_0()
        .gap(px(crate::metrics::SPACE_XS))
        .p(px(crate::metrics::SPACE_SM))
        .w(px(260.))
        .max_h(px(240.))
        .overflow_y_scroll()
        .border_1()
        .border_color(colors.table_line)
        .rounded(px(crate::metrics::RADIUS_MD))
        .text_size(px(crate::metrics::FONT_UI))
        .children(rows)
        .into_any_element()
}
