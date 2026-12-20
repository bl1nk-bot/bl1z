# ที่ทำงานสะอาดสำหรับงาน Rust/GPUI — image มี "เครื่องมือ + system lib" เท่านั้น
#
# เป้าหมาย: ย้ายไปเครื่องไหนก็ได้ workspace เดิม ไม่ต้องลง lib พวก
# xkbcommon/wayland/GL/fontconfig ใหม่ และไม่อยากได้ไฟล์แปลกปลอมค้างในเครื่อง
#
# กติกา: โค้ดอยู่ในเครื่องคุณเสมอ (mount เข้า /work) — image ไม่เก็บสำเนาโค้ด
# เพื่อไม่ให้มี "โค้ดสองชุด" ที่อาจไม่ตรงกัน แล้วไม่รู้ว่ากำลังรันชุดไหน
#
# ใช้:
#   docker/run.sh                     # เข้า shell (/work = repo ของคุณ)
#   docker/run.sh cargo test -p mylist-core
#   docker/run.sh cargo check -p mylist --features desktop
# digest = sha256 ของ image (tag เลื่อนได้ แต่ digest ไม่เลื่อน) — อัปเดตผ่าน Renovate
FROM rust:1-bookworm@sha256:ee8a3230f0354f37138a93947f3e75893448215e160623e125340aa2da114b1d

RUN apt-get update && apt-get install -y --no-install-recommends \
    build-essential pkg-config clang cmake git less vim-tiny \
    libfontconfig1-dev libfreetype6-dev \
    libxkbcommon-dev libxkbcommon-x11-dev \
    libx11-dev libx11-xcb-dev libxcb1-dev \
    libxcb-randr0-dev libxcb-xfixes0-dev libxcb-shape0-dev libxcb-xkb-dev \
    libxcb-render0-dev libxcb-shm0-dev libxcb-sync-dev \
    libwayland-dev libgl1-mesa-dev libegl1-mesa-dev libvulkan-dev \
    libasound2-dev libssl-dev \
    # ฟอนต์ชุดเดียวกับ image แอป: เทสต์ถ่ายภาพ/วัดข้อความต้องได้ผลเหมือน production
    fontconfig fonts-inter fonts-noto-core fonts-noto-mono \
    fonts-noto-color-emoji fonts-thai-tlwg \
    && rm -rf /var/lib/apt/lists/*

COPY fonts.conf /etc/fonts/conf.d/99-mylist.conf
RUN fc-cache -f

WORKDIR /work

# cache อยู่ใน volume (ไม่เขียนลง repo): registry + build artifacts
# → เปลี่ยนเครื่อง/ลบ container แล้วไม่ต้องโหลด dependency ใหม่ทั้งหมด
ENV CARGO_HOME=/cargo \
    CARGO_TARGET_DIR=/target

# guard: ถ้าไม่ได้ mount โค้ดมา /work จะว่าง — บอกวิธีแก้เป็นข้อความ ไม่ปล่อยให้
# cargo ฟ้อง "could not find Cargo.toml" ลอย ๆ
COPY entry.sh /usr/local/bin/bl1z-entry
RUN chmod +x /usr/local/bin/bl1z-entry
ENTRYPOINT ["/usr/local/bin/bl1z-entry"]

# ไม่ตั้ง CMD เป็น cargo check: ที่นี่คือ "ที่ทำงาน" ไม่ใช่สคริปต์ตรวจงาน
CMD ["bash"]
