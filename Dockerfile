FROM node:24-bookworm-slim AS web
WORKDIR /build/web
COPY web/package*.json ./
RUN npm ci
COPY web/ ./
RUN npm run build

FROM rust:1.100-bookworm AS rust
RUN apt-get update && apt-get install -y --no-install-recommends cmake clang && rm -rf /var/lib/apt/lists/*
WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY crates/ ./crates/
COPY --from=web /build/web/dist ./web/dist
RUN cargo build --locked --release -p nodvanta-server -p nodvanta-agent

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl passwd && rm -rf /var/lib/apt/lists/* \
    && groupadd --gid 10001 nodvanta && useradd --uid 10001 --gid 10001 --no-create-home nodvanta \
    && mkdir /data && chown 10001:10001 /data
COPY --from=rust /build/target/release/nodvanta-server /usr/local/bin/nodvanta-server
COPY --from=rust /build/target/release/nodvanta-agent /usr/local/bin/nodvanta-agent
USER 10001:10001
WORKDIR /data
ENV NODVANTA_BIND=0.0.0.0:8080 NODVANTA_SECURE_COOKIE=true DATABASE_URL=sqlite:///data/nodvanta.db?mode=rwc
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=5s --start-period=20s CMD curl --fail --silent http://127.0.0.1:8080/api/health || exit 1
ENTRYPOINT ["nodvanta-server"]
