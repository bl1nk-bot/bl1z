#!/usr/bin/env python3
"""เทสตัวจับ git push ของ claude-pre-push-gate.sh และการลงทะเบียน hook"""
import json
import pathlib
import re
import sys

root = pathlib.Path(__file__).resolve().parent.parent
sh = (root / "scripts/claude-pre-push-gate.sh").read_text(encoding="utf-8")
code = re.search(r"<<'PY'\n(.*?)\nPY\n", sh, re.S).group(1)
ns = {}
# เอาเฉพาะส่วนนิยาม ไม่รันส่วนที่อ่าน stdin
body = code[code.index("TAKES_VALUE"):code.index('\nif pushes(d["tool_input"]')]
exec("import os, re, shlex, subprocess\ncwd = '.'\n" + body, ns)

PUSH = [
    "git push", "git -C x push", "bash -c 'git push'", "bash -lc 'git push'",
    "git \\\npush", "git push \\\n  origin x", "{ git push; }",
    "if false; then :; elif git push; then :; fi", "eval git push", "eval 'git push'",
    "bash -cx 'git push'", "bash -ce 'git push'", "sh -c -x 'git push'",
    "sudo -E git push", "env -i git push", "nice -n 5 git push", "timeout 60 git push",
    "/usr/bin/env git push", ">log git push", "2>&1 git push", "A=1 git push",
    'echo "$(git push)"', 'echo "`git push`"', "echo `git push`", "a; git push",
]
NOT_PUSH = [
    'echo "git push"', 'git commit -m "git push"', "grep -r 'git push' .",
    "echo git push", "git status", "a; echo git push", "grep -rc 'git push' .",
]
bad = [f"ควรจับ: {c!r}" for c in PUSH if not ns["pushes"](c)]
bad += [f"ไม่ควรจับ: {c!r}" for c in NOT_PUSH if ns["pushes"](c)]

settings = json.loads((root / ".claude/settings.json").read_text(encoding="utf-8"))
hooks = [h for e in settings["hooks"]["PreToolUse"] for h in e["hooks"]]
if not any("claude-pre-push-gate.sh" in h["command"] for h in hooks):
    bad.append("ยังไม่ได้ลงทะเบียน hook ใน .claude/settings.json")

print("\n".join(bad) or f"pre-push gate ok: {len(PUSH) + len(NOT_PUSH)} กรณี")
sys.exit(1 if bad else 0)
