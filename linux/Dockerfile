FROM ubuntu:22.04

ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
    build-essential ca-certificates cmake curl file git libasound2-dev libcurl4-openssl-dev \
    libdbus-1-dev libegl1-mesa-dev libfontconfig1-dev libgl1-mesa-dev libpulse-dev \
    libqt6svg6-dev libsdl2-dev libudev-dev libvulkan-dev libx11-dev libx11-xcb-dev linguist-qt6 \
    libxcb1-dev libxi-dev libxkbcommon-dev libxkbcommon-x11-dev libxrandr-dev ninja-build \
    patchelf pkg-config python3 qt6-base-dev qt6-base-private-dev qt6-l10n-tools qt6-tools-dev qt6-tools-dev-tools \
    unzip wget zip && \
    rm -rf /var/lib/apt/lists/*

RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
ENV PATH=/root/.cargo/bin:$PATH

WORKDIR /work
COPY vendor/duckstation-netplay /work/duckstation
RUN cmake -S /work/duckstation -B /work/duckstation-build -G Ninja \
      -DCMAKE_BUILD_TYPE=Release \
      -DBUILD_NOGUI_FRONTEND=OFF \
      -DBUILD_QT_FRONTEND=ON \
      -DENABLE_DISCORD_PRESENCE=OFF \
      -DENABLE_CHEEVOS=OFF \
      -DUSE_WAYLAND=OFF \
      -DUSE_X11=ON \
      -DUSE_DBUS=ON && \
    cmake --build /work/duckstation-build --target ggpo-x --parallel 1 && \
    cmake --build /work/duckstation-build --target duckstation-qt --parallel

COPY client /work/client
ENV CTR_SERVER_URL=https://ctr-online-netcode.darwin-sva-97.workers.dev
RUN cargo build --release --manifest-path /work/client/Cargo.toml

COPY assets/ctr-60fps /work/game
COPY linux /work/linux
RUN bash /work/linux/package-linux.sh

FROM scratch AS artifact
COPY --from=0 /work/output/CTR-Online-Linux-x86_64.AppImage /
