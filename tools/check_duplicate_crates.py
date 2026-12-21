#!/usr/bin/env python3
"""กันไม่ให้ crate ถูกคอมไพล์ซ้ำ (สองเวอร์ชัน หรือเวอร์ชันเดียวแต่ feature/profile ต่างกัน)

อ่าน JSON จาก `cargo ... --message-format=json-diagnostic-rendered-ansi` ทาง stdin
พิมพ์ข้อความของ compiler ออก stderr ตามปกติ และ exit 1 เมื่อพบ crate ที่คอมไพล์ซ้ำ

ใช้: cargo check --workspace --all-targets --all-features \
       --message-format=json-diagnostic-rendered-ansi | python3 tools/check_duplicate_crates.py
"""

from __future__ import annotations

import collections
import json
import sys


def main() -> int:
    units: dict[str, set[tuple]] = collections.defaultdict(set)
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
        version = msg["package_id"].split("#")[-1].rsplit("@", 1)[-1]
        units[target["name"]].add(
            (version, tuple(msg["features"]), profile.get("opt_level"), str(profile.get("debuginfo")))
        )

    dups = {name: sorted(v) for name, v in units.items() if len(v) > 1}
    if not dups:
        print(f"no duplicate crates: {len(units)} crates compiled once each")
        return 0
    print(f"crate ที่คอมไพล์ซ้ำ {len(dups)} ตัว (ใช้ `cargo tree -d -i <crate>` หาที่มา):", file=sys.stderr)
    for name, variants in sorted(dups.items()):
        print(f"  {name}:", file=sys.stderr)
        for version, features, opt, debug in variants:
            print(f"    {version} features={list(features)} opt={opt} debug={debug}", file=sys.stderr)
    return 1


if __name__ == "__main__":
    sys.exit(main())
