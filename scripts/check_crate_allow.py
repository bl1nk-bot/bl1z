#!/usr/bin/env python3
"""ตรวจ #![allow(...)] ระดับ crate ในไฟล์ .rs (clippy::allow_attributes มองไม่เห็นแบบ inner)."""
import os
import re
import sys

def blank_comments_and_strings(src):
    """แทนคอมเมนต์/สตริง/อักขระด้วยช่องว่าง (คงบรรทัดใหม่) เพื่อไม่ให้ข้อความข้างในถูกนับเป็นโค้ด"""
    out, i, n = [], 0, len(src)
    def blank(a, b):
        out.append("".join(c if c == "\n" else " " for c in src[a:b]))
    while i < n:
        if src.startswith("//", i):
            j = src.find("\n", i)
            j = n if j < 0 else j
            blank(i, j); i = j
        elif src.startswith("/*", i):
            depth, j = 1, i + 2
            while j < n and depth:
                if src.startswith("/*", j): depth += 1; j += 2
                elif src.startswith("*/", j): depth -= 1; j += 2
                else: j += 1
            blank(i, j); i = j
        elif (m := re.compile(r'b?r(#*)"').match(src, i)):
            end = src.find('"' + m.group(1), m.end())
            j = n if end < 0 else end + 1 + len(m.group(1))
            blank(i, j); i = j
        elif src[i] == '"' or src.startswith('b"', i):
            j = i + (2 if src[i] == "b" else 1)
            while j < n and src[j] != '"':
                j += 2 if src[j] == "\\" else 1
            j = min(j + 1, n)
            blank(i, j); i = j
        elif (m := re.compile(r"b?'(?:\\.[^']*|[^\\'])'").match(src, i)):
            blank(i, m.end()); i = m.end()
        else:
            out.append(src[i]); i += 1
    return "".join(out)

def is_allow(attr):
    """allow(...) โดยตรง หรือเป็นรายการชั้นบนสุดใน cfg_attr (ไม่นับ token ที่ซ้อนในค่าอื่น)"""
    if re.match(r"\s*allow\s*\(", attr):
        return True
    m = re.match(r"\s*cfg_attr\s*\(", attr)
    if not m:
        return False
    parts, depth, start = [], 0, m.end()
    for i in range(m.end(), len(attr)):
        c = attr[i]
        if c in "([{":
            depth += 1
        elif c in ")]}" and depth:
            depth -= 1
        elif c in ",)" and not depth:
            parts.append(attr[start:i])
            start = i + 1
    return any(is_allow(p) for p in parts[1:])

def find_crate_allow(src):
    """คืนตำแหน่งของ #![...] ที่มี allow(...) อยู่ข้างใน"""
    code = blank_comments_and_strings(src)
    hits = []
    for m in re.finditer(r"#\s*!\s*\[", code):
        depth, j = 1, m.end()
        while j < len(code) and depth:
            depth += {"[": 1, "]": -1}.get(code[j], 0)
            j += 1
        if is_allow(code[m.end():j - 1]):
            hits.append(code.count("\n", 0, m.start()) + 1)
    return hits

def scan(roots):
    found = []
    for root in roots:
        for d, _, files in os.walk(root):
            for f in files:
                if f.endswith(".rs"):
                    path = os.path.join(d, f)
                    with open(path, encoding="utf-8") as fh:
                        found += [f"{path}:{ln}" for ln in find_crate_allow(fh.read())]
    return found

CASES = [
    ("#![cfg_attr(test, doc = stringify!(a, allow(dead_code)))]\n", False),
    ("#![cfg_attr(test, cfg_attr(unix, allow(dead_code)))]\n", True),
    ("#![cfg_attr(any(test, unix), allow(dead_code))]\n", True),
    ("#![allow(dead_code)]\n", True),
    ("#!\n[\n  allow\n  (dead_code)]\n", True),
    ("#![/* ] */ allow(dead_code)]\n", True),
    ("#![cfg_attr(test, allow(dead_code))]\n", True),
    ('#![expect(dead_code, reason = "do not allow(x)")]\n', False),
    ("#![expect(dead_code, reason = \"ok\")] // allow(y)\n", False),
    ("// #![allow(dead_code)]\n", False),
    ("#![doc = stringify!(allow(dead_code))]\n", False),
]

def self_test():
    bad = [(s, w) for s, w in CASES if bool(find_crate_allow(s)) != w]
    for s, w in bad:
        print(f"ผิด: คาดว่า {'จับ' if w else 'ไม่จับ'}: {s!r}", file=sys.stderr)
    return 1 if bad else 0

if __name__ == "__main__":
    if self_test():
        sys.exit(1)
    hits = scan(sys.argv[1:])
    for h in hits:
        print(h)
    sys.exit(1 if hits else 0)
