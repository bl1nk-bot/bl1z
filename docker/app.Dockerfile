# image "แอป" สำหรับเอาไปรัน/ทดสอบในเครื่องปลายทาง (รวมเครื่องปิดที่ไม่มีเน็ต)
#
# ต่างจาก docker/dev.Dockerfile (ที่ทำงาน = มีเครื่องมือ ไม่มีโค้ด/ไม่มีแอป):
# image นี้มี **ตัวแอปที่ build แล้ว** + ไลบรารีที่ต้องใช้ + Xvfb/lavapipe/ฟอนต์
# → ยกไปเครื่องไหนก็รันได้ ไม่ต้องมี source ไม่ต้อง build ซ้ำ ไม่ต้องต่อเน็ต
#
# build:  docker/pack.sh            (ได้ dist/mylist-<version>-linux-amd64.tar + .sha256)
# ย้าย:   docker load -i dist/mylist-<version>-linux-amd64.tar
# รัน:    docker run --rm -it mylist:<version>
# ถ่ายภาพแบบไม่มีจอ: docker run --rm -v "$PWD/out:/out" mylist:<version> --headless-shot /out/shot.png
ARG RUST_IMAGE=rust:1-bookworm@sha256:ee8a3230f0354f37138a93947f3e75893448215e160623e125340aa2da114b1d
FROM ${RUST_IMAGE} AS build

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

WORKDIR /src
# COPY เฉพาะตอน build — final image ด้านล่างไม่มี source เลย (มีแต่ binary)
COPY Cargo.toml Cargo.lock ./
COPY apps ./apps
COPY crates ./crates
RUN cargo build --release --locked -p mylist --features desktop \
    && strip target/release/mylist

FROM debian:bookworm-slim@sha256:8fc23199a66929a35c183c2592c022cd5a99f07fd512fc0e1b9cee4b7329fe2c AS runtime

RUN apt-get update && apt-get install -y --no-install-recommends \
    # ไลบรารีที่ GPUI ต้องใช้ตอนรัน
    libxkbcommon0 libxkbcommon-x11-0 libwayland-client0 libx11-6 libxcursor1 \
    libxrandr2 libxi6 libfontconfig1 libfreetype6 libgl1 libegl1 libvulkan1 \
    libasound2 libssl3 ca-certificates \
    # ให้รัน/ถ่ายภาพได้ในเครื่องที่ไม่มีจอและไม่มี GPU จริง
    mesa-vulkan-drivers xvfb x11-apps netpbm \
    # ฟอนต์: ไม่มีฟอนต์ = editor ใช้ไม่ได้จริง (ไทยเป็นกล่อง, emoji เป็นสี่เหลี่ยม)
    fontconfig fonts-inter fonts-noto-core fonts-noto-mono \
    fonts-noto-color-emoji fonts-thai-tlwg \
    tini \
    && rm -rf /var/lib/apt/lists/*

# ปักว่าชื่อ generic family หมายถึงฟอนต์ชุดไหน (เหมือนกันทุกเครื่องที่รัน image นี้)
COPY docker/fonts.conf /etc/fonts/conf.d/99-mylist.conf
RUN fc-cache -f

COPY --from=build /src/target/release/mylist /usr/local/bin/mylist
COPY docker/app-entry.sh /usr/local/bin/mylist-entry
RUN chmod +x /usr/local/bin/mylist-entry

# config/vault ของผู้ใช้ mount เข้ามา (ไม่เก็บสถานะไว้ใน image)
ENV XDG_CONFIG_HOME=/config
WORKDIR /vault
ENTRYPOINT ["/usr/bin/tini", "--", "/usr/local/bin/mylist-entry"]
