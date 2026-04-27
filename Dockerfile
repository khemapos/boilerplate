# ── Stage 1: Builder ──────────────────────────────────────────────
FROM rust:1.95-slim AS builder

RUN apt-get update && apt-get install -y protobuf-compiler libssl-dev pkg-config && rm -rf /var/lib/apt/lists/*

WORKDIR /app

# Copy manifests first for dependency caching
COPY Cargo.toml Cargo.lock ./
RUN mkdir -p internal/config internal/interceptors internal/modules internal/utils && \
    echo "fn main() {}" > main.rs && \
    touch internal/config/mod.rs internal/interceptors/mod.rs internal/modules/mod.rs internal/utils/mod.rs && \
    mkdir -p proto migrations && \
    cargo build --release 2>/dev/null || true && \
    rm -rf main.rs internal proto migrations

# Copy source and build
COPY proto/ proto/
COPY buf.yaml buf.lock ./
COPY build.rs ./
COPY main.rs ./
COPY internal/ internal/
COPY migrations/ migrations/

# Use BuildKit cache mounts for faster rebuilds
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/usr/local/cargo/git \
    --mount=type=cache,target=/app/target \
    cargo build --release --bin server && \
    cp /app/target/release/server /usr/local/bin/server

# ── Stage 2: Runtime ─────────────────────────────────────────────
FROM debian:bookworm-slim

RUN apt-get update && apt-get install -y ca-certificates curl && rm -rf /var/lib/apt/lists/*

RUN useradd --create-home --shell /bin/bash app
USER app

COPY --from=builder /usr/local/bin/server /usr/local/bin/server

EXPOSE 50050 9090 9091

ENV RUST_LOG=info
ENV ENVIRONMENT=production

CMD ["server"]
