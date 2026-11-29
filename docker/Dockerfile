# gpui-kit GUI screenshot runner (Linux/x11, headless via Xvfb)
FROM rust:latest

RUN apt-get update && apt-get install -y --no-install-recommends \
    xvfb x11-apps x11-utils imagemagick \
    cmake pkg-config libfontconfig1-dev libfreetype6-dev \
    libx11-dev libxext-dev libxrandr-dev libxi-dev libxkbcommon-dev \
    libxkbcommon-dev libxkbcommon-x11-dev \
    libxcb1-dev libxcb-render0-dev libxcb-shape0-dev \
    libxcb-xfixes0-dev libvulkan-dev mesa-vulkan-drivers \
    fontconfig fonts-dejavu-core \
  && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY . .

# Build GUI once at image-build time so runs are fast
RUN cargo build --release -p clear_gui

ENV DISPLAY=:99 \
    WGPU_BACKEND=gl \
    LIBGL_ALWAYS_SOFTWARE=1

CMD ["sh", "docker/capture.sh"]
