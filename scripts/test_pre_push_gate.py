#!/usr/bin/env python3
"""เทสตัวจับ git push ของ claude-pre-push-gate.sh และการลงทะเบียน hook"""
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile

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
    "bash -c 'echo $(git push)'", "bash -c 'echo `git push`'",
    "bash 2>&1 -c 'git push'", "bash &>/tmp/o -c 'git push'", "env X=1 $SHELL -c 'git push'",
    "bash $(echo -c) 'git push'", "echo a\\ #; git push",
    "fish -c 'git push'", "ash -c 'git push'", "mksh -c 'git push'", "ksh93 -c 'git push'",
    "flock /tmp/l -c 'git push'", "script -c 'git push'", "sg wheel -c 'git push'", "runuser -c 'git push'",
    "$SHELL -c 'git push'", "${SHELL} -c 'git push'", "$(command -v bash) -c 'git push'",
    "bash -c \"echo '$(git push)'\"", "echo \"'`git push`'\"",
    "sudo -E git push", "env -i git push", "nice -n 5 git push", "timeout 60 git push",
    "/usr/bin/env git push", ">log git push", "2>&1 git push", "A=1 git push",
    'echo "$(git push)"', 'echo "`git push`"', "echo `git push`", "a; git push",
]
NOT_PUSH = [
    'echo "git push"', 'git commit -m "git push"', "grep -r 'git push' .",
    "echo git push", "git status", "a; echo git push", "grep -rc 'git push' .",
    "echo $(which bash) -c 'git push'", 'git -c "$cfg" commit -m "git push later"',
    'echo ok # "$(git push)"', "echo ok # `git push`",
    "echo '`git push`'", "echo '$(git push)'", "echo '\"$(git push)\"'",
]
bad = [f"ควรจับ: {c!r}" for c in PUSH if not ns["pushes"](c)]
bad += [f"ไม่ควรจับ: {c!r}" for c in NOT_PUSH if ns["pushes"](c)]

# alias ของ git ที่ชี้ไป push ทั้งแบบตรง ซ้อน และแบบ shell (!)
# ตัด GIT_* ออกก่อน ไม่งั้น GIT_DIR จะพา git config ไปเขียนทับ repo จริง
for key in [k for k in os.environ if k.startswith("GIT_")]:
    del os.environ[key]
with tempfile.TemporaryDirectory() as repo:
    subprocess.run(["git", "init", "-q", repo], check=True)
    for name, value in {"zz-p": "push", "zz-pp": "zz-p -f", "zz-sh": "!git push", "zz-st": "status"}.items():
        subprocess.run(["git", "-C", repo, "config", "alias." + name, value], check=True)
    ns["cwd"] = repo
    bad += [f"ควรจับ alias: {a}" for a in ("zz-p", "zz-pp", "zz-sh") if not ns["pushes"](f"git {a}")]
    if ns["pushes"]("git zz-st"):
        bad.append("ไม่ควรจับ alias: zz-st")

settings = json.loads((root / ".claude/settings.json").read_text(encoding="utf-8"))
hooks = [h for e in settings["hooks"]["PreToolUse"] if e.get("matcher") == "Bash" for h in e["hooks"]]
if not any("claude-pre-push-gate.sh" in h["command"] for h in hooks):
    bad.append("ยังไม่ได้ลงทะเบียน hook ใน .claude/settings.json")

print("\n".join(bad) or f"pre-push gate ok: {len(PUSH) + len(NOT_PUSH) + 4} กรณี")
sys.exit(1 if bad else 0)
