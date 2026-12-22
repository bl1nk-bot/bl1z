#!/usr/bin/env python3
"""กันไม่ให้ crate ถูกคอมไพล์ซ้ำ

cargo ตั้ง hash ในชื่อไฟล์ผลลัพธ์ (`lib<ชื่อ>-<hash>.rlib`) ต่อหน่วยคอมไพล์หนึ่งหน่วย
hash ต่างกันเมื่อเวอร์ชัน แหล่ง feature หรือ profile ต่างกัน (รวมค่าที่ JSON ไม่พิมพ์
เช่น codegen-units, strip, panic) crate เดียวมีหลาย hash = คอมไพล์หลายรอบ

อ่าน JSON จาก cargo ทาง stdin พิมพ์ข้อความของ compiler ออก stderr ตามปกติ
และ exit 1 เมื่อพบ crate ที่คอมไพล์ซ้ำ ต้องเป็นผลจากการบิ้วจริง (build/test --no-run)
ไม่ใช่ `cargo check` เพราะ check บิ้ว proc-macro/build.rs เต็มแต่ check ฝั่งแอป hash จึงต่างเสมอ

ใช้: cargo test --workspace --all-features --no-run \
       --message-format=json-diagnostic-rendered-ansi | python3 tools/check_duplicate_crates.py
"""

from __future__ import annotations

import collections
import json
import re
import sys

# hash 16 ตัวท้ายชื่อไฟล์ lib (rlib/rmeta และ proc-macro .so/.dylib/.dll)
UNIT_HASH = re.compile(r"-([0-9a-f]{16})\.(?:rlib|rmeta|so|dylib|dll|a|lib)$")


def main() -> int:
    units: dict[str, dict[str, str]] = collections.defaultdict(dict)
    for line in sys.stdin:
        try:
            msg = json.loads(line)
        except json.JSONDecodeError:
            sys.stderr.write(line)
            continue
        if msg.get("reason") == "compiler-message":
            sys.stderr.write(msg["message"].get("rendered") or "")
            continue
        if msg.get("reason") != "compiler-artifact":
            continue
        target, profile = msg["target"], msg["profile"]
        # ชุดทดสอบ, build script และ binary เป็นของคนละหน่วยกับ lib อยู่แล้ว ไม่ใช่การซ้ำ
        if profile.get("test") or set(target["kind"]) & {"custom-build", "bin", "test", "bench", "example"}:
            continue
        for filename in msg.get("filenames", []):
            match = UNIT_HASH.search(filename)
            if match:
                units[target["name"]][match.group(1)] = (
                    f'{msg["package_id"]} features={msg["features"]} profile={profile}'
                )

    dups = {name: found for name, found in units.items() if len(found) > 1}
    if not dups:
        print(f"no duplicate crates: {len(units)} crates compiled once each")
        return 0
    print(f"crate ที่คอมไพล์ซ้ำ {len(dups)} ตัว (ใช้ `cargo tree -d -i <crate>` หาที่มา):", file=sys.stderr)
    for name, found in sorted(dups.items()):
        print(f"  {name}:", file=sys.stderr)
        for unit_hash, detail in sorted(found.items()):
            print(f"    {unit_hash} {detail}", file=sys.stderr)
    return 1


if __name__ == "__main__":
    sys.exit(main())
