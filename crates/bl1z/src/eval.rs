use crate::ast::{BinaryOp, Expr, SpannedExpr, UnaryOp};
use crate::config::EngineConfig;
use crate::context::{Context, UserFunction};
use crate::error::{ErrorKind, FormulaError};
use crate::functions::FunctionRegistry;
use crate::span::Span;
use crate::value::Value;
use std::rc::Rc;

/// ประเมินผล SpannedExpr แล้วคืน Value
pub fn evaluate(
    expr: &SpannedExpr,
    ctx: &Context,
    registry: &FunctionRegistry,
) -> Result<Value, FormulaError> {
    let config = EngineConfig::default();
    let mut ctx_clone = ctx.clone();
    evaluate_impl(expr, &mut ctx_clone, registry, 0, &config)
}

/// Evaluate with custom EngineConfig.
///
/// Allows controlling max_depth and timeout (max_time_ms).
pub fn evaluate_with_config(
    expr: &SpannedExpr,
    ctx: &Context,
    registry: &FunctionRegistry,
    config: &EngineConfig,
) -> Result<Value, FormulaError> {
    // เส้นตายอยู่ใน thread-local เพื่อให้ lambda ที่ builtin (map, filter, ...) เรียกผ่าน
    // apply_lambda ใช้เส้นตายเดียวกัน; สูตรซ้อนในสูตรใช้เส้นตายของสูตรนอกสุด
    let _deadline = config.max_time_ms.map(DeadlineGuard::start);
    let mut ctx_clone = ctx.clone();
    evaluate_impl(expr, &mut ctx_clone, registry, 0, config)
}

thread_local! {
    /// เส้นตายของการประเมินที่กำลังทำใน thread นี้: (เวลาที่ต้องหยุด, max_ms ที่ตั้งไว้)
    static DEADLINE: std::cell::Cell<Option<(std::time::Instant, u64)>> =
        const { std::cell::Cell::new(None) };
}

/// ตั้งเส้นตายตอนเริ่มประเมิน และคืนค่าเดิมเมื่อจบ (รวมตอน error หรือ panic)
struct DeadlineGuard {
    previous: Option<(std::time::Instant, u64)>,
}

impl DeadlineGuard {
    fn start(max_ms: u64) -> Self {
        let previous = DEADLINE.get();
        if previous.is_none() {
            let until = std::time::Instant::now() + std::time::Duration::from_millis(max_ms);
            DEADLINE.set(Some((until, max_ms)));
        }
        Self { previous }
    }
}

impl Drop for DeadlineGuard {
    fn drop(&mut self) {
        DEADLINE.set(self.previous);
    }
}

/// เลยเส้นตายแล้ว = error E304 (ไม่มีเส้นตาย = ผ่านเสมอ)
fn check_deadline(span: Option<Span>) -> Result<(), FormulaError> {
    match DEADLINE.get() {
        Some((until, max_ms)) if std::time::Instant::now() > until => Err(FormulaError::new(
            ErrorKind::EvalError,
            "E304",
            &format!("หมดเวลาประมวลผล ({}ms timeout exceeded)", max_ms),
            span,
        )),
        _ => Ok(()),
    }
}

/// ประเมินผล SpannedExpr กับ mutable context (สำหรับ UDF registration)
pub fn evaluate_mut(
    expr: &SpannedExpr,
    ctx: &mut Context,
    registry: &FunctionRegistry,
) -> Result<Value, FormulaError> {
    let config = EngineConfig::default();
    evaluate_impl(expr, ctx, registry, 0, &config)
}

