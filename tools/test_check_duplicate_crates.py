#!/usr/bin/env python3
"""ตรวจว่า check_duplicate_crates.py จับ crate ที่คอมไพล์ซ้ำได้ และไม่จับของที่ไม่ใช่การซ้ำ"""
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def artifact(pkg, name="lib", kind=("lib",), features=(), test=False, opt="0",
             source="registry+https://github.com/rust-lang/crates.io-index", unit=None):
    # cargo ตั้ง hash ในชื่อไฟล์ต่อหน่วยคอมไพล์ (สุ่มจากค่าที่ต่างกัน ถ้าไม่ระบุ unit)
    unit = unit or f"{abs(hash((pkg, name, tuple(kind), tuple(features), test, opt, source))):016x}"[:16]
    return json.dumps({
        "reason": "compiler-artifact",
        "package_id": f"{source}#{pkg}",
        "target": {"name": name, "kind": list(kind)},
        "features": list(features),
        "profile": {"opt_level": opt, "debuginfo": 1, "debug_assertions": True,
                    "overflow_checks": True, "test": test},
        "filenames": [f"/t/deps/lib{name}-{unit}.rlib", f"/t/deps/lib{name}-{unit}.rmeta"],
    })


def check(*lines):
    return subprocess.run(
        [sys.executable, str(ROOT / "tools" / "check_duplicate_crates.py")],
        input="\n".join(lines) + "\n",
        text=True,
        capture_output=True,
    )


# crate เดียวสองเวอร์ชัน = ซ้ำ
result = check(artifact("syn@1.0.109", "syn"), artifact("syn@2.0.100", "syn"))
assert result.returncode != 0, result
assert "syn" in result.stderr and "1.0.109" in result.stderr and "2.0.100" in result.stderr

# เวอร์ชันเดียวแต่ feature ต่างกัน = คอมไพล์สองรอบ = ซ้ำ
result = check(artifact("serde@1.0.228", "serde"), artifact("serde@1.0.228", "serde", features=["derive"]))
assert result.returncode != 0, result
assert "serde" in result.stderr

# เวอร์ชันและ feature เดียวกัน แต่ profile ต่าง (opt level) = คอมไพล์สองรอบ = ซ้ำ
result = check(artifact("syn@2.0.119", "syn"), artifact("syn@2.0.119", "syn", opt="3"))
assert result.returncode != 0, result
assert "syn" in result.stderr

# ชื่อและเวอร์ชันเดียวกัน แต่มาจากคนละแหล่ง (registry กับ git) = ซ้ำ
result = check(
    artifact("gpui@0.3.0", "gpui"),
    artifact("gpui@0.3.0", "gpui", source="git+https://github.com/zed-industries/zed"),
)
assert result.returncode != 0, result
assert "git+https://github.com/zed-industries/zed" in result.stderr

# ทุกค่าที่ cargo พิมพ์ตรงกัน แต่ hash ของไฟล์ต่างกัน (เช่น codegen-units, strip, panic ต่าง) = ซ้ำ
result = check(
    artifact("regex@1.13.2", "regex", unit="b938dc728640c67e"),
    artifact("regex@1.13.2", "regex", unit="9efd9c98d2c5eed3"),
)
assert result.returncode != 0, result
assert "b938dc728640c67e" in result.stderr and "9efd9c98d2c5eed3" in result.stderr

# ไฟล์ .rlib กับ .rmeta ของหน่วยเดียวกัน (hash เดียวกัน) ส่งมาซ้ำ = ไม่ซ้ำ
result = check(
    artifact("regex@1.13.2", "regex", unit="b938dc728640c67e"),
    artifact("regex@1.13.2", "regex", unit="b938dc728640c67e"),
)
assert result.returncode == 0, result

# lib กับชุดทดสอบของมันเอง, build script และ binary ไม่ใช่การซ้ำ
result = check(
    artifact("bl1z@0.2.16", "bl1z"),
    artifact("bl1z@0.2.16", "bl1z", test=True),
    artifact("bl1z@0.2.16", "build_script_build", kind=("custom-build",)),
    artifact("bl1z@0.2.16", "bl1z", kind=("bin",)),
    json.dumps({"reason": "build-finished", "success": True}),
)
assert result.returncode == 0, result

print("check_duplicate_crates: จับหน่วยคอมไพล์ที่ hash ต่าง (เวอร์ชัน/feature/profile/แหล่ง) ไม่จับชุดทดสอบ/build script/binary")
