FROM node:22-slim AS client
WORKDIR /app/client
COPY client/package.json client/package-lock.json ./
RUN npm ci
COPY client/ ./
# The client tests type-check against collision vectors shared with the Rust tests.
COPY crates/game/tests/fixtures /app/crates/game/tests/fixtures
# The commit shown in the menus; .git is not copied, so the deploy passes it in.
ARG FIGHTWORLD_VERSION
RUN npm run build

FROM rust:1.95-slim-trixie AS server
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY .cargo .cargo
COPY crates crates
RUN cargo build --release -p fightworld-server

FROM debian:trixie-slim
# Sign-in talks to identity providers over HTTPS and needs the system CA certificates.
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=server /app/target/release/fightworld-server /app/fightworld-server
COPY --from=client /app/client/dist /app/static
ENV PORT=8080 STATIC_DIR=/app/static
EXPOSE 8080
CMD ["/app/fightworld-server"]