fn evaluate_impl(
    expr: &SpannedExpr,
    ctx: &mut Context,
    registry: &FunctionRegistry,
    depth: usize,
    config: &EngineConfig,
) -> Result<Value, FormulaError> {
    if depth > config.max_depth {
        return Err(FormulaError::new(
            ErrorKind::RecursionLimitExceeded,
            "E303",
            "การประมวลผลซ้อนลึกเกินกำหนด (Recursion limit exceeded)",
            Some(expr.meta.span),
        ));
    }

    // ตรวจเส้นตายทุก node (รวม body ของ lambda ที่ builtin เรียก)
    check_deadline(Some(expr.meta.span))?;
    let span = expr.meta.span;
    match &expr.expr {
        Expr::Literal(val) => Ok(val.clone()),
        Expr::Variable(name) => ctx.get(name).cloned().ok_or_else(|| {
            FormulaError::new(
                ErrorKind::VariableNotFound,
                "E601",
                &format!("ไม่พบตัวแปร '{}'", name),
                Some(span),
            )
        }),
        Expr::PropertyAccess { object, property } => {
            let obj = evaluate_impl(object, ctx, registry, depth + 1, config)?;
            match obj {
                Value::String(text) if property == "length" => {
                    Ok(Value::Number(text.chars().count() as f64))
                }
                Value::Array(items) if property == "length" => {
                    Ok(Value::Number(items.len() as f64))
                }
                Value::Duration(duration) => duration_part(&duration, property).ok_or_else(|| {
                    FormulaError::new(
                        ErrorKind::PropertyNotFound,
                        "E307",
                        &format!("ช่วงเวลาไม่มี property '{}'", property),
                        Some(span),
                    )
                }),
                Value::Map(map) => map.get(property).cloned().ok_or_else(|| {
                    FormulaError::new(
                        ErrorKind::PropertyNotFound,
                        "E307",
                        &format!("ไม่พบ property '{}'", property),
                        Some(span),
                    )
                }),
                Value::DateTime(timestamp) => date_part(timestamp, property).ok_or_else(|| {
                    FormulaError::new(
                        ErrorKind::PropertyNotFound,
                        "E307",
                        &format!("วันที่ไม่มี property '{}'", property),
                        Some(span),
                    )
                }),
                _ => Err(FormulaError::new(
                    ErrorKind::TypeError,
                    "E401",
                    "ไม่สามารถเข้าถึง property ของค่าที่ไม่ใช่ map ได้",
                    Some(span),
                )),
            }
        }
        Expr::IndexAccess { object, index } => {
            let obj = evaluate_impl(object, ctx, registry, depth + 1, config)?;
            let idx = evaluate_impl(index, ctx, registry, depth + 1, config)?;
            match (obj, idx) {
                (Value::Array(arr), Value::Number(n)) => {
                    if !n.is_finite() || n.fract() != 0.0 {
                        return Err(FormulaError::new(
                            ErrorKind::TypeError,
                            "E401",
                            &format!("index ของ array ต้องเป็นจำนวนเต็ม แต่ได้ {}", n),
                            Some(span),
                        ));
                    }
                    let i = n as usize;
                    if n < 0.0 || i >= arr.len() {
                        Err(FormulaError::new(
                            ErrorKind::IndexOutOfBounds,
                            "E308",
                            &format!("index {} นอกขอบเขต (ขนาด {})", n, arr.len()),
                            Some(span),
                        ))
                    } else {
                        Ok(arr[i].clone())
                    }
                }
                (Value::Array(_), _) => Err(FormulaError::new(
                    ErrorKind::TypeError,
                    "E401",
                    "index ของ array ต้องเป็นตัวเลข",
                    Some(span),
                )),
                _ => Err(FormulaError::new(
                    ErrorKind::TypeError,
                    "E401",
                    "ไม่สามารถ index ค่าที่ไม่ใช่ array ได้",
                    Some(span),
                )),
            }
        }
        Expr::Grouping(inner) => evaluate_impl(inner, ctx, registry, depth + 1, config),
        Expr::UnaryExpr { op, expr } => {
            let val = evaluate_impl(expr, ctx, registry, depth + 1, config)?;
            match op {
                UnaryOp::Neg => {
                    if let Value::Number(n) = val {
                        Ok(Value::Number(-n))
                    } else {
                        Err(FormulaError::new(
                            ErrorKind::TypeError,
                            "E401",
                            "ตัวดำเนินการลบใช้ได้กับตัวเลขเท่านั้น",
                            Some(span),
                        ))
                    }
                }
                UnaryOp::Pos => {
                    if let Value::Number(_) = val {
                        Ok(val)
                    } else {
                        Err(FormulaError::new(
                            ErrorKind::TypeError,
                            "E401",
                            "ตัวดำเนินการบวกใช้ได้กับตัวเลขเท่านั้น",
                            Some(span),
                        ))
                    }
                }
                UnaryOp::Not => {
                    if let Value::Bool(b) = val {
                        Ok(Value::Bool(!b))
                    } else {
                        Err(FormulaError::new(
                            ErrorKind::TypeError,
                            "E401",
                            "ตัวดำเนินการ NOT ใช้ได้กับ boolean เท่านั้น",
                            Some(span),
                        ))
                    }
                }
            }
        }
        Expr::BinaryExpr { left, op, right } => {
            let l = evaluate_impl(left, ctx, registry, depth + 1, config)?;
            let r = evaluate_impl(right, ctx, registry, depth + 1, config)?;
            match op {
                BinaryOp::Add => add_values(l, r, span),
                BinaryOp::Sub => sub_values(l, r, span),
                BinaryOp::Mul => mul_values(l, r, span),
                BinaryOp::Div => div_values(l, r, span),
                BinaryOp::Eq => Ok(Value::Bool(l == r)),
                BinaryOp::NotEq => Ok(Value::Bool(l != r)),
                BinaryOp::Lt => compare_values(l, r, span, BinaryOp::Lt),
                BinaryOp::Gt => compare_values(l, r, span, BinaryOp::Gt),
                BinaryOp::LtEq => compare_values(l, r, span, BinaryOp::LtEq),
                BinaryOp::GtEq => compare_values(l, r, span, BinaryOp::GtEq),
                BinaryOp::And => logic_and(l, r, span),
                BinaryOp::Or => logic_or(l, r, span),
            }
        }
        Expr::ArrayLiteral(elements) => {
            let values: Result<Vec<Value>, _> = elements
                .iter()
                .map(|e| evaluate_impl(e, ctx, registry, depth + 1, config))
                .collect();
            Ok(Value::Array(values?))
        }
        Expr::MapLiteral(pairs) => {
            let mut map = std::collections::HashMap::new();
            for (key, expr) in pairs {
                let value = evaluate_impl(expr, ctx, registry, depth + 1, config)?;
                map.insert(key.clone(), value);
            }
            Ok(Value::Map(map))
        }
        Expr::Lambda { params, body } => {
            // Capture current scope for closure
            let captured: std::collections::BTreeMap<String, Value> = ctx
                .get_all()
                .into_iter()
                .map(|(k, v)| (k, (*v).clone()))
                .collect();
            Ok(Value::Lambda(
                Rc::new((**body).clone()),
                params.clone(),
                captured,
                ctx.get_functions(),
            ))
        }
        Expr::FunctionDef { name, params, body } => {
            // Phase 10: Register user-defined function in context
            let func = UserFunction {
                name: name.clone(),
                params: params.clone(),
                body: Rc::new((**body).clone()),
            };
            ctx.set_function(func);
            Ok(Value::Null)
        }
        Expr::Sequence(exprs) => {
            // Phase 10: Evaluate each expression in sequence, return last result
            let mut result = Value::Null;
            for e in exprs {
                result = evaluate_impl(e, ctx, registry, depth + 1, config)?;
            }
            Ok(result)
        }
        Expr::FunctionCall { name, args } => {
            // Special handling for short-circuiting 'if' function (Phase 10 / recursion support)
            if name == "if" {
                // ไม่ใส่ค่ากรณีเท็จ = null (แบบ Obsidian)
                if !(2..=3).contains(&args.len()) {
                    return Err(FormulaError::new(
                        ErrorKind::FunctionError,
                        "E503",
                        &format!(
                            "ฟังก์ชัน '{}' ต้องการ 2 หรือ 3 อาร์กิวเมนต์ แต่ได้ {}",
                            name,
                            args.len()
                        ),
                        Some(span),
                    ));
                }
                let cond = evaluate_impl(&args[0], ctx, registry, depth + 1, config)?;
                let branch = if crate::builtins::higher_order::is_truthy(&cond) {
                    1
                } else {
                    2
                };
                return match args.get(branch) {
                    Some(arg) => evaluate_impl(arg, ctx, registry, depth + 1, config),
                    None => Ok(Value::Null),
                };
            }

            // Phase 10: Check user-defined functions first
            if let Some(user_func) = ctx.get_function(name.as_str()).cloned() {
                let evaluated_args: Vec<Value> = args
                    .iter()
                    .map(|a| evaluate_impl(a, ctx, registry, depth + 1, config))
                    .collect::<Result<_, _>>()?;

                if user_func.params.len() != evaluated_args.len() {
                    return Err(FormulaError::new(
                        ErrorKind::FunctionError,
                        "E503",
                        &format!(
                            "ฟังก์ชัน '{}' ต้องการ {} อาร์กิวเมนต์ แต่ได้ {}",
                            name,
                            user_func.params.len(),
                            evaluated_args.len()
                        ),
                        Some(span),
                    ));
                }

                // Create new context with current as parent
                let mut func_ctx = ctx.clone();
                for (i, param) in user_func.params.iter().enumerate() {
                    func_ctx.set(param, evaluated_args[i].clone());
                }
                return evaluate_impl(&user_func.body, &mut func_ctx, registry, depth + 1, config);
            }

            // Check if function name exists as a variable (might be a lambda)
            if let Some(Value::Lambda(_, _, _, _)) = ctx.get(name.as_str()) {
                let func_val = ctx.get(name.as_str()).unwrap().clone();
                let evaluated_args: Vec<Value> = args
                    .iter()
                    .map(|a| evaluate_impl(a, ctx, registry, depth + 1, config))
                    .collect::<Result<_, _>>()?;
                return apply_lambda_impl(&func_val, &evaluated_args, registry, depth + 1, config);
            }

            let func_info = registry.find_info(name).ok_or_else(|| {
                FormulaError::new(
                    ErrorKind::FunctionError,
                    "E502",
                    &format!("ไม่พบฟังก์ชัน '{}'", name),
                    Some(span),
                )
            })?;
            let is_variadic = func_info.arity == 999;
            if !is_variadic && func_info.arity != args.len() {
                return Err(FormulaError::new(
                    ErrorKind::FunctionError,
                    "E503",
                    &format!(
                        "ฟังก์ชัน '{}' ต้องการ {} อาร์กิวเมนต์ แต่ได้ {}",
                        name,
                        func_info.arity,
                        args.len()
                    ),
                    Some(span),
                ));
            }
            let evaluated_args: Vec<Value> = args
                .iter()
                .map(|a| evaluate_impl(a, ctx, registry, depth + 1, config))
                .collect::<Result<_, _>>()?;
            // lambda ที่ builtin เรียกผ่าน apply_lambda นับความลึกต่อจากจุดนี้ (ไม่เริ่มใหม่ที่ 0)
            let _lambda_base = LambdaBaseGuard::set(depth + 1, config.max_depth);
            // เรียกฟังก์ชันที่ implement ด้วย FormulaError โดยตรง
            let result = match func_info.boxed {
                Some(f) => f.call(&evaluated_args, registry),
                None => (func_info.call)(&evaluated_args, registry),
            };
            // builtin ที่วนนานเองโดยไม่เรียก lambda ต้องไม่ทำให้เลยเส้นตายแล้วยังได้ผลลัพธ์
            check_deadline(Some(span))?;
            result
        }
    }
}

