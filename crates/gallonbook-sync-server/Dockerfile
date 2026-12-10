# syntax=docker/dockerfile:1
# Build from the repository root:
#   docker build -f crates/gallonbook-sync-server/Dockerfile -t gallonbook-sync .
# Multi-arch images cross-compile on the build machine instead of emulating it.

FROM --platform=$BUILDPLATFORM rust:1-bookworm AS build
ARG TARGETARCH
ARG BUILDARCH
ARG GALLONBOOK_BUILD_NUMBER=0
ARG GALLONBOOK_GIT_SHA=unknown
ARG GALLONBOOK_CHANNEL=release
WORKDIR /src
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target,id=gallonbook-target-${TARGETARCH} \
    set -eux; \
    case "$TARGETARCH" in \
      amd64) T=x86_64-unknown-linux-gnu ;; \
      arm64) T=aarch64-unknown-linux-gnu ;; \
      *) echo "unsupported architecture $TARGETARCH" >&2; exit 1 ;; \
    esac; \
    if [ "$TARGETARCH" != "$BUILDARCH" ]; then \
      apt-get update; \
      case "$TARGETARCH" in \
        amd64) apt-get install -y --no-install-recommends gcc-x86-64-linux-gnu libc6-dev-amd64-cross; \
               export CC_x86_64_unknown_linux_gnu=x86_64-linux-gnu-gcc \
                      CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=x86_64-linux-gnu-gcc ;; \
        arm64) apt-get install -y --no-install-recommends gcc-aarch64-linux-gnu libc6-dev-arm64-cross; \
               export CC_aarch64_unknown_linux_gnu=aarch64-linux-gnu-gcc \
                      CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc ;; \
      esac; \
    fi; \
    rustup target add "$T"; \
    cargo build --release --locked --target "$T" -p gallonbook-sync-server; \
    cp "target/$T/release/gallonbook-sync" /usr/local/bin/gallonbook-sync

FROM debian:bookworm-slim
LABEL org.opencontainers.image.title="gallonbook-sync" \
      org.opencontainers.image.description="Self-hosted sync server for Gallonbook cellar books" \
      org.opencontainers.image.licenses="AGPL-3.0-or-later" \
      org.opencontainers.image.source="https://github.com/lobojoel2003/Gallonbook"
RUN useradd --system --uid 10001 --create-home --home-dir /data gallonbook
COPY --from=build /usr/local/bin/gallonbook-sync /usr/local/bin/gallonbook-sync
USER gallonbook
WORKDIR /data
ENV GALLONBOOK_SYNC_DB=/data/gallonbook-sync.db \
    GALLONBOOK_SYNC_LISTEN=0.0.0.0:8787
VOLUME ["/data"]
EXPOSE 8787
ENTRYPOINT ["gallonbook-sync"]
CMD ["serve"]
