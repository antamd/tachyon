# syntax=docker/dockerfile:1

# Build a static binary against musl, so the final image needs nothing beside it.
FROM rust:1-alpine@sha256:b8769b1979dc43609b76fbdedeef1cf9eab05958d18dea18cf8a73e6f50a4ba8 AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked \
    && cp target/release/tachyon /tachyon

FROM scratch
COPY --from=build /tachyon /tachyon
USER 65534:65534
EXPOSE 8789
VOLUME ["/data"]
HEALTHCHECK --interval=30s --timeout=3s --start-period=10s --retries=3 \
    CMD ["/tachyon", "healthcheck"]
ENTRYPOINT ["/tachyon"]
CMD ["serve", "--data", "/data", "--listen", "0.0.0.0:8789"]
