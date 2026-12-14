FROM rust:1.100.1-bookworm AS builder
WORKDIR /build
COPY Cargo.toml Cargo.lock build.rs ./
COPY database database
COPY src src
RUN cargo build --release --locked

FROM debian:bookworm-slim@sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e
WORKDIR /app
COPY --from=builder /build/target/release/aidflow /app/aidflow
USER 10001:10001
ENTRYPOINT ["/app/aidflow"]
