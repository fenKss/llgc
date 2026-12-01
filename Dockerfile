FROM rust:1-bookworm

RUN apt-get update && apt-get install -y --no-install-recommends \
        ca-certificates \
        fontconfig \
        fonts-dejavu-core \
        fonts-noto-core \
        gosu \
        libfontconfig1 \
        libvulkan-dev \
        libwayland-dev \
        libx11-dev \
        libxcb1-dev \
        libxcursor-dev \
        libxi-dev \
        libxkbcommon-dev \
        pkg-config \
    && rm -rf /var/lib/apt/lists/* \
    && fc-cache -f

COPY docker/entrypoint.sh /usr/local/bin/llgc-entrypoint
RUN chmod +x /usr/local/bin/llgc-entrypoint

ENV CARGO_HOME=/cargo \
    CARGO_TARGET_DIR=/app/target \
    HOME=/app \
    XDG_DATA_HOME=/app/.local/share \
    XDG_CACHE_HOME=/app/.cache

WORKDIR /app
ENTRYPOINT ["/usr/local/bin/llgc-entrypoint"]
CMD ["cargo", "run"]
