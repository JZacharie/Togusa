FROM rust:1-bookworm AS builder

WORKDIR /app

# Cache dependencies first
COPY Cargo.toml Cargo.lock* ./
RUN mkdir -p src static && \
    echo "fn main() {}" > src/main.rs && \
    echo "" > src/lib.rs && \
    cargo build --release && \
    rm -rf src static

# Build real application with embedded static assets & default harness config
COPY src ./src
COPY static ./static
COPY config ./config
RUN touch src/main.rs src/lib.rs && \
    cargo build --release --bin togusa

FROM debian:bookworm-slim AS runtime

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd -m -u 1000 -s /usr/sbin/nologin appuser

COPY --from=builder /app/target/release/togusa /usr/local/bin/togusa

USER 1000:1000

ENV HOST=0.0.0.0 \
    PORT=8080 \
    LOG_LEVEL=info \
    LOG_FORMAT=json

EXPOSE 8080

ENTRYPOINT ["/usr/local/bin/togusa"]
