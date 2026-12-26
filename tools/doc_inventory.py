#!/usr/bin/env python3
"""สรุปเอกสาร/คอมเมนต์ก่อนล้าง: summary.md สั้น ๆ สำหรับคน + inventory.json สำหรับ AI.

ใช้:
  python3 tools/doc_inventory.py                 # เขียน dist/inventory.{json,md}
  python3 tools/doc_inventory.py --out DIR
  python3 tools/doc_inventory.py --check docs/CI.md docs/PINNING.md   # ปลอดภัยที่จะลบไหม
"""

from __future__ import annotations

import argparse
import collections
import hashlib
import json
import pathlib
import re
import subprocess

ROOT = pathlib.Path(__file__).resolve().parent.parent
SKIP_DIRS = {"target", "node_modules", ".git", "dist"}
MD_EXT = {".md", ".markdown"}
CODE_EXT = {".rs", ".sh", ".ps1", ".py", ".yml", ".yaml", ".toml", ".json", ".conf"}
HEAD = re.compile(r"^(#{1,6})\s+(.*)$")
COMMENT = re.compile(r"^(//|#|/\*|\*)")


def tracked_files() -> list[pathlib.Path]:
    out = subprocess.run(["git", "ls-files"], cwd=ROOT, capture_output=True, text=True, check=True).stdout
    files = []
    for line in out.splitlines():
        if not line:
            continue
        path = ROOT / line
        if any(part in SKIP_DIRS for part in path.parts):
            continue
        files.append(path)
    return files


def normalized(text: str) -> list[str]:
    return [re.sub(r"\s+", " ", line).strip() for line in text.splitlines() if line.strip()]


def md_facts(text: str) -> dict:
    heads = []
    for line in text.splitlines():
        m = HEAD.match(line)
        if m:
            heads.append((len(m.group(1)), m.group(2).strip()))
    body = "\n".join(sorted(normalized(text)))
    return {
        "lines": len(text.splitlines()),
        "chars": len(text),
        "h2": [title for level, title in heads if level <= 2][:10],
        "headings": len(heads),
        "fingerprint": hashlib.sha1(body.encode()).hexdigest()[:12],
        "line_set": set(normalized(text)),
    }


