//! กล่องแก้คอลัมน์สูตร: ชื่อที่แสดง + สูตร + บอกว่าใช้ได้ไหม แล้วเขียนลง `.base`

use crate::palette::Palette;
use crate::views::ViewModel;
use base_view::Table;
use gpui::component::input::{Input, InputState};
use gpui::prelude::*;
use gpui::{div, px, App, Entity, SharedString};

/// จำนวนแถวที่ลองคำนวณระหว่างพิมพ์ (รันบน UI thread จึงต้องเล็ก)
const PREVIEW_ROWS: usize = 20;

pub struct FormulaEditor {
    /// ชื่อสูตรที่กำลังแก้; None = คอลัมน์ใหม่ (ใช้ชื่อที่แสดงเป็นชื่อสูตร)
    pub name: Option<String>,
    pub label: Entity<InputState>,
    // shortcut: ช่องสูตรบรรทัดเดียว; สูตรยาวค่อยเปลี่ยนเป็น textarea
    pub expression: Entity<InputState>,
}

impl FormulaEditor {
    /// ชื่อสูตรและชื่อที่แสดงที่จะบันทึก
    pub fn target(&self, cx: &App) -> (String, String) {
        let label = self.label.read(cx).value().trim().to_owned();
        (self.name.clone().unwrap_or_else(|| label.clone()), label)
    }

    /// `Err` = ข้อความบอกว่าสูตรผิดตรงไหน (ลองกับแถวที่เห็นอยู่จริง)
    pub fn check(&self, model: &ViewModel, cx: &App) -> Result<(), String> {
        check(
            &model.table,
            &model.formulas,
            &self.target(cx).0,
            self.expression.read(cx).value().as_ref(),
        )
    }
}

fn check(
    table: &Table,
    formulas: &std::collections::BTreeMap<String, String>,
    name: &str,
    expression: &str,
) -> Result<(), String> {
    base_view::expr::compile(expression).map_err(|error| error.to_string())?;
    let mut formulas = formulas.clone();
    formulas.insert(name.to_owned(), expression.to_owned());
    let mut sample = Table {
        columns: table.columns.clone(),
        rows: table.rows.iter().take(PREVIEW_ROWS).cloned().collect(),
    };
    let budget = base_view::formula::TableBudget::new(base_view::formula::TABLE_EVAL_LIMIT);
    let column = format!("formula.{name}");
    let report = base_view::formula::apply(&mut sample, &formulas, &[column], &budget)
        .map_err(|error| error.to_string())?;
    match report.cell_errors.into_iter().find(|e| e.formula == name) {
        Some(error) => Err(error.message),
        None => Ok(()),
    }
}

/// วาดกล่อง; ปุ่มบันทึก/ปิดส่งมาจากผู้เรียก
pub fn panel(
    editor: &FormulaEditor,
    status: Result<SharedString, SharedString>,
    titles: [SharedString; 2],
    buttons: [gpui::AnyElement; 2],
    app: &App,
) -> gpui::AnyElement {
    let colors = Palette::from(app);
    let [name_title, formula_title] = titles;
    let (message, color) = match status {
        Ok(text) => (text, colors.muted),
        Err(text) => (text, colors.table_head_text),
    };
    div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .gap(px(crate::metrics::SPACE_XS))
        .p(px(crate::metrics::SPACE_SM))
        .w(px(420.))
        .border_1()
        .border_color(colors.table_line)
        .rounded(px(crate::metrics::RADIUS_MD))
        .text_size(px(crate::metrics::FONT_UI))
        .child(name_title)
        .child(Input::new(&editor.label))
        .child(formula_title)
        .child(Input::new(&editor.expression))
        .child(div().text_color(color).child(message))
        .child(
            div()
                .flex()
                .gap(px(crate::metrics::SPACE_XS))
                .children(buttons),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::check;
    use base_view::{Row, Table};

    #[test]
    fn check_reports_runtime_errors_not_only_syntax() {
        let table = Table {
            columns: vec!["price".into()],
            rows: vec![Row {
                path: "a.md".into(),
                cells: [("price".to_owned(), "12".to_owned())].into(),
            }],
        };
        let none = Default::default();
        assert!(check(&table, &none, "m", "price / 12").is_ok());
        assert!(check(&table, &none, "m", "price +").is_err());
        assert!(check(&table, &none, "m", "nope(price)").is_err());
    }
}
