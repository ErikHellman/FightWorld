use std::path::PathBuf;

use fightworld_protocol::PvpRules;

use crate::oauth::Provider;

pub struct Config {
    pub static_dir: PathBuf,
    pub dev_login: bool,
    /// Seed for the generated world; `None` gives flat, empty ground (used by tests).
    pub world_seed: Option<u64>,
    /// PostgreSQL connection string; `None` keeps everything in memory.
    pub database_url: Option<String>,
    /// The address players use, e.g. `https://play.example.com`. OAuth redirects go here.
    pub public_url: String,
    pub providers: Vec<Provider>,
    /// Seconds a disconnected character stays in the world.
    pub linger_seconds: f32,
    /// Accounts that may use the moderation commands, as `provider:subject`.
    pub admins: Vec<String>,
    /// Who may fight whom among players.
    pub pvp: PvpRules,
    /// Whether "Play as guest" is offered.
    pub guest_play: bool,
    /// Guest accounts one address may create per hour.
    pub guests_per_hour: u32,
    /// The request header a reverse proxy puts the player's address in, e.g. `Fly-Client-IP`
    /// or `X-Forwarded-For` (its last entry is used). `None` uses the connection's address.
    pub client_ip_header: Option<String>,
    /// How many worlds the server runs, from 1 to `worlds::MAX_WORLDS`.
    pub worlds: usize,
    /// Characters each world takes in before it counts as full.
    pub world_capacity: usize,
}

/// Guest accounts one address may create per hour, unless configured otherwise.
pub const GUESTS_PER_HOUR: u32 = 5;

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.trim().is_empty())
}

/// Where the built client is when `STATIC_DIR` is not set: `client/dist` in this repository,
/// found from where the server was compiled so it works from any working directory.
/// Deployments (the Docker image) set `STATIC_DIR` instead.
pub fn default_static_dir() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../client/dist"))
        .canonicalize()
        .unwrap_or_else(|_| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../client/dist")))
}

impl Config {
    pub fn from_env() -> Self {
        let mut providers = Vec::new();
        if let (Some(id), Some(secret)) = (env("GOOGLE_CLIENT_ID"), env("GOOGLE_CLIENT_SECRET")) {
            providers.push(Provider::google(id, secret));
        }
        if let (Some(id), Some(secret)) = (env("GITHUB_CLIENT_ID"), env("GITHUB_CLIENT_SECRET")) {
            providers.push(Provider::github(id, secret));
        }
        Self {
            static_dir: env("STATIC_DIR").map(PathBuf::from).unwrap_or_else(default_static_dir),
            dev_login: env("DEV_LOGIN").is_some_and(|v| v == "true"),
            world_seed: Some(env("WORLD_SEED").and_then(|s| s.parse().ok()).unwrap_or(1)),
            database_url: env("DATABASE_URL"),
            public_url: env("PUBLIC_URL")
                .unwrap_or_else(|| "http://localhost:8080".into())
                .trim_end_matches('/')
                .to_string(),
            providers,
            linger_seconds: fightworld_game::world::LINGER_SECONDS,
            admins: env("ADMINS").map(|s| crate::moderation::parse_admins(&s)).unwrap_or_default(),
            pvp: PvpRules {
                min_level: env("PVP_MIN_LEVEL")
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(fightworld_game::pvp::PUBLIC.min_level),
                max_gap: env("PVP_MAX_LEVEL_GAP")
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(fightworld_game::pvp::PUBLIC.max_gap),
            },
            guest_play: env("GUEST_PLAY").is_none_or(|v| v != "false"),
            guests_per_hour: GUESTS_PER_HOUR,
            client_ip_header: env("CLIENT_IP_HEADER").map(|h| h.trim().to_string()),
            worlds: crate::worlds::world_count(env("WORLDS").as_deref()),
            world_capacity: env("WORLD_CAPACITY")
                .and_then(|s| s.parse().ok())
                .filter(|&n: &usize| n > 0)
                .unwrap_or(crate::worlds::DEFAULT_CAPACITY),
        }
    }

    /// Dev login and guest play on, empty flat world, in-memory store, no providers.
    pub fn for_tests() -> Self {
        Self {
            static_dir: std::env::temp_dir(),
            dev_login: true,
            world_seed: None,
            database_url: None,
            public_url: "http://localhost:8080".into(),
            providers: Vec::new(),
            linger_seconds: 1.0,
            admins: Vec::new(),
            pvp: fightworld_game::pvp::OPEN,
            guest_play: true,
            guests_per_hour: GUESTS_PER_HOUR,
            client_ip_header: None,
            worlds: 1,
            world_capacity: crate::worlds::DEFAULT_CAPACITY,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_static_dir_does_not_depend_on_the_working_directory() {
        let dir = default_static_dir();
        assert!(dir.is_absolute(), "{dir:?} would be looked up relative to wherever the server was started");
        assert!(dir.ends_with("client/dist"));
    }
}
