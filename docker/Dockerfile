FROM node:20-bookworm-slim AS web
WORKDIR /web
COPY web/package.json web/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY web/ .
RUN npm run build

FROM rust:1.100-bookworm AS build
RUN apt-get update && apt-get install -y --no-install-recommends cmake protobuf-compiler && rm -rf /var/lib/apt/lists/*
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY relay relay
COPY consumer consumer
COPY proto proto
COPY benches benches
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,target=/src/target \
    cargo build --release -p relay -p consumer \
 && cp target/release/relay /relay-bin && cp target/release/consumer /consumer-bin

FROM debian:bookworm-slim AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/* \
 && useradd -u 10001 -m app && mkdir /data && chown app /data
USER 10001
ENV DATA_DIR=/data

FROM runtime AS relay
COPY --from=build /relay-bin /usr/local/bin/relay
COPY --from=web /web/dist /srv/web
ENV STATIC_DIR=/srv/web
ENTRYPOINT ["/usr/local/bin/relay"]

FROM runtime AS consumer
COPY --from=build /consumer-bin /usr/local/bin/consumer
ENTRYPOINT ["/usr/local/bin/consumer"]
