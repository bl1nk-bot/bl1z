# dev image สำหรับ build/test GPUI (gpui-kit) บน Linux
# ใช้: docker build -f docker/dev.Dockerfile -t bl1z-dev . && docker run --rm -v "$PWD:/work" bl1z-dev
FROM rust:1-bookworm

RUN apt-get update && apt-get install -y --no-install-recommends \
    build-essential pkg-config clang cmake \
    libfontconfig1-dev libfreetype6-dev \
    libxkbcommon-dev libxkbcommon-x11-dev \
    libx11-dev libx11-xcb-dev libxcb1-dev \
    libxcb-randr0-dev libxcb-xfixes0-dev libxcb-shape0-dev libxcb-xkb-dev \
    libxcb-render0-dev libxcb-shm0-dev libxcb-sync-dev \
    libwayland-dev libgl1-mesa-dev libegl1-mesa-dev libvulkan-dev \
    libasound2-dev libssl-dev \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /work
ENV CARGO_TARGET_DIR=/work/target

# ตรวจว่า dependency ฝั่ง GUI คอมไพล์ได้ (ไม่ต้องมี display)
CMD ["cargo", "check", "-p", "bl1z-app", "--features", "desktop"]
