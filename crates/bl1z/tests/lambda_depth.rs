//! contract: เพดานความลึก (`max_depth`) ต้องใช้กับ lambda ที่ builtin เรียกด้วย
//! ไม่ใช่เริ่มนับใหม่ที่ศูนย์ทุกครั้งที่เข้า map

use bl1z::config::EngineConfig;
use bl1z::eval::evaluate_with_config;
use bl1z::{Context, FunctionRegistry, builtins, parse, tokenize};

// ฟังก์ชันที่เรียกตัวเองผ่าน map ไม่รู้จบ: ต้องได้ error ความลึกเกิน (E303)
// ไม่ใช่วนจน stack ล้นแล้วโปรแกรมตาย
#[test]
fn recursion_through_map_hits_the_depth_limit() {
    let formula = "fn f(n) = [n].map(x => f(x + 1)).sum(); f(0)";
    let ast = parse(&tokenize(formula).unwrap()).unwrap();
    let mut registry = FunctionRegistry::new();
    builtins::register_all(&mut registry);
    let config = EngineConfig {
        max_time_ms: None,
        ..EngineConfig::default()
    };
    let error = evaluate_with_config(&ast, &Context::new(), &registry, &config)
        .expect_err("must stop at the depth limit");
    assert_eq!(error.code, "E303", "{error}");
}
