#!/usr/bin/env bash
# runner ของ gate บน Buildkite — ทำงานเดียวที่ CI อื่นไม่มี: "สรุปสาเหตุที่พัง"
# อ่านง่ายในหน้า build (annotation) แทนการไล่อ่าน log ยาว ๆ
#
# ใช้: .buildkite/verify.sh
set -uo pipefail

LOG="verify.log"
ANNOTATE_CTX="gate"

echo "--- :rust: scripts/verify.sh --no-render"
set +e
./scripts/verify.sh --no-render 2>&1 | tee "$LOG"
status=${PIPESTATUS[0]}
set -e

# เก็บเฉพาะบรรทัดที่ "บอกสาเหตุ" — ไม่ต้องอ่านทั้ง log
extract() {
    grep -nE '^(error(\[|:)|warning: unused|test result: FAILED|failures:)|panicked at|^  --> |^failures:$|assertion' "$LOG" \
        | head -40 || true
}

if [ "$status" -eq 0 ]; then
    {
        echo "### :white_check_mark: gate ผ่าน"
        echo
        echo '```'
        grep -E 'test result:' "$LOG" | tail -5 || true
        echo '```'
    } > annotate.md
    buildkite-agent annotate --style success --context "$ANNOTATE_CTX" < annotate.md || true
    exit 0
fi

{
    echo "### :x: gate ไม่ผ่าน (exit $status)"
    echo
    echo "สาเหตุที่น่าจะเป็น (ตัดจาก log แบบตรงบรรทัด):"
    echo
    echo '```diff'
    extract
    echo '```'
    echo
    echo "log เต็ม: artifact \`$LOG\` • รันซ้ำในเครื่อง: \`./scripts/verify.sh --no-render\`"
} > annotate.md

buildkite-agent annotate --style error --context "$ANNOTATE_CTX" < annotate.md || true
exit "$status"
