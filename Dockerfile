FROM node:22-slim AS client
WORKDIR /app/client
COPY client/package.json client/package-lock.json ./
RUN npm ci
COPY client/ ./
# The client tests type-check against collision vectors shared with the Rust tests.
COPY crates/game/tests/fixtures /app/crates/game/tests/fixtures
RUN npm run build

FROM rust:1.95-slim-trixie AS server
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY .cargo .cargo
COPY crates crates
RUN cargo build --release -p fightworld-server

FROM debian:trixie-slim
WORKDIR /app
COPY --from=server /app/target/release/fightworld-server /app/fightworld-server
COPY --from=client /app/client/dist /app/static
ENV PORT=8080 STATIC_DIR=/app/static
EXPOSE 8080
CMD ["/app/fightworld-server"]
