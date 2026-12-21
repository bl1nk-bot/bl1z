#!/usr/bin/env python3
"""ตรวจว่า check_duplicate_crates.py จับ crate ที่คอมไพล์ซ้ำได้ และไม่จับของที่ไม่ใช่การซ้ำ"""
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def artifact(pkg, name="lib", kind=("lib",), features=(), test=False):
    return json.dumps({
        "reason": "compiler-artifact",
        "package_id": f"registry+https://github.com/rust-lang/crates.io-index#{pkg}",
        "target": {"name": name, "kind": list(kind)},
        "features": list(features),
        "profile": {"opt_level": "0", "debuginfo": 1, "test": test},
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

# lib กับชุดทดสอบของมันเอง, build script และ binary ไม่ใช่การซ้ำ
result = check(
    artifact("bl1z@0.2.16", "bl1z"),
    artifact("bl1z@0.2.16", "bl1z", test=True),
    artifact("bl1z@0.2.16", "build_script_build", kind=("custom-build",)),
    artifact("bl1z@0.2.16", "bl1z", kind=("bin",)),
    json.dumps({"reason": "build-finished", "success": True}),
)
assert result.returncode == 0, result

print("check_duplicate_crates: จับเวอร์ชันซ้ำและ feature ซ้ำ ไม่จับชุดทดสอบ/build script/binary")
