# Build from repository root: docker build -f apps/core/Dockerfile .
FROM rust:1-slim-bookworm AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY apps/core apps/core
COPY packages packages
RUN cargo build --release -p nex-cli

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/nex /usr/local/bin/nex
ENV NEX_HOME=/data/nex
VOLUME ["/data/nex"]
EXPOSE 47822/udp 47823/tcp 50000/udp
ENTRYPOINT ["/usr/local/bin/nex"]
CMD ["start", "--discovery-port", "47822", "--quic-bind", "0.0.0.0:50000", "--http-bind", "0.0.0.0:47823"]
