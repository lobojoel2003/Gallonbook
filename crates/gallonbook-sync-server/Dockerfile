# syntax=docker/dockerfile:1
# Build from the repository root:
#   docker build -f crates/gallonbook-sync-server/Dockerfile -t gallonbook-sync .

FROM rust:1-bookworm AS build
WORKDIR /src
COPY . .
ARG GALLONBOOK_BUILD_NUMBER=0
ARG GALLONBOOK_GIT_SHA=unknown
ARG GALLONBOOK_CHANNEL=release
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p gallonbook-sync-server \
 && cp target/release/gallonbook-sync /usr/local/bin/gallonbook-sync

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