def comment_blocks(text: str, min_lines: int = 5) -> list[dict]:
    blocks, run = [], []
    for number, line in enumerate(text.splitlines(), 1):
        stripped = line.strip()
        is_doc = stripped.startswith(("///", "//!", "/*!", "* "))
        is_comment = bool(COMMENT.match(stripped)) and not stripped.startswith(("#!", "#[", "#include"))
        if is_comment:
            run.append((number, stripped, is_doc))
        else:
            if len(run) >= min_lines:
                blocks.append(
                    {
                        "start": run[0][0],
                        "lines": len(run),
                        "doc": sum(1 for _, _, doc in run if doc) * 2 >= len(run),
                        "excerpt": run[0][1][:90],
                    }
                )
            run = []
    if len(run) >= min_lines:
        blocks.append(
            {
                "start": run[0][0],
                "lines": len(run),
                "doc": sum(1 for _, _, doc in run if doc) * 2 >= len(run),
                "excerpt": run[0][1][:90],
            }
        )
    return blocks


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", default="dist")
    parser.add_argument("--check", nargs="*", default=None, help="ไฟล์ที่คิดจะลบ — ตรวจว่ามีใครอ้างถึง")
    args = parser.parse_args()

    files = tracked_files()
    texts = {}
    for path in files:
        try:
            texts[path] = path.read_text(encoding="utf-8", errors="ignore")
        except OSError:
            continue

    def inbound(target: pathlib.Path) -> list[str]:
        needle_path = str(target.relative_to(ROOT))
        needle_name = target.name
        hits = []
        for other, text in texts.items():
            if other == target:
                continue
            if needle_path in text or (len(needle_name) > 8 and needle_name in text):
                hits.append(str(other.relative_to(ROOT)))
        return hits

    # --check: มีใครอ้างถึงไหม
    if args.check is not None:
        report = []
        for raw in args.check:
            target = (ROOT / raw).resolve()
            if not target.exists():
                report.append({"path": raw, "exists": False, "refs": []})
                continue
            refs = inbound(target)
            report.append({"path": raw, "exists": True, "refs": refs, "safe": not refs})
        print(json.dumps(report, ensure_ascii=False, indent=2))
        return 0 if all(item.get("safe", False) for item in report) else 1

    docs, comments = {}, {}
    for path, text in texts.items():
        rel = str(path.relative_to(ROOT))
        if path.suffix.lower() in MD_EXT:
            facts = md_facts(text)
            facts["refs"] = inbound(path)
            docs[rel] = facts
        elif path.suffix in CODE_EXT:
            blocks = comment_blocks(text)
            if blocks:
                comments[rel] = blocks

    # หาไฟล์เนื้อหาซ้ำ (fingerprint เดียวกัน) และใกล้เคียง (line set jaccard >= .8)
    by_fp = collections.defaultdict(list)
    for rel, facts in docs.items():
        by_fp[facts["fingerprint"]].append(rel)
    duplicates = [group for group in by_fp.values() if len(group) > 1]

    names = list(docs)
    near = []
    for i, a in enumerate(names):
        for b in names[i + 1 :]:
            sa, sb = docs[a]["line_set"], docs[b]["line_set"]
            if not sa or not sb:
                continue
            j = len(sa & sb) / len(sa | sb)
            if j >= 0.8:
                near.append({"a": a, "b": b, "jaccard": round(j, 2)})

    for rel, facts in docs.items():
        facts.pop("line_set", None)

    inventory = {
        "totals": {
            "docs": len(docs),
            "doc_lines": sum(d["lines"] for d in docs.values()),
            "files_with_long_comments": len(comments),
            "long_comment_blocks": sum(len(b) for b in comments.values()),
        },
        "docs": docs,
        "duplicates": duplicates,
        "near_duplicates": near,
        "long_comments": comments,
    }

    out_dir = ROOT / args.out
    out_dir.mkdir(parents=True, exist_ok=True)
    (out_dir / "inventory.json").write_text(json.dumps(inventory, ensure_ascii=False, indent=1), encoding="utf-8")

    orphans = sorted(rel for rel, facts in docs.items() if not facts["refs"])
    biggest = sorted(docs.items(), key=lambda kv: -kv[1]["lines"])[:10]
    worst_comments = sorted(
        ((rel, block) for rel, blocks in comments.items() for block in blocks if not block["doc"]),
        key=lambda item: -item[1]["lines"],
    )[:12]

    lines = [
        "# สรุปเอกสาร/คอมเมนต์ (สร้างด้วย tools/doc_inventory.py)",
        "",
        f"- เอกสาร: **{inventory['totals']['docs']}** ไฟล์ / {inventory['totals']['doc_lines']} บรรทัด",
        f"- บล็อกคอมเมนต์ยาว (≥5 บรรทัด): **{inventory['totals']['long_comment_blocks']}** บล็อก ใน {inventory['totals']['files_with_long_comments']} ไฟล์",
        f"- ไฟล์ไม่มีใครอ้างถึง: **{len(orphans)}** · เนื้อหาซ้ำ: **{len(duplicates)}** กลุ่ม · ใกล้ซ้ำ: **{len(near)}** คู่",
        "",
        "## เอกสารใหญ่สุด 10",
        "| ไฟล์ | บรรทัด | refs |",
        "|---|---|---|",
    ]
    for rel, facts in biggest:
        lines.append(f"| `{rel}` | {facts['lines']} | {len(facts['refs'])} |")

    if duplicates or near:
        lines += ["", "## ซ้ำ / ใกล้ซ้ำ"]
        for group in duplicates:
            lines.append("- ซ้ำ: " + ", ".join(f"`{g}`" for g in group))
        for pair in near:
            lines.append(f"- ใกล้ซ้ำ ({pair['jaccard']}): `{pair['a']}` ↔ `{pair['b']}`")

    if orphans:
        lines += ["", "## ไม่มีใครอ้างถึง (ตัวเลือกแรกที่จะลบ)"]
        for rel in orphans[:20]:
            lines.append(f"- `{rel}` ({docs[rel]['lines']} บรรทัด)")

    if worst_comments:
        lines += ["", "## คอมเมนต์ยาวที่ไม่ใช่ codedoc (น่าตัด)", "| ไฟล์:บรรทัด | จำนวน | ขึ้นต้นด้วย |", "|---|---|---|"]
        for rel, block in worst_comments:
            excerpt = block["excerpt"].replace("|", "\\|")[:70]
            lines.append(f"| `{rel}:{block['start']}` | {block['lines']} | {excerpt} |")

    lines += ["", "รายละเอียดเต็ม (ให้ AI อ่านต่อ): `dist/inventory.json`"]
    (out_dir / "inventory.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print("\n".join(lines[:14]))
    print(f"\nเขียนแล้ว: {out_dir}/inventory.md, {out_dir}/inventory.json")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
