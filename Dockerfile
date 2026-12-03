FROM rust:1.85-slim AS builder
WORKDIR /app
COPY . .
RUN cargo build --release -p nex-cli

FROM debian:bookworm-slim
COPY --from=builder /app/target/release/nex /usr/local/bin/nex
ENTRYPOINT ["/usr/local/bin/nex"]
CMD ["probe"]
