# syntax=docker/dockerfile:1

FROM rust:1-slim-bookworm AS builder

WORKDIR /src

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates

RUN cargo build --release --locked -p ostat-app

FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd -r -u 10001 -s /usr/sbin/nologin ostatmenus

COPY --from=builder /src/target/release/ostatmenus /usr/local/bin/ostatmenus

USER ostatmenus

ENTRYPOINT ["ostatmenus", "mcp", "--redact", "--read-only"]
