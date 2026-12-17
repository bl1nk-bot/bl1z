#!/usr/bin/env bash
set -euo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
SCRIPT="$ROOT/scripts/clean-build-cache.sh"
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT
TARGET="$TMP/target"
mkdir -p "$TARGET/debug/build/newpkg" \
  "$TARGET/x86_64-unknown-linux-gnu/debug/build/newpkg" \
  "$TARGET/debug/build/oldpkg-0000000000000001/out" \
  "$TARGET/debug/build/oldpkg-0000000000000002/out"

for hash in 0000000000000001 0000000000000002 0000000000000003; do
  mkdir -p "$TARGET/debug/build/newpkg/$hash/run"
done
mkdir -p "$TARGET/debug/build/newpkg/0000000000000003/fingerprint"
mkdir -p "$TARGET/x86_64-unknown-linux-gnu/debug/build/newpkg/0000000000000001/run"
mkdir -p "$TARGET/debug/build/compile-unit/0000000000000001/fingerprint"

output=$(
  "$SCRIPT" --target "$TARGET" --dry-run --keep 1
)
grep -q 'dry-run: จะลบ 3 dir' <<<"$output"
! grep -q 'compile-unit' <<<"$output"
! grep -q '0000000000000003' <<<"$output"

"$SCRIPT" --target "$TARGET" --keep 1 --force >/dev/null
[[ -d "$TARGET/debug/build/newpkg/0000000000000003" ]]
[[ -d "$TARGET/x86_64-unknown-linux-gnu/debug/build/newpkg/0000000000000001" ]]
[[ -d "$TARGET/debug/build/compile-unit/0000000000000001" ]]
[[ -d "$TARGET/debug/build/oldpkg-0000000000000002" ]]
[[ ! -e "$TARGET/debug/build/oldpkg-0000000000000001" ]]
[[ ! -e "$TARGET/debug/build/newpkg/0000000000000001" ]]
[[ ! -e "$TARGET/debug/build/newpkg/0000000000000002" ]]

for value in 08 0008; do
  "$SCRIPT" --target "$TARGET" --dry-run --keep "$value" >/dev/null
done
if "$SCRIPT" --target "$TARGET" --dry-run --keep 18446744073709551616 >/dev/null 2>&1; then
  echo "overflowing --keep was accepted" >&2
  exit 1
fi

outside="$TMP/outside"
mkdir -p "$outside/0000000000000001" "$TARGET/debug/build"
ln -s "$outside" "$TARGET/debug/build/unsafe-pkg"
if "$SCRIPT" --target "$TARGET" --dry-run --keep 0 >/dev/null 2>&1; then
  echo "symlinked package was accepted" >&2
  exit 1
fi
[[ -d "$outside/0000000000000001" ]]

echo 'clean-build-cache tests passed'
