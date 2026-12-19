#!/usr/bin/env bash
# Claude Code hook (PreToolUse, Bash): ก่อน git push รัน verify.sh ถ้าไม่ผ่านให้บล็อก (exit 2)
# อ่าน payload ไม่ได้ = บล็อก (ปล่อยผ่านเงียบ ๆ คือช่องโหว่); แยกคำสั่งไม่ออก = ถือว่าอาจเป็น push
block() { echo "บล็อก git push: $1" >&2; exit 2; }

# พิมพ์โฟลเดอร์ที่คำสั่งรันอยู่ (cwd จาก payload) เมื่อคำสั่งมี git push; ไม่ใช่ push พิมพ์ว่าง
py=$(cat <<'PY'
import json, os, re, shlex, subprocess, sys

d = json.load(sys.stdin)
cwd = d.get("cwd") or os.environ.get("CLAUDE_PROJECT_DIR") or "."
TAKES_VALUE = {"-C", "-c", "--git-dir", "--work-tree", "--namespace"}
# คำที่ตามด้วยคำสั่งจริงได้: git ตามหลังคำเหล่านี้ยังนับเป็นตำแหน่งคำสั่ง
PREFIX = {"sudo", "env", "command", "time", "nohup", "exec", "xargs", "nice",
          "if", "then", "do", "else", "while", "until", "!"}


def at_command_position(t, i):
    if i == 0:
        return True
    p = t[i - 1]
    return (bool(re.fullmatch(r"[;&|()<>]+", p)) or p in PREFIX
            or bool(re.fullmatch(r"\w+=.*", p)))


def alias_pushes(sub, depth):
    if sub == "push":
        return True
    if depth > 5:
        return False
    v = subprocess.run(["git", "-C", cwd, "config", "--get", "alias." + sub],
                       capture_output=True, text=True).stdout.strip()
    if not v:
        return False
    if v.startswith("!"):
        return pushes(v[1:], depth + 1)
    return alias_pushes(v.split()[0], depth + 1)


def pushes(cmd, depth=0):
    cmd = cmd.replace("\n", " ; ").replace("`", " ; ")
    try:
        lex = shlex.shlex(cmd, posix=True, punctuation_chars=True)
        lex.whitespace_split = True
        t = list(lex)
    except ValueError:  # เครื่องหมายคำพูดไม่ปิด: แยกไม่ออก เลยเดาแบบกันไว้ก่อน
        return bool(re.search(r"\bgit\b.*\bpush\b", cmd, re.S))
    for i, tok in enumerate(t):
        # ข้อความที่ซ้อนคำสั่ง เช่น bash -c 'git push'
        if depth < 5 and re.search(r"\s", tok) and pushes(tok, depth + 1):
            return True
        if os.path.basename(tok) != "git" or not at_command_position(t, i):
            continue
        j = i + 1
        while j < len(t) and t[j].startswith("-"):
            j += 2 if t[j] in TAKES_VALUE else 1
        if j < len(t) and alias_pushes(t[j], depth):
            return True
    return False


if pushes(d["tool_input"]["command"]):
    print(cwd)
PY
)
dir=$(python3 -I -c "$py") || block "อ่านคำสั่งจาก hook ไม่ได้"
[ -n "$dir" ] || exit 0
top=$(git -C "$dir" rev-parse --show-toplevel) || block "หาโฟลเดอร์ repo ของคำสั่งนี้ไม่เจอ"
cd "$top" && scripts/verify.sh --no-render >&2 && exit 0
block "scripts/verify.sh ไม่ผ่าน แก้ให้ผ่านก่อนแล้วค่อย push"
