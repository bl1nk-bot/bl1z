#!/usr/bin/env python3
"""ตรวจว่า "ของที่ต้องตรึง" ยังตรึงอยู่ — กัน drift ที่ไม่มีใครเห็น

ตรวจ 4 อย่าง:
  1. GitHub Actions ทุกตัวใน .github/workflows ต้องอ้างด้วย commit SHA (40 hex) ไม่ใช่ tag/branch
  2. Docker base image ต้องมี @sha256: (tag เดียวเลื่อนได้)
  3. rust-toolchain.toml ต้องเป็นเลขเวอร์ชันจริง ไม่ใช่ "stable"/"nightly"
  4. dependency ที่ API ผูกกัน (gpui/gpui-kit/gpui_platform/gpui_renderer_wgpu) ต้องใช้ "=x.y.z"

ใช้: python3 tools/check_pinning.py        (exit 1 = มีของลอย)
รันใน CI ได้ (ไม่ต้องมี network)
"""

from __future__ import annotations

import pathlib
import re
import sys
import tomllib

ROOT = pathlib.Path(__file__).resolve().parent.parent
PINNED_CRATES = ("gpui-kit", "gpui_platform", "gpui_renderer_wgpu", "gpui")
SHA_REF = re.compile(r"@[0-9a-f]{40}\b")
USES = re.compile(r"uses:\s*([^\s#]+)")
DOCKER_FROM = re.compile(r"^\s*(?:FROM|ARG\s+\w+=)\s*(\S+)", re.MULTILINE)


def problem(kind: str, where: str, detail: str) -> str:
    return f"[{kind}] {where}: {detail}"


def check_actions() -> list[str]:
    out: list[str] = []
    for wf in sorted((ROOT / ".github/workflows").glob("*.yml")):
        for ref in USES.findall(wf.read_text(encoding="utf-8")):
            if ref.startswith("./"):
                continue
            if not SHA_REF.search(ref):
                out.append(problem("actions", wf.name, f"{ref} (ต้องเป็น @<40-hex-sha>)"))
    return out


def check_docker() -> list[str]:
    out: list[str] = []
    for dockerfile in sorted((ROOT / "docker").glob("*Dockerfile")):
        text = dockerfile.read_text(encoding="utf-8")
        for image in DOCKER_FROM.findall(text):
            if image.startswith("$"):  # ARG ที่ประกาศไว้เอง (ตรวจที่ค่าจริงด้านล่าง)
                continue
            if "@sha256:" not in image:
                out.append(problem("docker", dockerfile.name, f"{image} (ต้องมี @sha256:...)"))
        # ARG RUST_IMAGE=... ต้องมี digest ด้วย
        for arg in re.findall(r"^ARG\s+\w+=(\S+)", text, re.MULTILINE):
            if "@sha256:" not in arg:
                out.append(problem("docker", dockerfile.name, f"ARG image {arg} (ต้องมี @sha256:...)"))
    return out


def check_toolchain() -> list[str]:
    path = ROOT / "rust-toolchain.toml"
    if not path.exists():
        return []
    channel = tomllib.loads(path.read_text(encoding="utf-8")).get("toolchain", {}).get("channel", "")
    if not re.fullmatch(r"\d+\.\d+(\.\d+)?", channel):
        return [problem("toolchain", path.name, f'channel = "{channel}" (ต้องเป็นเลขเวอร์ชัน เช่น 1.100.1)')]
    return []


def check_crates() -> list[str]:
    out: list[str] = []
    for manifest in sorted(ROOT.glob("**/Cargo.toml")):
        if "target" in manifest.parts:
            continue
        data = tomllib.loads(manifest.read_text(encoding="utf-8"))
        deps: dict[str, object] = {}
        for section in ("dependencies", "dev-dependencies", "build-dependencies"):
            deps.update(data.get(section, {}) or {})
        for name, spec in deps.items():
            package = name
            version = ""
            if isinstance(spec, dict):
                package = spec.get("package", name)
                version = str(spec.get("version", ""))
            elif isinstance(spec, str):
                version = spec
            if package in PINNED_CRATES and version and not version.startswith("="):
                out.append(
                    problem(
                        "crate",
                        str(manifest.relative_to(ROOT)),
                        f'{package} version = "{version}" (ต้องเป็น "={version}" เพื่อตรึง API)',
                    )
                )
    return out


def main() -> int:
    findings = check_actions() + check_docker() + check_toolchain() + check_crates()
    if findings:
        print("พบของที่ยังลอย (จะเปลี่ยนเองโดยไม่รู้ตัว):", file=sys.stderr)
        for line in findings:
            print("  " + line, file=sys.stderr)
        return 1
    print("pinning ok: actions=sha, docker=digest, toolchain=exact, gpui=exact")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
