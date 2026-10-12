use std::sync::Arc;

use axum::Router;
use axum::routing::get;
use fightworld_game::map::{WORLD_RADIUS, WorldMap};
use fightworld_protocol::LeaderboardEntry;
use tower_http::services::{ServeDir, ServeFile};

use crate::config::Config;
use crate::game_loop::{GameOptions, shared_board};
use crate::oauth::Provider;
use crate::store::Store;
use crate::worlds::{WORLD_NAMES, World, Worlds};

pub mod api;
pub mod auth;
pub mod config;
pub mod game_loop;
pub mod moderation;
pub mod oauth;
pub mod progress;
pub mod saver;
pub mod secrets;
pub mod store;
pub mod worlds;
pub mod ws;

/// Stored characters the leaderboard starts from: twice what it shows, so that rows which leave
/// it (a re-rolled character) have others to take their place.
const LEADERBOARD_SEED_ROWS: u32 = 40;

#[derive(Clone)]
pub struct AppState {
    /// The worlds and their game loops.
    pub worlds: Worlds,
    pub store: Store,
    pub dev_login: bool,
    pub providers: Arc<Vec<Provider>>,
    /// Accounts that may moderate, as `provider:subject`.
    pub admins: Arc<Vec<String>>,
    pub public_url: String,
    /// Cookies get the `Secure` attribute when the site is served over HTTPS.
    pub secure_cookies: bool,
    pub http: reqwest::Client,
}

/// The running server: its routes, and its worlds.
pub struct App {
    pub router: Router,
    pub worlds: Worlds,
}

/// Connects the store, starts the saver and a game loop for each world, and builds the router.
pub async fn build(config: Config) -> Result<App, String> {
    let store = match &config.database_url {
        Some(url) => Store::postgres(url).await.map_err(|error| format!("database: {error:?}"))?,
        None => {
            tracing::warn!("DATABASE_URL is not set: accounts and characters live in memory and are lost on restart");
            Store::memory()
        }
    };
    let ranked =
        store.top_characters(LEADERBOARD_SEED_ROWS).await.map_err(|error| format!("leaderboard: {error:?}"))?;
    let standings = ranked
        .into_iter()
        .map(|r| {
            let entry = LeaderboardEntry {
                name: r.name,
                class: r.class,
                level: r.level,
                xp: r.xp,
                kills: r.kills,
                online: false,
            };
            (r.account_id, entry)
        })
        .collect();
    let board = shared_board(standings);
    let saves = saver::spawn_saver(store.clone());
    let mut running = Vec::new();
    for name in WORLD_NAMES.into_iter().take(config.worlds) {
        // Every world is the same land; what happens on it is its own.
        let map = match config.world_seed {
            Some(seed) => WorldMap::generate(seed),
            None => WorldMap::empty(WORLD_RADIUS),
        };
        let online = Arc::default();
        let options = GameOptions {
            monsters: config.world_seed.is_some(),
            linger_seconds: config.linger_seconds,
            board: board.clone(),
            pvp: config.pvp,
            capacity: config.world_capacity,
            online: Arc::clone(&online),
        };
        // One saver for every world, so saves of a character that moves between worlds are
        // written in the order they were made.
        running.push(World::new(name, game_loop::spawn_game(map, options, saves.clone()), online));
    }
    let worlds = Worlds::new(running, config.world_capacity);
    let http = reqwest::Client::builder().build().map_err(|error| format!("http client: {error}"))?;
    let state = AppState {
        worlds: worlds.clone(),
        store,
        dev_login: config.dev_login,
        providers: Arc::new(config.providers),
        admins: Arc::new(config.admins),
        secure_cookies: config.public_url.starts_with("https://"),
        public_url: config.public_url,
        http,
    };
    let index = config.static_dir.join("index.html");
    let router = Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/ws", get(ws::ws_handler))
        .merge(auth::routes(config.dev_login))
        .merge(api::routes())
        .fallback_service(ServeDir::new(&config.static_dir).fallback(ServeFile::new(index)))
        .with_state(state);
    Ok(App { router, worlds })
}

/// The router alone, for tests.
pub async fn app(config: Config) -> Result<Router, String> {
    Ok(build(config).await?.router)
}
