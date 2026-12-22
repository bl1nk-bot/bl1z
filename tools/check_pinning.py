#!/usr/bin/env python3
"""ตรวจ "ของที่จำเป็นต้องตรึง" — ไม่ได้บังคับตรึงทุกอย่าง

ตรึงเฉพาะที่พังแล้วเจ็บ:
  1. dependency ที่ API ผูกกัน (gpui / gpui-kit / gpui_platform / gpui_renderer_wgpu)
     → ต้องเป็น "=x.y.z" เพราะ minor bump ทำให้แอปพังทั้งตัว
  2. rust-toolchain.toml → ต้องเป็นเลขเวอร์ชัน (เช่น 1.100) ไม่ใช่ "stable"

ไม่บังคับ (แค่บอกเป็นหมายเหตุ): GitHub Actions เป็น tag, docker เป็น tag
— ตั้งใจให้ไหลได้ (ได้ patch/ความปลอดภัย) และไม่ทำให้โค้ดเราพัง
ถ้าอยากแข็งขึ้น (supply-chain hardening) ใช้ --strict

ใช้: python3 tools/check_pinning.py [--strict]
"""

from __future__ import annotations

import pathlib
import re
import sys
import tomllib

ROOT = pathlib.Path(__file__).resolve().parent.parent
API_PINNED = ("gpui-kit", "gpui_platform", "gpui_renderer_wgpu", "gpui")
SHA_REF = re.compile(r"@[0-9a-f]{40}\b")
USES = re.compile(r"uses:\s*([^\s#]+)")
VERSION = re.compile(r"\d+\.\d+(\.\d+)?")


def hard_findings() -> list[str]:
    out: list[str] = []

    for manifest in sorted(ROOT.glob("**/Cargo.toml")):
        if "target" in manifest.parts:
            continue
        data = tomllib.loads(manifest.read_text(encoding="utf-8"))
        deps: dict[str, object] = {}
        for section in ("dependencies", "dev-dependencies", "build-dependencies"):
            deps.update(data.get(section, {}) or {})
        for name, spec in deps.items():
            package, version = name, ""
            if isinstance(spec, dict):
                package = str(spec.get("package", name))
                version = str(spec.get("version", ""))
            elif isinstance(spec, str):
                version = spec
            if package in API_PINNED and version and not version.startswith("="):
                out.append(
                    f'[crate] {manifest.relative_to(ROOT)}: {package} = "{version}" '
                    f'(ต้องเป็น "={version}" — API ผูกกับ gpui)'
                )

    toolchain = ROOT / "rust-toolchain.toml"
    if toolchain.exists():
        channel = tomllib.loads(toolchain.read_text(encoding="utf-8")).get("toolchain", {}).get("channel", "")
        if not VERSION.fullmatch(str(channel)):
            out.append(f'[toolchain] rust-toolchain.toml: channel = "{channel}" (ต้องเป็นเลข เช่น 1.100)')
    return out


def soft_findings() -> list[str]:
    out: list[str] = []
    for wf in sorted((ROOT / ".github/workflows").glob("*.yml")):
        for ref in USES.findall(wf.read_text(encoding="utf-8")):
            if ref.startswith("./") or SHA_REF.search(ref):
                continue
            out.append(f"[actions] {wf.name}: {ref} (เป็น tag — ตั้งใจให้ไหลได้)")
    for dockerfile in sorted((ROOT / "docker").glob("*Dockerfile")):
        text = dockerfile.read_text(encoding="utf-8")
        for image in re.findall(r"^\s*FROM\s+(\S+)", text, re.MULTILINE):
            if image.startswith("$") or "@sha256:" in image:
                continue
            out.append(f"[docker] {dockerfile.name}: {image} (เป็น tag — ได้ patch ของ base)")
    return out


def main() -> int:
    strict = "--strict" in sys.argv
    hard, soft = hard_findings(), soft_findings()
    if strict:
        hard += soft
    elif soft:
        print(
            f"หมายเหตุ: {len(soft)} รายการเป็น tag (ไม่ตรึง — ตั้งใจ) · ใช้ --strict เพื่อบังคับ",
            file=sys.stderr,
        )
    if hard:
        print("ต้องแก้ (ของที่จำเป็นต้องตรึง):", file=sys.stderr)
        for line in hard:
            print("  " + line, file=sys.stderr)
        return 1
    print("pinning ok: gpui=exact, toolchain=เลขเวอร์ชัน (ที่เหลือปล่อยไหลตามตั้งใจ)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
