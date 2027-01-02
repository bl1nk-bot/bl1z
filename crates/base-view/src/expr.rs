//! ประเมิน expression ของ Obsidian Bases ต่อหนึ่งแถว ด้วย `bl1z`
//!
//! - property ที่ไม่มี = `null` (เงื่อนไขเทียบได้ false ไม่ error)
//! - อ้างอิงแบบมีจุด (`file.ext`, `note.age`, `formula.x`) ถูกแทนด้วย alias ระดับ token
//!   จึงไม่แก้ string literal หรือชื่อที่ยาวกว่า (`file.extension`)
//! - `note.` prefix ถูกถอดออก (Obsidian shorthand)
//! - method call (`status.contains("x")`, `file.hasTag("t")`) ส่งให้ parser ของ bl1z
//!   แปลงเป็น `contains(status, "x")`; `file` คือ map ของ `file.*` ทั้งแถว

use crate::dataset::Row;
use bl1z::ast::SpannedExpr;
use bl1z::lexer::{Token, TokenKind};
use bl1z::span::Span;
use bl1z::{
    builtins, evaluate_with_config, parse, tokenize, Context, EngineConfig, FormulaError,
    FunctionRegistry, Value,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::Range;
use std::time::Duration;

/// เวลาสูงสุดต่อการประเมินหนึ่งแถว: สูตรมาจากไฟล์ใน vault จึงต้องไม่ค้างแอป
const MAX_EVAL_MS: u64 = 250;

#[derive(Debug, thiserror::Error)]
pub enum ExprError {
    #[error("formula error: {0}")]
    Formula(#[from] FormulaError),
    #[error("expression ไม่ใช่ค่าที่ตีความเป็น boolean ได้")]
    NotBoolean,
}

/// expression ที่ compile แล้ว: parse และสร้าง registry ครั้งเดียว ใช้กับทุกแถวได้
pub struct CompiledExpr {
    ast: SpannedExpr,
    registry: FunctionRegistry,
    /// (alias, ชื่อ property) ของการอ้างอิงแบบมีจุด
    refs: Vec<(String, String)>,
    /// identifier ธรรมดาที่ใช้ใน expression
    names: BTreeSet<String>,
}

/// Compile expression และรายงาน syntax error ก่อนประเมินแต่ละแถว
///
/// # Arguments
///
/// * `expression` - สูตร boolean ที่ใช้ชื่อ property ของ `Row`
///
/// # Returns
///
/// ตัวประเมินที่ compile แล้ว หรือ `ExprError` เมื่อ syntax ไม่ถูกต้อง
///
/// # Examples
///
/// ```
/// use base_view::expr::compile;
/// let filter = compile(r#"status == "done""#).unwrap();
/// let row = base_view::dataset::Row {
///     path: "note.md".into(),
///     cells: [("status".into(), "done".into())].into_iter().collect(),
/// };
/// assert!(filter.eval(&row).unwrap());
/// ```
pub fn compile(expression: &str) -> Result<CompiledExpr, ExprError> {
    let config = eval_config();
    // สูตรยาวเกินเพดานของ engine ถูกปฏิเสธก่อนแปล: ให้ engine สร้าง error ความยาว (E204)
    // ซึ่งตรวจความยาวก่อนแตะข้อความ
    if expression.len() > config.max_formula_length {
        bl1z::parse_formula_with_config(expression, &config)?;
    }
    let tokens = tokenize(expression)?;
    let (rewritten, refs) = rewrite_refs(&tokens);
    let names = tokens
        .iter()
        .filter(|token| token.kind == TokenKind::Identifier)
        .map(|token| token.lexeme.clone())
        .collect();
    let ast = parse(&rewritten)?;

    Ok(CompiledExpr {
        ast,
        registry: registry(),
        refs,
        names,
    })
}

/// registry สำหรับสูตรของ Bases: built-ins ของ bl1z + ฟังก์ชันเฉพาะ Bases
///
/// # Arguments
///
/// ไม่มี
///
/// # Returns
///
/// registry ที่มี `today`, `duration`, `list`, `number`, `hasTag`, `hasLink`, `inFolder` เพิ่มจาก built-ins
///
/// # Examples
///
/// ```
/// assert!(base_view::expr::registry().find("hasTag").is_some());
/// ```
pub fn registry() -> FunctionRegistry {
    let mut registry = FunctionRegistry::new();
    builtins::register_all(&mut registry);
    crate::functions::register(&mut registry);
    crate::methods::register(&mut registry);
    registry
}

impl CompiledExpr {
    /// ชื่อ property ที่ expression อ้างแบบมีจุด เช่น `formula.total`, `file.ext`
    ///
    /// # Arguments
    ///
    /// ไม่มี
    ///
    /// # Returns
    ///
    /// ชื่อ property ตามลำดับที่พบ (ไม่ซ้ำ)
    ///
    /// # Examples
    ///
    /// ```
    /// let expr = base_view::expr::compile("formula.total * 2").unwrap();
    /// assert_eq!(expr.dotted_refs().collect::<Vec<_>>(), ["formula.total"]);
    /// ```
    pub fn dotted_refs(&self) -> impl Iterator<Item = &str> {
        self.refs.iter().map(|(_, property)| property.as_str())
    }

    /// ประเมินกับหนึ่งแถวและคืนผล boolean ของ expression
    ///
    /// # Arguments
    ///
    /// * `row` - แถวข้อมูลที่ใช้ resolve property; property ที่ไม่มีจะเป็น `null`
    ///
    /// # Returns
    ///
    /// `Ok(true/false)` หรือ `ExprError` เมื่อ evaluator ประเมินสูตรไม่ได้
    pub fn eval(&self, row: &Row) -> Result<bool, ExprError> {
        truthy(self.eval_value(row)?)
    }

    /// ประเมินกับหนึ่งแถวและคืนค่าดิบ (ใช้กับคอลัมน์สูตร)
    ///
    /// # Arguments
    ///
    /// * `row` - แถวข้อมูลที่ใช้ resolve property; property ที่ไม่มีจะเป็น `null`
    ///
    /// # Returns
    ///
    /// ค่าที่ประเมินได้ หรือ `ExprError` เมื่อ evaluator ประเมินไม่ได้
    ///
    /// # Examples
    ///
    /// ```
    /// use base_view::dataset::Row;
    /// let row = Row { path: "a.md".into(), cells: [("n".into(), "2".into())].into_iter().collect() };
    /// let value = base_view::expr::compile("n * 3").unwrap().eval_value(&row).unwrap();
    /// assert_eq!(value, bl1z::Value::Number(6.0));
    /// ```
    pub fn eval_value(&self, row: &Row) -> Result<Value, ExprError> {
        self.eval_value_with(row, &BTreeMap::new())
    }

    /// เหมือน [`CompiledExpr::eval_value`] แต่ property ใน `known` ใช้ค่าที่มีชนิดอยู่แล้ว
    /// (เช่นผลของสูตรก่อนหน้าที่เป็น list) แทนการแปลงจากข้อความในช่อง
    ///
    /// # Arguments
    ///
    /// * `row` - แถวข้อมูล
    /// * `known` - ชื่อ property → ค่าที่มีชนิด (เช่น `formula.a`)
    ///
    /// # Returns
    ///
    /// ค่าที่ประเมินได้ หรือ `ExprError`
    ///
    /// # Examples
    ///
    /// ```
    /// use base_view::dataset::Row;
    /// use bl1z::Value;
    /// let row = Row { path: "a.md".into(), cells: Default::default() };
    /// let known = [("formula.l".to_string(), Value::Array(vec![Value::String("ab".into())]))].into();
    /// let expr = base_view::expr::compile(r#"formula.l.contains("a")"#).unwrap();
    /// assert_eq!(expr.eval_value_with(&row, &known).unwrap(), Value::Bool(false));
    /// ```
    pub fn eval_value_with(
        &self,
        row: &Row,
        known: &BTreeMap<String, Value>,
    ) -> Result<Value, ExprError> {
        self.eval_value_within(row, known, Duration::from_millis(MAX_EVAL_MS))
    }

    /// เหมือน [`CompiledExpr::eval_value_with`] แต่ใช้เวลาได้ไม่เกิน `max_time`
    /// (และไม่เกินเพดานต่อครั้งปกติ) ให้สูตรทั้งตารางหยุดตามงบที่เหลือ
    pub(crate) fn eval_value_within(
        &self,
        row: &Row,
        known: &BTreeMap<String, Value>,
        max_time: Duration,
    ) -> Result<Value, ExprError> {
        let lookup = |property: &str| {
            let property = cell_name(property);
            known.get(property).cloned().unwrap_or_else(|| {
                cell_value(property, row.cells.get(property).map(String::as_str))
            })
        };
        let mut context = Context::new();
        // identifier ธรรมดา: ค่าจากแถว หรือ null ถ้าไม่มี
        for name in &self.names {
            context.set(name, lookup(name));
        }
        // `file` เปล่า ๆ = map ของ `file.*` ให้ method เช่น `file.hasTag()` ใช้เสมอ
        // (สเปก Obsidian); property ของ note ที่ชื่อ `file` เข้าถึงผ่าน `note.file`
        if self.names.contains("file") {
            context.set("file", file_map(row));
        }
        for (alias, property) in &self.refs {
            context.set(alias, lookup(property));
        }
        Ok(evaluate_with_config(
            &self.ast,
            &context,
            &self.registry,
            &eval_config_within(max_time),
        )?)
    }
}

/// (ชื่อตาม Obsidian, ชื่อช่องที่ loader เก็บ) ใต้ `file.`
const FILE_ALIASES: [(&str, &str); 2] = [("links", "outlinks"), ("backlinks", "inlinks")];

/// ชื่อช่องจริงของ property (`file.links` เก็บอยู่ในช่อง `file.outlinks`)
pub(crate) fn cell_name(property: &str) -> &str {
    match property {
        "file.links" => "file.outlinks",
        "file.backlinks" => "file.inlinks",
        other => other,
    }
}

/// คอลัมน์ `file.*` ที่ loader เก็บเป็น list คั่นด้วย ", "
const FILE_LIST_FIELDS: [&str; 6] = [
    "tags",
    "etags",
    "outlinks",
    "outlink_paths",
    "embeds",
    "inlinks",
];

/// คอลัมน์ `file.*` ที่เป็นข้อความเสมอ (โฟลเดอร์ชื่อ `2024` ยังเป็นข้อความ ไม่ใช่ตัวเลข)
const FILE_TEXT_FIELDS: [&str; 5] = ["folder", "path", "name", "basename", "ext"];

/// ค่าของ property หนึ่งช่องตามชนิดของมัน: list ของ `file.*` เป็น Array,
/// ข้อความของ `file.*` เป็น String, ที่เหลือแปลงตามรูปข้อความ
pub(crate) fn cell_value(property: &str, raw: Option<&str>) -> Value {
    let Some(field) = property.strip_prefix("file.") else {
        return typed(raw);
    };
    match raw {
        None => Value::Null,
        Some(raw) if FILE_LIST_FIELDS.contains(&field) => Value::Array(
            raw.split(crate::dataset::LIST_SEPARATOR)
                .filter(|item| !item.is_empty())
                .map(|item| Value::String(item.to_owned()))
                .collect(),
        ),
        Some(raw) if FILE_TEXT_FIELDS.contains(&field) => Value::String(raw.to_owned()),
        Some(raw) => typed(Some(raw)),
    }
}

fn file_map(row: &Row) -> Value {
    let mut map: HashMap<String, Value> = row
        .cells
        .iter()
        .filter_map(|(key, raw)| {
            let field = key.strip_prefix("file.")?;
            Some((field.to_owned(), cell_value(key, Some(raw))))
        })
        .collect();
    // ชื่อตาม Obsidian ชี้ข้อมูลเดียวกับที่ loader เก็บ
    for (name, source) in FILE_ALIASES {
        if let Some(value) = map.get(source).cloned() {
            map.insert(name.to_owned(), value);
        }
    }
    let properties = row
        .cells
        .iter()
        .filter(|(key, _)| !key.starts_with("file.") && !key.starts_with("formula."))
        .map(|(key, raw)| (key.clone(), cell_value(key, Some(raw))))
        .collect();
    map.insert("properties".to_owned(), Value::Map(properties));
    Value::Map(map)
}

/// Compile และประเมิน expression กับแถวเดียวในครั้งเดียว
///
/// # Arguments
///
/// * `expression` - สูตร boolean
/// * `row` - แถวข้อมูลสำหรับ resolve property
///
/// # Returns
///
/// ผล boolean หรือ `ExprError` จากการ tokenize, parse หรือ evaluate
pub fn eval_bool(expression: &str, row: &Row) -> Result<bool, ExprError> {
    compile(expression)?.eval(row)
}

/// แทน `a.b.c` ด้วย alias หนึ่งตัวต่อชื่อ property ระดับ token
/// คืน token ที่แทนแล้ว และรายการ (alias, ชื่อ property)
fn rewrite_refs(tokens: &[Token]) -> (Vec<Token>, Vec<(String, String)>) {
    let reserved: BTreeSet<&str> = tokens
        .iter()
        .filter(|token| token.kind == TokenKind::Identifier)
        .map(|token| token.lexeme.as_str())
        .collect();
    let scopes = bound_scopes(tokens);
    let mut next_alias = 0;
    let mut refs: Vec<(String, String)> = Vec::new();
    let mut out = Vec::with_capacity(tokens.len());

    let mut i = 0;
    while i < tokens.len() {
        // อ้างอิงแบบ bracket ที่มี prefix: `note["cost-usd"]`, `note["due date"]`
        if let Some((end, property)) = bracket_ref(tokens, i) {
            let alias = match refs.iter().find(|(_, name)| name == &property) {
                Some((alias, _)) => alias.clone(),
                None => {
                    let alias = fresh_alias(&reserved, &mut next_alias);
                    refs.push((alias.clone(), property));
                    alias
                }
            };
            out.push(Token {
                kind: TokenKind::Identifier,
                span: Span::new(tokens[i].span.start, tokens[end].span.end),
                lexeme: alias,
            });
            i = end + 1;
            continue;
        }

        // สะสม `ident (. ident)*` เป็นการอ้างอิงเดียว โดยไม่แทนสองกรณี:
        // ชื่อหลัง `.` เป็น property ของค่าข้างหน้า (`t.p.n` ที่ t ผูกไว้, `(x).y`)
        // และพารามิเตอร์ lambda/fn ภายในตัว lambda/fn นั้น (`x` ใน `x => x.n`)
        // เพราะ `x.n` คือ property ของค่าที่ผูกกับ x ไม่ใช่ช่อง `x.n` ของแถว
        let mut end = i;
        let after_dot = i > 0 && tokens[i - 1].kind == TokenKind::Dot;
        if tokens[i].kind == TokenKind::Identifier
            && !after_dot
            && !is_bound_at(&scopes, i, tokens[i].lexeme.as_str())
        {
            // หยุดก่อน `.ชื่อ(` เพราะนั่นคือ method call ไม่ใช่ส่วนของชื่อ property
            while is_kind(tokens, end + 1, &TokenKind::Dot)
                && is_kind(tokens, end + 2, &TokenKind::Identifier)
                && !is_kind(tokens, end + 3, &TokenKind::LParen)
            {
                end += 2;
            }
        }
        if end == i {
            out.push(tokens[i].clone());
            i += 1;
            continue;
        }

        let mut parts: Vec<&str> = tokens[i..=end]
            .iter()
            .step_by(2)
            .map(|token| token.lexeme.as_str())
            .collect();
        // `note.x` ย่อจาก `x` (Obsidian shorthand)
        if parts[0] == "note" {
            parts.remove(0);
        }
        let property = parts.join(".");

        let alias = match refs.iter().find(|(_, name)| name == &property) {
            Some((alias, _)) => alias.clone(),
            None => {
                let alias = fresh_alias(&reserved, &mut next_alias);
                refs.push((alias.clone(), property));
                alias
            }
        };
        out.push(Token {
            kind: TokenKind::Identifier,
            span: Span::new(tokens[i].span.start, tokens[end].span.end),
            lexeme: alias,
        });
        i = end + 1;
    }
    (out, refs)
}

/// ขอบเขตของชื่อที่ expression ผูกเป็นตัวแปรเอง: (ช่วง token ของตัว body, ชื่อ)
/// ได้จากพารามิเตอร์ lambda (`x =>`, `(a, b) =>`) และพารามิเตอร์ของ `fn ชื่อ(a, b) = ...`
fn bound_scopes(tokens: &[Token]) -> Vec<(Range<usize>, &str)> {
    let mut scopes = Vec::new();
    for (at, token) in tokens.iter().enumerate() {
        let (body, names) = match token.kind {
            TokenKind::Arrow if at > 0 => match tokens[at - 1].kind {
                TokenKind::Identifier => (at + 1, vec![tokens[at - 1].lexeme.as_str()]),
                TokenKind::RParen => (at + 1, params_before(tokens, at - 1)),
                _ => continue,
            },
            TokenKind::Fn => {
                let Some(close) = tokens[at..]
                    .iter()
                    .position(|token| token.kind == TokenKind::RParen)
                else {
                    continue;
                };
                // ข้าม `)` และ `=` ไปที่ตัว body
                (at + close + 2, params_before(tokens, at + close))
            }
            _ => continue,
        };
        let range = body..body_end(tokens, body);
        scopes.extend(names.into_iter().map(|name| (range.clone(), name)));
    }
    scopes
}

/// ตัว body ของ lambda/fn ยาวจนถึง `,` `;` หรือวงเล็บปิดที่ไม่มีคู่เปิดภายใน body
/// (ตรงกับที่ parser อ่าน body ด้วย `parse_expression`) คืน index ถัดจาก token สุดท้าย
fn body_end(tokens: &[Token], start: usize) -> usize {
    let mut depth = 0usize;
    for (at, token) in tokens.iter().enumerate().skip(start) {
        match token.kind {
            TokenKind::LParen | TokenKind::LBracket | TokenKind::LBrace => depth += 1,
            TokenKind::RParen | TokenKind::RBracket | TokenKind::RBrace => {
                if depth == 0 {
                    return at;
                }
                depth -= 1;
            }
            TokenKind::Comma | TokenKind::Semicolon if depth == 0 => return at,
            _ => {}
        }
    }
    tokens.len()
}

/// `name` ถูกผูกเป็นตัวแปรที่ตำแหน่ง token `at` หรือไม่
fn is_bound_at(scopes: &[(Range<usize>, &str)], at: usize, name: &str) -> bool {
    scopes
        .iter()
        .any(|(range, bound)| *bound == name && range.contains(&at))
}

/// identifier ใน `( ... )` ที่ปิดตรง `close`: เดินถอยไปจนเจอวงเล็บเปิด
fn params_before(tokens: &[Token], close: usize) -> Vec<&str> {
    let mut names = Vec::new();
    for token in tokens[..close].iter().rev() {
        match token.kind {
            TokenKind::LParen => break,
            TokenKind::Identifier => names.push(token.lexeme.as_str()),
            _ => {}
        }
    }
    names
}

/// alias ที่ไม่ชนกับ identifier ใน expression
fn fresh_alias(reserved: &BTreeSet<&str>, next: &mut usize) -> String {
    loop {
        let alias = format!("__bl1z_k{next}");
        *next += 1;
        if !reserved.contains(alias.as_str()) {
            return alias;
        }
    }
}

fn is_kind(tokens: &[Token], index: usize, kind: &TokenKind) -> bool {
    tokens.get(index).is_some_and(|token| token.kind == *kind)
}

/// จับรูปแบบ `ident ["key"]` → (index ปิด, ชื่อ property)
fn bracket_ref(tokens: &[Token], i: usize) -> Option<(usize, String)> {
    let prefixed = is_kind(tokens, i, &TokenKind::Identifier)
        && is_kind(tokens, i + 1, &TokenKind::LBracket)
        && is_kind(tokens, i + 2, &TokenKind::String)
        && is_kind(tokens, i + 3, &TokenKind::RBracket);
    if prefixed {
        let prefix = tokens[i].lexeme.as_str();
        let key = tokens[i + 2].lexeme.clone();
        let property = if prefix == "note" {
            key
        } else {
            format!("{prefix}.{key}")
        };
        return Some((i + 3, property));
    }

    None
}

/// ขีดจำกัดเวลาคำนวณของสูตรที่ผู้ใช้เขียนใน `.base` (filter, formula, summary ใช้ร่วมกัน)
pub(crate) fn eval_config() -> EngineConfig {
    eval_config_within(Duration::from_millis(MAX_EVAL_MS))
}

/// ค่าตั้ง engine ที่ใช้เวลาได้ไม่เกิน `max_time` และไม่เกินเพดานต่อครั้งปกติ
pub(crate) fn eval_config_within(max_time: Duration) -> EngineConfig {
    // ปัดขึ้นเป็นมิลลิวินาที: engine ต้องไม่หยุดก่อนงบหมดจริง ไม่งั้นงบเหลือเศษไม่ถึง 1ms
    // ที่ไม่มีวันถูกนับว่าหมด และทุกการประเมินหลังจากนั้นได้เพดาน 0ms
    let max_ms = u64::try_from(max_time.as_micros().div_ceil(1000)).unwrap_or(u64::MAX);
    EngineConfig {
        max_time_ms: Some(max_ms.min(MAX_EVAL_MS)),
        ..EngineConfig::default()
    }
}

pub(crate) fn typed(raw: Option<&str>) -> Value {
    let Some(raw) = raw else {
        return Value::Null;
    };
    if let Ok(number) = raw.parse::<f64>() {
        return Value::Number(number);
    }
    match raw {
        "true" => Value::Bool(true),
        "false" => Value::Bool(false),
        "" => Value::Null,
        _ => Value::String(raw.to_owned()),
    }
}

fn truthy(value: Value) -> Result<bool, ExprError> {
    match value {
        Value::Bool(value) => Ok(value),
        Value::Null => Ok(false),
        Value::Number(number) => Ok(number != 0.0),
        Value::String(value) => Ok(!value.is_empty()),
        _ => Err(ExprError::NotBoolean),
    }
}