/// Apply a lambda value to arguments.
/// Phase 9: Lambda & Higher-Order Functions
pub fn apply_lambda(
    lambda: &Value,
    args: &[Value],
    registry: &FunctionRegistry,
) -> Result<Value, FormulaError> {
    // ความลึกและเพดานของ builtin ที่เรียกอยู่ (ไม่มี = เรียกนอกการประเมินสูตร เริ่มที่ 0)
    let (depth, max_depth) = LAMBDA_BASE
        .get()
        .unwrap_or((0, EngineConfig::default().max_depth));
    let config = EngineConfig {
        max_depth,
        ..EngineConfig::default()
    };
    apply_lambda_impl(lambda, args, registry, depth, &config)
}

thread_local! {
    /// ความลึกและ max_depth ของ builtin ที่กำลังเรียกใน thread นี้ ให้ apply_lambda นับต่อ
    static LAMBDA_BASE: std::cell::Cell<Option<(usize, usize)>> =
        const { std::cell::Cell::new(None) };
}

/// ตั้งความลึกฐานของ lambda ระหว่างเรียก builtin และคืนค่าเดิมเมื่อจบ (รวมตอน error หรือ panic)
struct LambdaBaseGuard {
    previous: Option<(usize, usize)>,
}

impl LambdaBaseGuard {
    fn set(depth: usize, max_depth: usize) -> Self {
        Self {
            previous: LAMBDA_BASE.replace(Some((depth, max_depth))),
        }
    }
}

