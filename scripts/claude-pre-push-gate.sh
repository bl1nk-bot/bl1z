#!/usr/bin/env bash
# Claude Code hook (PreToolUse, Bash): ก่อน git push รัน verify.sh ถ้าไม่ผ่านให้บล็อก (exit 2)
cmd=$(python3 -I -c 'import json,sys; print(json.load(sys.stdin).get("tool_input",{}).get("command",""))')
case "$cmd" in *"git push"*) ;; *) exit 0 ;; esac
cd "${CLAUDE_PROJECT_DIR:-.}" && scripts/verify.sh --no-render >&2 && exit 0
echo "บล็อก git push: scripts/verify.sh ไม่ผ่าน แก้ให้ผ่านก่อนแล้วค่อย push" >&2
exit 2
