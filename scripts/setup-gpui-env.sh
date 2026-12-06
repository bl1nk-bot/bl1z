#!/usr/bin/env bash
# ติดตั้ง/ตรวจ system deps ที่ GPUI (gpui-kit / gpui-pre) ต้องใช้
# ใช้: scripts/setup-gpui-env.sh [--check|--install]
#   --check   ตรวจอย่างเดียว (ไม่ต้อง root)
#   --install ติดตั้ง (ใช้ sudo ถ้าไม่ใช่ root)
set -euo pipefail

MODE="${1:---check}"

DEBIAN_PKGS=(
  build-essential pkg-config clang cmake
  libfontconfig1-dev libfreetype6-dev
  libxkbcommon-dev libxkbcommon-x11-dev
  libx11-dev libx11-xcb-dev libxcb1-dev
  libxcb-randr0-dev libxcb-xfixes0-dev libxcb-shape0-dev libxcb-xkb-dev
  libxcb-render0-dev libxcb-shm0-dev libxcb-sync-dev
  libwayland-dev libwayland-protocols libgl1-mesa-dev libegl1-mesa-dev libvulkan-dev
  libasound2-dev libssl-dev
)
FEDORA_PKGS=(
  gcc gcc-c++ make pkgconf-pkg-config clang cmake
  fontconfig-devel freetype-devel
  libxkbcommon-devel libxkbcommon-x11-devel
  libX11-devel libxcb-devel wayland-devel
  mesa-libGL-devel mesa-libEGL-devel vulkan-loader-devel
  alsa-lib-devel openssl-devel
)
ARCH_PKGS=(
  base-devel pkgconf clang cmake
  fontconfig freetype2 libxkbcommon libxkbcommon-x11
  libx11 libxcb wayland mesa vulkan-icd-loader alsa-lib openssl
)

PC_DEPS=(fontconfig freetype2 xkbcommon xkbcommon-x11 x11 wayland-client gl egl)

detect_distro() {
  # shellcheck disable=SC1091
  . /etc/os-release 2>/dev/null || true
  case " ${ID:-} ${ID_LIKE:-} " in
    *debian*|*ubuntu*) echo debian ;;
    *fedora*|*rhel*) echo fedora ;;
    *arch*) echo arch ;;
    *) echo unknown ;;
  esac
}

check_deps() {
  local missing=() pc_missing=() line
  for cmd in cargo rustc pkg-config cc cmake; do
    command -v "$cmd" >/dev/null 2>&1 || missing+=("$cmd")
  done
  if command -v pkg-config >/dev/null 2>&1; then
    for pc in "${PC_DEPS[@]}"; do
      pkg-config --exists "$pc" 2>/dev/null || pc_missing+=("$pc")
    done
  else
    pc_missing=("${PC_DEPS[@]}")
  fi

  if ((${#missing[@]} == 0 && ${#pc_missing[@]} == 0)); then
    echo "✅ system deps ครบ"
    return 0
  fi

  ((${#missing[@]})) && echo "❌ missing commands: ${missing[*]}"
  ((${#pc_missing[@]})) && echo "❌ missing pkg-config: ${pc_missing[*]}"
  return 1
}

install_pkgs() {
  local distro="$1"
  case "$distro" in
    debian)
      SUDO=""
      [[ $EUID -ne 0 ]] && SUDO="sudo"
      $SUDO apt-get update
      $SUDO apt-get install -y --no-install-recommends "${DEBIAN_PKGS[@]}"
      ;;
    fedora)
      SUDO=""
      [[ $EUID -ne 0 ]] && SUDO="sudo"
      $SUDO dnf install -y "${FEDORA_PKGS[@]}"
      ;;
    arch)
      SUDO=""
      [[ $EUID -ne 0 ]] && SUDO="sudo"
      $SUDO pacman -S --needed --noconfirm "${ARCH_PKGS[@]}"
      ;;
    *)
      echo "❌ distro ไม่รู้จัก — ติดตั้งเอง: fontconfig, freetype, xkbcommon(-x11), x11, wayland, mesa/EGL, vulkan"
      exit 2
      ;;
  esac
}

main() {
  local distro
  distro="$(detect_distro)"

  case "$MODE" in
    --check)
      check_deps
      ;;
    --install)
      echo "distro: $distro"
      if command -v cargo >/dev/null 2>&1; then :; else
        echo "❌ ไม่มี cargo — ติดตั้ง rustup ก่อน: https://rustup.rs"
        exit 2
      fi
      install_pkgs "$distro"
      check_deps
      ;;
    *)
      echo "usage: $0 [--check|--install]"
      exit 2
      ;;
  esac
}

main