impl Drop for LambdaBaseGuard {
    fn drop(&mut self) {
        LAMBDA_BASE.set(self.previous);
    }
}

fn apply_lambda_impl(
    lambda: &Value,
    args: &[Value],
    registry: &FunctionRegistry,
    depth: usize,
    config: &EngineConfig,
) -> Result<Value, FormulaError> {
    match lambda {
        Value::Lambda(body_expr, params, captured_vars, captured_funcs) => {
            if params.len() != args.len() {
                return Err(FormulaError::new(
                    ErrorKind::FunctionError,
                    "E503",
                    &format!(
                        "lambda ต้องการ {} อาร์กิวเมนต์ แต่ได้ {}",
                        params.len(),
                        args.len()
                    ),
                    None,
                ));
            }

            // Build context from captured scope
            let mut lambda_ctx = Context::new();
            for (k, v) in captured_vars.iter() {
                lambda_ctx.set(k, v.clone());
            }
            for func in captured_funcs.values() {
                lambda_ctx.set_function(func.clone());
            }

            // Bind parameters
            for (i, param) in params.iter().enumerate() {
                lambda_ctx.set(param, args[i].clone());
            }

            // Evaluate body with the lambda context
            evaluate_impl(body_expr, &mut lambda_ctx, registry, depth + 1, config)
        }
        _ => Err(FormulaError::new(
            ErrorKind::TypeError,
            "E401",
            "ค่านี้ไม่ใช่ lambda ไม่สามารถเรียกได้",
            None,
        )),
    }
}

