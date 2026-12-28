//! กล่องแก้คอลัมน์สูตร: ชื่อที่แสดง + สูตร + บอกว่าใช้ได้ไหม แล้วเขียนลง `.base`

use crate::palette::Palette;
use crate::views::ViewModel;
use base_view::formula::FormulaError;
use base_view::Table;
use gpui::component::input::{Input, InputState};
use gpui::prelude::*;
use gpui::{div, px, App, Entity, SharedString};
use mylist_core::i18n::I18n;
use std::time::Duration;

/// จำนวนแถวที่ลองคำนวณระหว่างพิมพ์ (รันบน UI thread จึงต้องเล็ก)
const PREVIEW_ROWS: usize = 20;
/// เวลาสูงสุดของการตรวจตอนพิมพ์ สูตรหนักต้องไม่ทำให้พิมพ์ค้าง
pub const PREVIEW_LIMIT: Duration = Duration::from_millis(200);

pub struct FormulaEditor {
    /// ชื่อสูตรที่กำลังแก้; None = คอลัมน์ใหม่ (ใช้ชื่อที่แสดงเป็นชื่อสูตร)
    pub name: Option<String>,
    pub label: Entity<InputState>,
    // shortcut: ช่องสูตรบรรทัดเดียว; สูตรยาวค่อยเปลี่ยนเป็น textarea
    pub expression: Entity<InputState>,
    /// ผลตรวจล่าสุด คิดเมื่อข้อความเปลี่ยน ไม่คิดตอนวาดจอ
    /// `Ok(false)` = ยังตรวจไม่จบในงบเวลา
    pub status: Result<bool, String>,
}

impl FormulaEditor {
    /// ชื่อสูตรและชื่อที่แสดงที่จะบันทึก
    pub fn target(&self, cx: &App) -> (String, String) {
        let label = self.label.read(cx).value().trim().to_owned();
        (self.name.clone().unwrap_or_else(|| label.clone()), label)
    }

    /// `Err` = ข้อความบอกว่าสูตรผิดตรงไหน (ลองกับแถวที่เห็นอยู่จริง)
    pub fn check(
        &self,
        model: &ViewModel,
        i18n: &I18n,
        limit: Duration,
        cx: &App,
    ) -> Result<bool, String> {
        let name = self.target(cx).0;
        if let Some(key) = name_problem(&model.formulas, self.name.is_none(), &name) {
            return Err(i18n.t(key).to_owned());
        }
        check(
            &model.table,
            &model.formulas,
            &name,
            self.expression.read(cx).value().as_ref(),
            limit,
        )
    }
}

/// คีย์ข้อความเมื่อชื่อใช้ไม่ได้: ว่าง หรือคอลัมน์ใหม่ชื่อซ้ำ (จะทับสูตรเดิม)
fn name_problem(
    formulas: &std::collections::BTreeMap<String, String>,
    new: bool,
    name: &str,
) -> Option<&'static str> {
    if name.is_empty() {
        Some("formula.name_missing")
    } else if new && formulas.contains_key(name) {
        Some("formula.name_taken")
    } else {
        None
    }
}

fn check(
    table: &Table,
    formulas: &std::collections::BTreeMap<String, String>,
    name: &str,
    expression: &str,
    limit: Duration,
) -> Result<bool, String> {
    base_view::expr::compile(expression).map_err(|error| error.to_string())?;
    let mut formulas = formulas.clone();
    formulas.insert(name.to_owned(), expression.to_owned());
    let mut sample = Table {
        columns: table.columns.clone(),
        rows: table.rows.iter().take(PREVIEW_ROWS).cloned().collect(),
    };
    let budget = base_view::formula::TableBudget::new(limit);
    let column = format!("formula.{name}");
    let report = match base_view::formula::apply(&mut sample, &formulas, &[column], &budget) {
        Ok(report) => report,
        // หมดงบ = ยังไม่รู้ว่าใช้ได้ไหม ไม่ใช่สูตรผิด
        Err(FormulaError::Timeout { .. }) => return Ok(false),
        Err(error) => return Err(error.to_string()),
    };
    match report.cell_errors.into_iter().find(|e| e.formula == name) {
        Some(error) => Err(error.message),
        None => Ok(true),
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
    use super::{check, name_problem};
    use base_view::{Row, Table};

    #[test]
    fn a_new_column_cannot_take_an_existing_name() {
        let formulas = [("m".to_owned(), "1".to_owned())].into();
        assert_eq!(
            name_problem(&formulas, true, "m"),
            Some("formula.name_taken")
        );
        assert_eq!(name_problem(&formulas, false, "m"), None);
        assert_eq!(
            name_problem(&formulas, true, ""),
            Some("formula.name_missing")
        );
    }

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
        let full = super::Duration::from_secs(2);
        assert_eq!(check(&table, &none, "m", "price / 12", full), Ok(true));
        // หมดงบไม่ใช่สูตรผิด
        let zero = super::Duration::ZERO;
        assert_eq!(check(&table, &none, "m", "price / 12", zero), Ok(false));
        assert!(check(&table, &none, "m", "price +", full).is_err());
        assert!(check(&table, &none, "m", "nope(price)", full).is_err());
    }
}
