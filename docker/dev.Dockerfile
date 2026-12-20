# dev image สำหรับ build/check GPUI (gpui-kit) บน Linux
#
# ทำไมต้องมี: แอปต้องใช้ system lib ของ GPUI (xkbcommon/wayland/GL/fontconfig)
# ซึ่งเครื่อง dev บางเครื่องไม่มี — image นี้มีให้ครบ
#
# ใช้แบบตรวจโค้ด (ไม่ต้อง mount — โค้ดถูก COPY เข้า image แล้ว):
#   docker build -f docker/dev.Dockerfile -t bl1z-dev .
#   docker run --rm bl1z-dev
#
# ใช้แบบแก้โค้ดสด (bind mount ทับโค้ดใน image):
#   docker run --rm -v "$PWD:/work" bl1z-dev
#   docker run --rm -v "$PWD:/work" bl1z-dev cargo test -p mylist-core
#
# ใช้ผ่าน compose (mount + cache registry ให้):
#   docker compose -f docker/compose.dev.yml run --rm dev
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

# สำเนาโค้ดเข้า image: ทำให้ `docker run bl1z-dev` ใช้ได้ทันทีโดยไม่ต้อง mount
# (ถ้า mount -v "$PWD:/work" ทับ สำเนานี้ถูกบัง — เหมาะกับการแก้โค้ดสด)
# COPY ทั้ง workspace เพราะ cargo ต้องเห็น Cargo.toml ของทุก member (รวม crates/doc)
COPY Cargo.toml Cargo.lock ./
COPY apps ./apps
COPY crates ./crates

# guard: /work ว่าง (เช่นลืม mount) ต้องฟ้องเป็นข้อความที่ทำต่อได้ ไม่ใช่ error ดิบของ cargo
COPY docker/entry.sh /usr/local/bin/bl1z-entry
RUN chmod +x /usr/local/bin/bl1z-entry
ENTRYPOINT ["/usr/local/bin/bl1z-entry"]

# ตรวจว่า dependency ฝั่ง GUI คอมไพล์ได้ (ไม่ต้องมี display)
# --locked: Cargo.lock ต้องตรง manifest (กัน dependency ลื่นไถล)
CMD ["cargo", "check", "--locked", "-p", "mylist", "--features", "desktop"]