// ฟังก์ชันช่วยเหลือทางคณิตศาสตร์
fn add_values(l: Value, r: Value, span: Span) -> Result<Value, FormulaError> {
    use Value::*;
    match (l, r) {
        (Number(a), Number(b)) => Ok(Number(a + b)),
        (String(a), String(b)) => Ok(String(format!("{}{}", a, b))),
        (DateTime(at), other) => shift_date(at, other, 1, span),
        _ => Err(FormulaError::new(
            ErrorKind::TypeError,
            "E401",
            "การบวกใช้ได้กับ number+number หรือ string+string เท่านั้น",
            Some(span),
        )),
    }
}

fn sub_values(l: Value, r: Value, span: Span) -> Result<Value, FormulaError> {
    if let (Value::Number(a), Value::Number(b)) = (&l, &r) {
        Ok(Value::Number(a - b))
    } else if let (Value::DateTime(a), Value::DateTime(b)) = (&l, &r) {
        a.since(*b)
            .map(|between| Value::Duration(crate::value::Duration(between)))
            .map_err(|error| date_error(error, span))
    } else if let Value::DateTime(at) = l {
        shift_date(at, r, -1, span)
    } else {
        Err(FormulaError::new(
            ErrorKind::TypeError,
            "E401",
            "การลบใช้ได้กับตัวเลขเท่านั้น",
            Some(span),
        ))
    }
}

fn mul_values(l: Value, r: Value, span: Span) -> Result<Value, FormulaError> {
    if let (Value::Number(a), Value::Number(b)) = (&l, &r) {
        Ok(Value::Number(a * b))
    } else {
        Err(FormulaError::new(
            ErrorKind::TypeError,
            "E401",
            "ใช้กับตัวเลข",
            Some(span),
        ))
    }
}

fn div_values(l: Value, r: Value, span: Span) -> Result<Value, FormulaError> {
    if let (Value::Number(a), Value::Number(b)) = (&l, &r) {
        if *b == 0.0 {
            Err(FormulaError::new(
                ErrorKind::EvalError,
                "E301",
                "หารด้วยศูนย์",
                Some(span),
            ))
        } else {
            Ok(Value::Number(a / b))
        }
    } else {
        Err(FormulaError::new(
            ErrorKind::TypeError,
            "E401",
            "ใช้กับตัวเลข",
            Some(span),
        ))
    }
}

