#!/usr/bin/env bash
# Quality gate เดียว: `just verify` และ Buildkite เรียก script นี้
# ใช้ `--no-render` เพื่อข้าม GPUI render probe (host ที่ไม่มี graphics adapter)
# บน Linux ที่ไม่มี /dev/dri และไม่มี DISPLAY/WAYLAND_DISPLAY จะข้าม render probe อัตโนมัติ
# probe exit 2 = renderer ใช้ไม่ได้ (ข้ามได้); exit code อื่นที่ไม่ใช่ 0 = fail
set -euo pipefail
run_render=1
if [ "$(uname -s)" = Linux ] && [ ! -e /dev/dri ] && [ -z "${DISPLAY:-}" ] && [ -z "${WAYLAND_DISPLAY:-}" ]; then
    run_render=0
fi
for arg in "$@"; do
    case "$arg" in
        --no-render) run_render=0 ;;
        *) echo "unknown argument: $arg" >&2; exit 2 ;;
    esac
done

# รันจาก root ของ repo เสมอ ไม่ว่าเรียกจากโฟลเดอร์ไหน (cargo และ path ใน script อ้างจาก root)
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

# GPUI 0.3 (all-features) ใช้ API ที่เสถียรตั้งแต่ Rust 1.100; ต่ำกว่านั้นจะล้มที่
# gpui-macros ด้วย error ที่อ่านไม่ออก จึงหยุดตรงนี้พร้อมบอกวิธีแก้
# ตรวจคอมไพเลอร์ตัวที่ cargo เลือกจริง (RUSTC, CARGO_BUILD_RUSTC, build.rustc ใน config
# หรือ rustc ใน PATH ตามลำดับของ cargo): ให้ cargo metadata เรียก rustc ผ่าน wrapper
# ที่จดชื่อคอมไพเลอร์ไว้ ไม่เดาลำดับเอง (ปิด cache ข้อมูล rustc ให้ cargo เรียกจริงทุกครั้ง)
min_minor=100
probe_dir="$(mktemp -d)"
trap 'rm -rf "$probe_dir"' EXIT
cat > "$probe_dir/wrapper" <<'WRAPPER'
#!/usr/bin/env bash
printf '%s\n' "$1" > "${0%/*}/rustc-path"
exec "$@"
WRAPPER
chmod +x "$probe_dir/wrapper"
RUSTC_WRAPPER="$probe_dir/wrapper" CARGO_CACHE_RUSTC_INFO=0 \
    cargo metadata --format-version 1 >/dev/null
if ! [ -s "$probe_dir/rustc-path" ]; then
    echo "verify.sh หาคอมไพเลอร์ที่ cargo ใช้ไม่ได้ (cargo metadata ไม่ได้เรียก rustc)" >&2
    exit 1
fi
rustc_version="$("$(cat "$probe_dir/rustc-path")" --version)"
minor="$(echo "$rustc_version" | sed -E 's/^rustc 1\.([0-9]+)\..*/\1/')"
if ! [ "$minor" -ge "$min_minor" ] 2>/dev/null; then
    echo "verify.sh ต้องใช้ Rust 1.${min_minor} ขึ้นไป (GPUI 0.3) แต่ cargo ใช้: ${rustc_version}" >&2
    echo "แก้: rustup update stable หรือตั้ง RUSTUP_TOOLCHAIN เป็นเวอร์ชันที่ใหม่กว่า" >&2
    exit 1
fi

cargo fmt --all -- --check
cargo check --workspace --all-features
# vendored GPUI crates ไม่อยู่ใน workspace members (ดู root Cargo.toml)
# จึงถูกตรวจผ่าน dependency path จริงเท่านั้น
cargo test --workspace --all-features
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo clippy --workspace --all-targets -- -D warnings
# clippy::allow_attributes มองไม่เห็น #![allow] ระดับ crate จึงตรวจเอง: ปิดคำเตือนได้เฉพาะ expect พร้อม reason
if ! python3 -I scripts/check_crate_allow.py crates apps; then
    echo "พบ #![allow(...)] ระดับ crate: ใช้ #![expect(..., reason = \"...\")] แทน" >&2
    exit 1
fi
# กัน drift: actions ต้องเป็น SHA, docker ต้องมี digest, toolchain/gpui ต้อง exact
python3 tools/check_pinning.py
python3 -I scripts/test_pre_push_gate.py
if [ "$run_render" = 1 ]; then
    set +e
    cargo run -p base-gpui-thumbnail --features gpui-render --example render_probe
    probe_status=$?
    set -e
    if [ "$probe_status" = 2 ]; then
        echo "ข้าม render probe: ไม่มี renderer/GPU adapter ที่ใช้ได้" >&2
    elif [ "$probe_status" != 0 ]; then
        exit "$probe_status"
    fi
fi
