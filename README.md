# FightWorld

A multiplayer PvPvE fighting game in a cute fantasy setting, built with KayKit models.

- `crates/protocol` — client/server messages (MessagePack); generates TypeScript types
- `crates/game` — the simulation, free of I/O
- `crates/server` — HTTP, WebSocket sessions and the 20 Hz game loop
- `client` — Three.js browser client
- `docs/superpowers` — design spec and implementation plans

## Run with Docker

```bash
cp .env.example .env
docker compose up --build
```

Open http://localhost:8080 in two browser tabs.

## The world

The server generates the world (hills, creeks, forest edge, buildings) from `WORLD_SEED` and sends it to each client on join. The same seed always gives the same world. Movement rules exist twice, in `crates/game/src/map.rs` and `client/src/game/prediction.ts`; change them together.

## Develop

```bash
DEV_LOGIN=true cargo run -p fightworld-server
```

```bash
cd client && npm install && npm run dev
```

Vite serves the client with hot reload and proxies `/ws` to the server on port 8080.

## Test

```bash
cargo test --workspace
```

```bash
cd client && npm test
```

`cargo test -p fightworld-protocol` also regenerates `client/src/protocol/*.ts`; commit the result.

## Assets

`node tools/import-assets/import.mjs` copies the files the game uses from the KayKit collection (set `KAYKIT_DIR` to its location) into `client/public/assets`. KayKit assets are by Kay Lousberg (www.kaylousberg.com), licensed CC0.
