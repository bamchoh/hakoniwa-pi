# Pi 側 (Raspberry Pi OS / Debian 13) とライブラリの版を揃えたビルド環境
FROM docker.io/library/debian:trixie
RUN dpkg --add-architecture arm64 && apt-get update \
 && apt-get install -y --no-install-recommends \
    ca-certificates curl file git build-essential pkg-config \
    gcc-aarch64-linux-gnu g++-aarch64-linux-gnu libc6-dev-arm64-cross \
    libwayland-dev libxkbcommon-dev libwayland-dev:arm64 libxkbcommon-dev:arm64 \
    fonts-morisawa-bizud-gothic fonts-dejavu-core \
 && rm -rf /var/lib/apt/lists/*
ENV RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo PATH=/opt/cargo/bin:$PATH
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
  | sh -s -- -y --profile minimal --default-toolchain 1.100.0 \
      -c rustfmt -c clippy -t aarch64-unknown-linux-gnu
ENV CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc \
    CC_aarch64_unknown_linux_gnu=aarch64-linux-gnu-gcc \
    CXX_aarch64_unknown_linux_gnu=aarch64-linux-gnu-g++ \
    PKG_CONFIG_ALLOW_CROSS=1 \
    PKG_CONFIG_PATH_aarch64_unknown_linux_gnu=/usr/lib/aarch64-linux-gnu/pkgconfig
WORKDIR /work
