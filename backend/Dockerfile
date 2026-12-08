FROM rust:1.99-bookworm AS build
WORKDIR /app

COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release --locked

FROM debian:bookworm-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY --from=build /app/target/release/porfolio-backend /usr/local/bin/portfolio-backend

ENV BIND_ADDR=0.0.0.0:3001
USER 65534:65534
EXPOSE 3001
CMD ["/usr/local/bin/portfolio-backend"]