fn compare_values(l: Value, r: Value, span: Span, op: BinaryOp) -> Result<Value, FormulaError> {
    use std::cmp::Ordering;
    let ord = match (&l, &r) {
        (Value::Number(a), Value::Number(b)) => a.partial_cmp(b),
        (Value::String(a), Value::String(b)) => Some(a.cmp(b)),
        (Value::Bool(a), Value::Bool(b)) => Some(a.cmp(b)),
        (Value::DateTime(a), Value::DateTime(b)) => Some(a.cmp(b)),
        (Value::Null, Value::Null) => Some(Ordering::Equal),
        _ => {
            return Err(FormulaError::new(
                ErrorKind::TypeError,
                "E401",
                &format!(
                    "การเปรียบเทียบใช้ได้กับประเภทเดียวกันเท่านั้น (ได้รับ {:?} และ {:?})",
                    l, r
                ),
                Some(span),
            ));
        }
    };

    match ord {
        Some(ordering) => {
            let res = match op {
                BinaryOp::Lt => ordering == Ordering::Less,
                BinaryOp::Gt => ordering == Ordering::Greater,
                BinaryOp::LtEq => ordering != Ordering::Greater,
                BinaryOp::GtEq => ordering != Ordering::Less,
                _ => false,
            };
            Ok(Value::Bool(res))
        }
        None => Ok(Value::Bool(false)),
    }
}

fn logic_and(l: Value, r: Value, span: Span) -> Result<Value, FormulaError> {
    if let (Value::Bool(a), Value::Bool(b)) = (&l, &r) {
        Ok(Value::Bool(*a && *b))
    } else {
        Err(FormulaError::new(
            ErrorKind::TypeError,
            "E401",
            "AND ใช้ได้กับ boolean เท่านั้น",
            Some(span),
        ))
    }
}

fn logic_or(l: Value, r: Value, span: Span) -> Result<Value, FormulaError> {
    if let (Value::Bool(a), Value::Bool(b)) = (&l, &r) {
        Ok(Value::Bool(*a || *b))
    } else {
        Err(FormulaError::new(
            ErrorKind::TypeError,
            "E401",
            "OR ใช้ได้กับ boolean เท่านั้น",
            Some(span),
        ))
    }
}

/// ส่วนของวันที่ตาม UTC (เขียนแบบ Obsidian: `date(x).month`)
fn date_error(error: impl std::fmt::Display, span: Span) -> FormulaError {
    FormulaError::new(ErrorKind::TypeError, "E401", &error.to_string(), Some(span))
}

/// วันที่ บวก/ลบ ช่วงเวลา (ค่าช่วงเวลา หรือข้อความอย่าง `7d`, `1 day`)
fn shift_date(
    at: jiff::Timestamp,
    by: Value,
    sign: i64,
    span: Span,
) -> Result<Value, FormulaError> {
    let by = match by {
        Value::Duration(duration) => duration.0,
        Value::String(text) => text
            .parse::<jiff::Span>()
            .map_err(|error| date_error(error, span))?,
        other => {
            return Err(date_error(
                format!("วันที่บวกลบได้กับช่วงเวลาเท่านั้น แต่ได้ {}", other.type_name()),
                span,
            ));
        }
    };
    let by = if sign < 0 { by.negate() } else { by };
    // บวกบนปฏิทิน UTC เพื่อให้หน่วยเดือนและปีใช้ได้
    at.to_zoned_datetime(jiff::tz::TimeZone::UTC)
        .checked_add(by)
        .map(|moved| Value::DateTime(moved.timestamp()))
        .map_err(|error| date_error(error, span))
}

fn duration_part(duration: &crate::value::Duration, name: &str) -> Option<Value> {
    let unit = match name {
        "days" => jiff::Unit::Day,
        "hours" => jiff::Unit::Hour,
        "minutes" => jiff::Unit::Minute,
        "seconds" => jiff::Unit::Second,
        "milliseconds" => jiff::Unit::Millisecond,
        _ => return None,
    };
    duration
        .0
        .total((unit, jiff::SpanRelativeTo::days_are_24_hours()))
        .ok()
        .map(Value::Number)
}

fn date_part(timestamp: jiff::Timestamp, name: &str) -> Option<Value> {
    let at = timestamp.to_zoned_datetime(jiff::tz::TimeZone::UTC);
    let number = match name {
        "year" => f64::from(at.year()),
        "month" => f64::from(at.month()),
        "day" => f64::from(at.day()),
        "hour" => f64::from(at.hour()),
        "minute" => f64::from(at.minute()),
        "second" => f64::from(at.second()),
        "millisecond" => f64::from(at.millisecond()),
        _ => return None,
    };
    Some(Value::Number(number))
}
