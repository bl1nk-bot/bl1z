//! contract: เวลาจำกัด (`max_time_ms`) ต้องหยุดสูตรได้จริง รวมงานที่วนอยู่ใน lambda ของ map

use bl1z::config::EngineConfig;
use bl1z::eval::evaluate_with_config;
use bl1z::{Context, FunctionRegistry, builtins, parse, tokenize};
use std::time::{Duration, Instant};

// สูตรที่ map แล้วสร้าง list ใหม่ในทุกรอบ ใช้เวลานานกว่า 20ms มาก: ต้องคืน error หมดเวลา (E304)
// ภายในเวลาสั้น ไม่ใช่ทำงานจนจบ
#[test]
fn time_limit_stops_work_inside_lambdas() {
    let formula =
        "range(300).range_to_array().map(x => range(100000).range_to_array().sum()).sum()";
    let ast = parse(&tokenize(formula).unwrap()).unwrap();
    let config = EngineConfig {
        max_time_ms: Some(20),
        ..EngineConfig::default()
    };
    let mut registry = FunctionRegistry::new();
    builtins::register_all(&mut registry);
    let started = Instant::now();
    let result = evaluate_with_config(&ast, &Context::new(), &registry, &config);
    let error = result.expect_err("must time out");
    assert_eq!(error.code, "E304", "{error}");
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "{:?}",
        started.elapsed()
    );
}
