#!/usr/bin/env bash
# Claude Code hook (PreToolUse, Bash): ก่อน git push รัน verify.sh ถ้าไม่ผ่านให้บล็อก (exit 2)
# อ่านคำสั่งไม่ได้ = บล็อก (ปล่อยผ่านเงียบ ๆ คือช่องโหว่)
block() { echo "บล็อก git push: $1" >&2; exit 2; }

# พิมพ์โฟลเดอร์ที่คำสั่งรันอยู่ (cwd จาก payload) เมื่อคำสั่งมี git push; ไม่ใช่ push พิมพ์ว่าง
py=$(cat <<'PY'
import json, os, shlex, sys
d = json.load(sys.stdin)
lex = shlex.shlex(d["tool_input"]["command"], posix=True, punctuation_chars=True)
lex.whitespace_split = True
t = list(lex)
takes_value = {"-C", "-c", "--git-dir", "--work-tree", "--namespace"}
for i, tok in enumerate(t):
    if os.path.basename(tok) != "git":
        continue
    j = i + 1
    while j < len(t) and t[j].startswith("-"):
        j += 2 if t[j] in takes_value else 1
    if j < len(t) and t[j] == "push":
        print(d.get("cwd") or os.environ.get("CLAUDE_PROJECT_DIR") or ".")
        break
PY
)
dir=$(python3 -I -c "$py") || block "อ่านคำสั่งจาก hook ไม่ได้"
[ -n "$dir" ] || exit 0
top=$(git -C "$dir" rev-parse --show-toplevel) || block "หาโฟลเดอร์ repo ของคำสั่งนี้ไม่เจอ"
cd "$top" && scripts/verify.sh --no-render >&2 && exit 0
block "scripts/verify.sh ไม่ผ่าน แก้ให้ผ่านก่อนแล้วค่อย push"
