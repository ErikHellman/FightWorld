use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use fightworld_game::world::name_key;
use fightworld_protocol::{Appearance, Character, ClassId, Gender};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;

use crate::secrets::{random_token, sha256_hex};

/// Sessions last 30 days.
pub const SESSION_SECONDS: i64 = 30 * 24 * 60 * 60;

/// The provider of accounts made by "Play as guest". Their subject is a random token.
pub const GUEST_PROVIDER: &str = "guest";

#[derive(Debug, Clone, PartialEq)]
pub struct Account {
    pub id: i64,
    pub provider: String,
    pub display_name: String,
}

#[derive(Debug, PartialEq)]
pub enum StoreError {
    /// Another account already has a character with this name.
    NameTaken,
    Backend(String),
}

impl From<sqlx::Error> for StoreError {
    fn from(error: sqlx::Error) -> Self {
        StoreError::Backend(error.to_string())
    }
}

#[derive(Default)]
pub struct Memory {
    /// (account, subject)
    accounts: Vec<(Account, String)>,
    /// token hash -> (account id, expiry)
    sessions: HashMap<String, (i64, SystemTime)>,
    characters: HashMap<i64, Character>,
    progress: HashMap<i64, StoredProgress>,
    /// account -> (until, `None` for good; reason)
    bans: HashMap<i64, (Option<SystemTime>, String)>,
    /// Oldest first: (reporter, target name, reason, when).
    reports: Vec<(i64, String, String, SystemTime)>,
    /// (account, started, seconds)
    play: Vec<(i64, SystemTime, u32)>,
    /// The id the next account gets.
    next_id: i64,
    /// account -> when it was created
    created: HashMap<i64, SystemTime>,
    /// account -> when its character was last created or saved
    touched: HashMap<i64, SystemTime>,
}

/// How the game is being played, for the admins.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlayStats {
    /// Accounts that played in the last 24 hours.
    pub players_day: u32,
    pub sessions_day: u32,
    /// Accounts that played in the last 7 days.
    pub players_week: u32,
    /// The median session of the last 7 days, in minutes.
    pub median_minutes_week: f64,
    /// Accounts whose first session was 1 to 8 days ago.
    pub newcomers: u32,
    /// How many of those played again a day or more after their first session.
    pub returned: u32,
}

/// Why and for how long an account may not play.
#[derive(Debug, Clone, PartialEq)]
pub struct Ban {
    /// Seconds left; `None` for a ban without end.
    pub seconds_left: Option<u64>,
    pub reason: String,
}

/// A report one player made about another.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    /// The reporter's character name, or their account's display name if they have none.
    pub reporter: String,
    pub target: String,
    pub reason: String,
    /// How long ago it was made.
    pub seconds_ago: u64,
}

/// Accounts, sessions and characters. PostgreSQL in production; memory for tests and
/// for running without a database.
#[derive(Clone)]
pub enum Store {
    Memory(Arc<Mutex<Memory>>),
    Postgres(PgPool),
}

/// The items a character carries, by item key.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct StoredItems {
    /// One entry per bag slot: (item key, count), or null for an empty slot.
    pub slots: Vec<Option<(String, u8)>>,
    pub weapon: Option<String>,
    pub offhand: Option<String>,
    pub trinket: Option<String>,
    /// The talent chosen at each tier by its key, or null; missing from saves made before talents.
    #[serde(default)]
    pub talents: Vec<Option<String>>,
}

/// A character's earnings as stored.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredProgress {
    pub level: u32,
    pub xp: u32,
    pub gold: u32,
    pub kills: u32,
    /// `None` until the character is first saved: it still carries the starter kit.
    pub items: Option<StoredItems>,
}

impl StoredProgress {
    pub fn fresh() -> Self {
        Self { level: 1, xp: 0, gold: 0, kills: 0, items: None }
    }
}

/// A character's standing, for the leaderboard.
#[derive(Debug, Clone, PartialEq)]
pub struct Ranked {
    pub account_id: i64,
    pub name: String,
    pub class: ClassId,
    pub level: u32,
    pub xp: u32,
    pub kills: u32,
}

type ProgressRow = (i32, i64, i64, i32, Option<String>);

/// Reads numbers back defensively: a negative or oversized value becomes 0 or the maximum.
fn progress_from_row(account_id: i64, (level, xp, gold, kills, inventory): ProgressRow) -> StoredProgress {
    let items = inventory.and_then(|json| match serde_json::from_str(&json) {
        Ok(items) => Some(items),
        Err(error) => {
            // A broken inventory must not lock a player out; they get the starter kit instead.
            tracing::error!("unreadable inventory for account {account_id}: {error}");
            None
        }
    });
    StoredProgress {
        level: u32::try_from(level).unwrap_or(1),
        xp: u32::try_from(xp.max(0)).unwrap_or(u32::MAX),
        gold: u32::try_from(gold.max(0)).unwrap_or(u32::MAX),
        kills: u32::try_from(kills).unwrap_or(0),
        items,
    }
}

type CharacterRow = (String, String, String, i16, bool, bool);

fn character_from_row(
    (name, class, gender, color_scheme, show_headgear, show_back): CharacterRow,
) -> Result<Character, StoreError> {
    let class = ClassId::from_name(&class).ok_or_else(|| StoreError::Backend(format!("unknown class {class}")))?;
    let gender = Gender::from_name(&gender).ok_or_else(|| StoreError::Backend(format!("unknown gender {gender}")))?;
    let color_scheme = u8::try_from(color_scheme).map_err(|_| StoreError::Backend("bad colour scheme".into()))?;
    Ok(Character { name, gender, appearance: Appearance { class, color_scheme, show_headgear, show_back } })
}

impl Store {
    pub fn memory() -> Self {
        Store::Memory(Arc::default())
    }

    /// Connects and brings the schema up to date.
    pub async fn postgres(url: &str) -> Result<Self, StoreError> {
        // Hosted poolers (Fly Managed Postgres runs PgBouncer) drop connections idle for 10 minutes
        // and close older ones when they restart, so connections are replaced before that.
        let pool = PgPoolOptions::new()
            .max_connections(5)
            .acquire_timeout(Duration::from_secs(5))
            .idle_timeout(Duration::from_secs(300))
            .max_lifetime(Duration::from_secs(540))
            .connect(url)
            .await?;
        sqlx::migrate!("./migrations").run(&pool).await.map_err(|e| StoreError::Backend(e.to_string()))?;
        Ok(Store::Postgres(pool))
    }

    /// Finds or creates the account for an identity and refreshes its display name.
    pub async fn upsert_account(
        &self,
        provider: &str,
        subject: &str,
        display_name: &str,
    ) -> Result<Account, StoreError> {
        match self {
            Store::Memory(memory) => {
                let mut memory = memory.lock().unwrap();
                if let Some((account, _)) =
                    memory.accounts.iter_mut().find(|(account, s)| account.provider == provider && s == subject)
                {
                    account.display_name = display_name.to_string();
                    return Ok(account.clone());
                }
                memory.next_id += 1;
                let account = Account {
                    id: memory.next_id,
                    provider: provider.to_string(),
                    display_name: display_name.to_string(),
                };
                memory.accounts.push((account.clone(), subject.to_string()));
                memory.created.insert(account.id, SystemTime::now());
                Ok(account)
            }
            Store::Postgres(pool) => {
                let (id, provider, display_name): (i64, String, String) = sqlx::query_as(
                    "INSERT INTO accounts (provider, subject, display_name) VALUES ($1, $2, $3) \
                     ON CONFLICT (provider, subject) DO UPDATE SET display_name = EXCLUDED.display_name \
                     RETURNING id, provider, display_name",
                )
                .bind(provider)
                .bind(subject)
                .bind(display_name)
                .fetch_one(pool)
                .await?;
                Ok(Account { id, provider, display_name })
            }
        }
    }

    /// Starts a session and returns its token. Only the token's hash is stored.
    pub async fn create_session(&self, account_id: i64) -> Result<String, StoreError> {
        self.create_session_for(account_id, SESSION_SECONDS).await
    }

    pub async fn create_session_for(&self, account_id: i64, seconds: i64) -> Result<String, StoreError> {
        let token = random_token();
        let hash = sha256_hex(&token);
        match self {
            Store::Memory(memory) => {
                let now = SystemTime::now();
                let expires = if seconds >= 0 {
                    now + Duration::from_secs(seconds as u64)
                } else {
                    now - Duration::from_secs(seconds.unsigned_abs())
                };
                memory.lock().unwrap().sessions.insert(hash, (account_id, expires));
            }
            Store::Postgres(pool) => {
                sqlx::query(
                    "INSERT INTO sessions (token_hash, account_id, expires_at) \
                     VALUES ($1, $2, now() + make_interval(secs => $3))",
                )
                .bind(hash)
                .bind(account_id)
                .bind(seconds as f64)
                .execute(pool)
                .await?;
            }
        }
        Ok(token)
    }

    pub async fn account_for_session(&self, token: &str) -> Result<Option<Account>, StoreError> {
        let hash = sha256_hex(token);
        match self {
            Store::Memory(memory) => {
                let memory = memory.lock().unwrap();
                let Some(&(account_id, expires)) = memory.sessions.get(&hash) else { return Ok(None) };
                if expires <= SystemTime::now() {
                    return Ok(None);
                }
                Ok(memory
                    .accounts
                    .iter()
                    .find(|(account, _)| account.id == account_id)
                    .map(|(account, _)| account.clone()))
            }
            Store::Postgres(pool) => {
                let row: Option<(i64, String, String)> = sqlx::query_as(
                    "SELECT a.id, a.provider, a.display_name FROM sessions s \
                     JOIN accounts a ON a.id = s.account_id \
                     WHERE s.token_hash = $1 AND s.expires_at > now()",
                )
                .bind(hash)
                .fetch_optional(pool)
                .await?;
                Ok(row.map(|(id, provider, display_name)| Account { id, provider, display_name }))
            }
        }
    }

    pub async fn delete_session(&self, token: &str) -> Result<(), StoreError> {
        let hash = sha256_hex(token);
        match self {
            Store::Memory(memory) => {
                memory.lock().unwrap().sessions.remove(&hash);
            }
            Store::Postgres(pool) => {
                sqlx::query("DELETE FROM sessions WHERE token_hash = $1").bind(hash).execute(pool).await?;
            }
        }
        Ok(())
    }

    /// Moves a guest account onto a real identity, keeping its character: the "sign in to keep
    /// your character" upgrade. Returns the account, or `None` when the identity already has an
    /// account of its own (or `guest_id` is no longer a guest), in which case nothing changes.
    pub async fn claim_guest(
        &self,
        guest_id: i64,
        provider: &str,
        subject: &str,
        display_name: &str,
    ) -> Result<Option<Account>, StoreError> {
        match self {
            Store::Memory(memory) => {
                let mut memory = memory.lock().unwrap();
                if memory.accounts.iter().any(|(account, s)| account.provider == provider && s == subject) {
                    return Ok(None);
                }
                let Some((account, stored_subject)) = memory
                    .accounts
                    .iter_mut()
                    .find(|(account, _)| account.id == guest_id && account.provider == GUEST_PROVIDER)
                else {
                    return Ok(None);
                };
                account.provider = provider.to_string();
                account.display_name = display_name.to_string();
                *stored_subject = subject.to_string();
                Ok(Some(account.clone()))
            }
            Store::Postgres(pool) => {
                let result: Result<Option<(i64, String, String)>, sqlx::Error> = sqlx::query_as(
                    "UPDATE accounts SET provider = $2, subject = $3, display_name = $4 \
                     WHERE id = $1 AND provider = $5 \
                     AND NOT EXISTS (SELECT 1 FROM accounts WHERE provider = $2 AND subject = $3) \
                     RETURNING id, provider, display_name",
                )
                .bind(guest_id)
                .bind(provider)
                .bind(subject)
                .bind(display_name)
                .bind(GUEST_PROVIDER)
                .fetch_optional(pool)
                .await;
                match result {
                    Ok(row) => Ok(row.map(|(id, provider, display_name)| Account { id, provider, display_name })),
                    // The identity signed up at the same moment from somewhere else.
                    Err(error) if error.as_database_error().is_some_and(|e| e.is_unique_violation()) => Ok(None),
                    Err(error) => Err(error.into()),
                }
            }
        }
    }

    /// Deletes guest accounts created more than `idle` ago that have not played since and whose
    /// character (if any) is below `keep_level`, with everything that belongs to them. Returns
    /// how many went.
    pub async fn prune_guests(&self, idle: Duration, keep_level: u32) -> Result<u64, StoreError> {
        match self {
            Store::Memory(memory) => {
                let mut memory = memory.lock().unwrap();
                let memory = &mut *memory;
                let cutoff = SystemTime::now() - idle;
                let gone: Vec<i64> = memory
                    .accounts
                    .iter()
                    .filter(|(account, _)| account.provider == GUEST_PROVIDER)
                    .map(|(account, _)| account.id)
                    .filter(|id| memory.created.get(id).is_some_and(|&at| at <= cutoff))
                    .filter(|id| memory.touched.get(id).is_none_or(|&at| at <= cutoff))
                    .filter(|id| memory.progress.get(id).is_none_or(|p| p.level < keep_level))
                    .filter(|id| !memory.play.iter().any(|(a, at, _)| a == id && *at > cutoff))
                    .collect();
                memory.accounts.retain(|(account, _)| !gone.contains(&account.id));
                memory.sessions.retain(|_, (account, _)| !gone.contains(account));
                memory.reports.retain(|(reporter, ..)| !gone.contains(reporter));
                memory.play.retain(|(account, ..)| !gone.contains(account));
                for id in &gone {
                    memory.characters.remove(id);
                    memory.progress.remove(id);
                    memory.bans.remove(id);
                    memory.created.remove(id);
                    memory.touched.remove(id);
                }
                Ok(gone.len() as u64)
            }
            Store::Postgres(pool) => {
                // Sessions, characters, reports they made and play records go with the account.
                let result = sqlx::query(
                    "DELETE FROM accounts a WHERE a.provider = $1 \
                     AND a.created_at <= now() - make_interval(secs => $2) \
                     AND NOT EXISTS (SELECT 1 FROM characters c WHERE c.account_id = a.id \
                     AND (c.level >= $3 OR c.updated_at > now() - make_interval(secs => $2))) \
                     AND NOT EXISTS (SELECT 1 FROM play_sessions p WHERE p.account_id = a.id \
                     AND p.started_at > now() - make_interval(secs => $2))",
                )
                .bind(GUEST_PROVIDER)
                .bind(idle.as_secs_f64())
                .bind(i32::try_from(keep_level).unwrap_or(i32::MAX))
                .execute(pool)
                .await?;
                Ok(result.rows_affected())
            }
        }
    }

    pub async fn character(&self, account_id: i64) -> Result<Option<Character>, StoreError> {
        match self {
            Store::Memory(memory) => Ok(memory.lock().unwrap().characters.get(&account_id).cloned()),
            Store::Postgres(pool) => {
                let row: Option<CharacterRow> = sqlx::query_as(
                    "SELECT name, class, gender, color_scheme, show_headgear, show_back \
                     FROM characters WHERE account_id = $1",
                )
                .bind(account_id)
                .fetch_optional(pool)
                .await?;
                row.map(character_from_row).transpose()
            }
        }
    }

    /// Creates the account's character or replaces it (a re-roll).
    pub async fn save_character(&self, account_id: i64, character: &Character) -> Result<(), StoreError> {
        match self {
            Store::Memory(memory) => {
                let mut memory = memory.lock().unwrap();
                let wanted = name_key(&character.name);
                if memory.characters.iter().any(|(&owner, c)| owner != account_id && name_key(&c.name) == wanted) {
                    return Err(StoreError::NameTaken);
                }
                memory.characters.insert(account_id, character.clone());
                memory.progress.remove(&account_id);
                memory.touched.insert(account_id, SystemTime::now());
                Ok(())
            }
            Store::Postgres(pool) => {
                let look = character.appearance;
                let result = sqlx::query(
                    "INSERT INTO characters \
                     (account_id, name, class, gender, color_scheme, show_headgear, show_back, name_key) \
                     VALUES ($1, $2, $3, $4, $5, $6, $7, $8) \
                     ON CONFLICT (account_id) DO UPDATE SET name = EXCLUDED.name, \
                     name_key = EXCLUDED.name_key, class = EXCLUDED.class, \
                     gender = EXCLUDED.gender, color_scheme = EXCLUDED.color_scheme, \
                     show_headgear = EXCLUDED.show_headgear, show_back = EXCLUDED.show_back, \
                     level = 1, xp = 0, gold = 0, kills = 0, inventory = NULL, updated_at = now()",
                )
                .bind(account_id)
                .bind(&character.name)
                .bind(look.class.name())
                .bind(character.gender.name())
                .bind(i16::from(look.color_scheme))
                .bind(look.show_headgear)
                .bind(look.show_back)
                .bind(name_key(&character.name))
                .execute(pool)
                .await;
                match result {
                    Ok(_) => Ok(()),
                    Err(error) if error.as_database_error().is_some_and(|e| e.is_unique_violation()) => {
                        Err(StoreError::NameTaken)
                    }
                    Err(error) => Err(error.into()),
                }
            }
        }
    }

    /// The progress of the account's character; `None` when it has no character.
    pub async fn progress(&self, account_id: i64) -> Result<Option<StoredProgress>, StoreError> {
        match self {
            Store::Memory(memory) => {
                let memory = memory.lock().unwrap();
                if !memory.characters.contains_key(&account_id) {
                    return Ok(None);
                }
                Ok(Some(memory.progress.get(&account_id).cloned().unwrap_or_else(StoredProgress::fresh)))
            }
            Store::Postgres(pool) => {
                let row: Option<ProgressRow> = sqlx::query_as(
                    "SELECT level, xp, gold, kills, inventory::text FROM characters WHERE account_id = $1",
                )
                .bind(account_id)
                .fetch_optional(pool)
                .await?;
                Ok(row.map(|row| progress_from_row(account_id, row)))
            }
        }
    }

    /// The `limit` highest characters: by level, then XP, then name.
    pub async fn top_characters(&self, limit: u32) -> Result<Vec<Ranked>, StoreError> {
        match self {
            Store::Memory(memory) => {
                let memory = memory.lock().unwrap();
                let mut ranked: Vec<Ranked> = memory
                    .characters
                    .iter()
                    .map(|(&account_id, character)| {
                        let progress = memory.progress.get(&account_id).cloned().unwrap_or_else(StoredProgress::fresh);
                        Ranked {
                            account_id,
                            name: character.name.clone(),
                            class: character.appearance.class,
                            level: progress.level,
                            xp: progress.xp,
                            kills: progress.kills,
                        }
                    })
                    .collect();
                ranked.sort_by(|a, b| (b.level, b.xp).cmp(&(a.level, a.xp)).then_with(|| a.name.cmp(&b.name)));
                ranked.truncate(limit as usize);
                Ok(ranked)
            }
            Store::Postgres(pool) => {
                let rows: Vec<(i64, String, String, i32, i64, i32)> = sqlx::query_as(
                    "SELECT account_id, name, class, level, xp, kills FROM characters \
                     ORDER BY level DESC, xp DESC, name ASC LIMIT $1",
                )
                .bind(i64::from(limit))
                .fetch_all(pool)
                .await?;
                // A row this server cannot read, such as a class it does not know, is left out.
                Ok(rows
                    .into_iter()
                    .filter_map(|(account_id, name, class, level, xp, kills)| {
                        Some(Ranked {
                            account_id,
                            name,
                            class: ClassId::from_name(&class)?,
                            level: u32::try_from(level).unwrap_or(1),
                            xp: u32::try_from(xp.max(0)).unwrap_or(u32::MAX),
                            kills: u32::try_from(kills).unwrap_or(0),
                        })
                    })
                    .collect())
            }
        }
    }

    /// Saves progress for the account's character, if that character still goes by `wanted_key`
    /// (a character replaced in the meantime is left alone).
    pub async fn save_progress(
        &self,
        account_id: i64,
        wanted_key: &str,
        progress: &StoredProgress,
    ) -> Result<(), StoreError> {
        match self {
            Store::Memory(memory) => {
                let mut memory = memory.lock().unwrap();
                let current = memory.characters.get(&account_id).map(|c| name_key(&c.name));
                if current.as_deref() == Some(wanted_key) {
                    memory.progress.insert(account_id, progress.clone());
                    memory.touched.insert(account_id, SystemTime::now());
                }
                Ok(())
            }
            Store::Postgres(pool) => {
                let inventory =
                    progress.items.as_ref().map(|items| serde_json::to_string(items).expect("items serialise"));
                sqlx::query(
                    "UPDATE characters SET level = $3, xp = $4, gold = $5, kills = $6, inventory = $7::jsonb, \
                     updated_at = now() WHERE account_id = $1 AND name_key = $2",
                )
                .bind(account_id)
                .bind(wanted_key)
                .bind(i32::try_from(progress.level).unwrap_or(i32::MAX))
                .bind(i64::from(progress.xp))
                .bind(i64::from(progress.gold))
                .bind(i32::try_from(progress.kills).unwrap_or(i32::MAX))
                .bind(inventory)
                .execute(pool)
                .await?;
                Ok(())
            }
        }
    }

    /// The provider and the provider's id of an account, e.g. `("github", "72444")`.
    pub async fn identity(&self, account_id: i64) -> Result<Option<(String, String)>, StoreError> {
        match self {
            Store::Memory(memory) => Ok(memory
                .lock()
                .unwrap()
                .accounts
                .iter()
                .find(|(account, _)| account.id == account_id)
                .map(|(account, subject)| (account.provider.clone(), subject.clone()))),
            Store::Postgres(pool) => Ok(sqlx::query_as("SELECT provider, subject FROM accounts WHERE id = $1")
                .bind(account_id)
                .fetch_optional(pool)
                .await?),
        }
    }

    /// The account whose character goes by this name, and the name as written.
    pub async fn account_by_name(&self, name: &str) -> Result<Option<(i64, String)>, StoreError> {
        let key = name_key(name);
        match self {
            Store::Memory(memory) => Ok(memory
                .lock()
                .unwrap()
                .characters
                .iter()
                .find(|(_, c)| name_key(&c.name) == key)
                .map(|(&id, c)| (id, c.name.clone()))),
            Store::Postgres(pool) => Ok(sqlx::query_as("SELECT account_id, name FROM characters WHERE name_key = $1")
                .bind(key)
                .fetch_optional(pool)
                .await?),
        }
    }

    /// Bars an account from playing, for `seconds` or (with `None`) for good.
    pub async fn ban(&self, account_id: i64, seconds: Option<u64>, reason: &str) -> Result<(), StoreError> {
        match self {
            Store::Memory(memory) => {
                let until = seconds.map(|s| SystemTime::now() + Duration::from_secs(s));
                memory.lock().unwrap().bans.insert(account_id, (until, reason.to_string()));
            }
            Store::Postgres(pool) => {
                sqlx::query(
                    "UPDATE accounts SET banned = true, ban_reason = $2, banned_until = \
                     CASE WHEN $3::float8 IS NULL THEN NULL ELSE now() + make_interval(secs => $3::float8) END \
                     WHERE id = $1",
                )
                .bind(account_id)
                .bind(reason)
                .bind(seconds.map(|s| s as f64))
                .execute(pool)
                .await?;
            }
        }
        Ok(())
    }

    pub async fn unban(&self, account_id: i64) -> Result<(), StoreError> {
        match self {
            Store::Memory(memory) => {
                memory.lock().unwrap().bans.remove(&account_id);
            }
            Store::Postgres(pool) => {
                sqlx::query("UPDATE accounts SET banned = false, banned_until = NULL, ban_reason = NULL WHERE id = $1")
                    .bind(account_id)
                    .execute(pool)
                    .await?;
            }
        }
        Ok(())
    }

    /// The ban on an account, if one is in force.
    pub async fn ban_of(&self, account_id: i64) -> Result<Option<Ban>, StoreError> {
        match self {
            Store::Memory(memory) => {
                let memory = memory.lock().unwrap();
                let Some((until, reason)) = memory.bans.get(&account_id) else { return Ok(None) };
                let seconds_left = match until {
                    None => None,
                    Some(until) => match until.duration_since(SystemTime::now()) {
                        Ok(left) => Some(left.as_secs()),
                        Err(_) => return Ok(None),
                    },
                };
                Ok(Some(Ban { seconds_left, reason: reason.clone() }))
            }
            Store::Postgres(pool) => {
                let row: Option<(Option<String>, Option<f64>)> = sqlx::query_as(
                    "SELECT ban_reason, EXTRACT(EPOCH FROM banned_until - now())::float8 FROM accounts \
                     WHERE id = $1 AND banned AND (banned_until IS NULL OR banned_until > now())",
                )
                .bind(account_id)
                .fetch_optional(pool)
                .await?;
                Ok(row.map(|(reason, left)| Ban {
                    seconds_left: left.map(|s| s.max(0.0) as u64),
                    reason: reason.unwrap_or_default(),
                }))
            }
        }
    }

    /// Records what `reporter` says about the character named `target`.
    pub async fn add_report(
        &self,
        reporter: i64,
        target: Option<i64>,
        target_name: &str,
        reason: &str,
    ) -> Result<(), StoreError> {
        match self {
            Store::Memory(memory) => {
                let _ = target;
                memory.lock().unwrap().reports.push((
                    reporter,
                    target_name.to_string(),
                    reason.to_string(),
                    SystemTime::now(),
                ));
            }
            Store::Postgres(pool) => {
                sqlx::query("INSERT INTO reports (reporter, target, target_name, reason) VALUES ($1, $2, $3, $4)")
                    .bind(reporter)
                    .bind(target)
                    .bind(target_name)
                    .bind(reason)
                    .execute(pool)
                    .await?;
            }
        }
        Ok(())
    }

    /// The latest reports, newest first.
    pub async fn recent_reports(&self, limit: u32) -> Result<Vec<Report>, StoreError> {
        match self {
            Store::Memory(memory) => {
                let memory = memory.lock().unwrap();
                let now = SystemTime::now();
                Ok(memory
                    .reports
                    .iter()
                    .rev()
                    .take(limit as usize)
                    .map(|(reporter, target, reason, at)| Report {
                        reporter: memory
                            .characters
                            .get(reporter)
                            .map(|c| c.name.clone())
                            .or_else(|| {
                                memory
                                    .accounts
                                    .iter()
                                    .find(|(a, _)| a.id == *reporter)
                                    .map(|(a, _)| a.display_name.clone())
                            })
                            .unwrap_or_default(),
                        target: target.clone(),
                        reason: reason.clone(),
                        seconds_ago: now.duration_since(*at).map(|d| d.as_secs()).unwrap_or(0),
                    })
                    .collect())
            }
            Store::Postgres(pool) => {
                let rows: Vec<(String, String, String, f64)> = sqlx::query_as(
                    "SELECT coalesce(c.name, a.display_name), r.target_name, r.reason, \
                     EXTRACT(EPOCH FROM now() - r.created_at)::float8 FROM reports r \
                     JOIN accounts a ON a.id = r.reporter LEFT JOIN characters c ON c.account_id = r.reporter \
                     ORDER BY r.id DESC LIMIT $1",
                )
                .bind(i64::from(limit))
                .fetch_all(pool)
                .await?;
                Ok(rows
                    .into_iter()
                    .map(|(reporter, target, reason, ago)| Report {
                        reporter,
                        target,
                        reason,
                        seconds_ago: ago.max(0.0) as u64,
                    })
                    .collect())
            }
        }
    }

    /// Records that the account played for `seconds`, starting at `start_level`.
    pub async fn record_play(&self, account_id: i64, seconds: u32, start_level: u32) -> Result<(), StoreError> {
        match self {
            Store::Memory(memory) => {
                let started = SystemTime::now() - Duration::from_secs(u64::from(seconds));
                memory.lock().unwrap().play.push((account_id, started, seconds));
            }
            Store::Postgres(pool) => {
                sqlx::query(
                    "INSERT INTO play_sessions (account_id, started_at, seconds, start_level) \
                     VALUES ($1, now() - make_interval(secs => $2), $3, $4)",
                )
                .bind(account_id)
                .bind(f64::from(seconds))
                .bind(i32::try_from(seconds).unwrap_or(i32::MAX))
                .bind(i32::try_from(start_level).unwrap_or(1))
                .execute(pool)
                .await?;
            }
        }
        Ok(())
    }

    /// Who played lately, for how long, and whether newcomers came back.
    pub async fn play_stats(&self) -> Result<PlayStats, StoreError> {
        const DAY: Duration = Duration::from_secs(86_400);
        match self {
            Store::Memory(memory) => {
                let memory = memory.lock().unwrap();
                let now = SystemTime::now();
                let within = |at: SystemTime, span: Duration| now.duration_since(at).is_ok_and(|ago| ago <= span);
                let day: Vec<_> = memory.play.iter().filter(|(_, at, _)| within(*at, DAY)).collect();
                let week: Vec<_> = memory.play.iter().filter(|(_, at, _)| within(*at, 7 * DAY)).collect();
                let distinct = |rows: &[&(i64, SystemTime, u32)]| {
                    rows.iter().map(|(a, _, _)| *a).collect::<std::collections::BTreeSet<_>>().len() as u32
                };
                let mut minutes: Vec<f64> = week.iter().map(|(_, _, s)| f64::from(*s) / 60.0).collect();
                minutes.sort_by(f64::total_cmp);
                let median = match minutes.len() {
                    0 => 0.0,
                    n if n % 2 == 1 => minutes[n / 2],
                    n => (minutes[n / 2 - 1] + minutes[n / 2]) / 2.0,
                };
                let mut firsts: HashMap<i64, SystemTime> = HashMap::new();
                for (account, at, _) in &memory.play {
                    let first = firsts.entry(*account).or_insert(*at);
                    *first = (*first).min(*at);
                }
                let newcomers: Vec<_> =
                    firsts.iter().filter(|(_, first)| within(**first, 8 * DAY) && !within(**first, DAY)).collect();
                let returned = newcomers
                    .iter()
                    .filter(|(account, first)| {
                        memory.play.iter().any(|(a, at, _)| a == *account && *at >= **first + DAY)
                    })
                    .count() as u32;
                Ok(PlayStats {
                    players_day: distinct(&day),
                    sessions_day: day.len() as u32,
                    players_week: distinct(&week),
                    median_minutes_week: median,
                    newcomers: newcomers.len() as u32,
                    returned,
                })
            }
            Store::Postgres(pool) => {
                let (players_day, sessions_day, players_week, median): (i64, i64, i64, Option<f64>) = sqlx::query_as(
                    "SELECT \
                     count(DISTINCT account_id) FILTER (WHERE started_at > now() - interval '1 day'), \
                     count(*) FILTER (WHERE started_at > now() - interval '1 day'), \
                     count(DISTINCT account_id), \
                     percentile_cont(0.5) WITHIN GROUP (ORDER BY seconds)::float8 / 60 \
                     FROM play_sessions WHERE started_at > now() - interval '7 days'",
                )
                .fetch_one(pool)
                .await?;
                let (newcomers, returned): (i64, i64) = sqlx::query_as(
                    "WITH firsts AS (SELECT account_id, min(started_at) AS first FROM play_sessions \
                     GROUP BY account_id \
                     HAVING min(started_at) BETWEEN now() - interval '8 days' AND now() - interval '1 day') \
                     SELECT count(*), count(*) FILTER (WHERE EXISTS (SELECT 1 FROM play_sessions p \
                     WHERE p.account_id = firsts.account_id AND p.started_at >= firsts.first + interval '1 day')) \
                     FROM firsts",
                )
                .fetch_one(pool)
                .await?;
                let count = |n: i64| u32::try_from(n).unwrap_or(u32::MAX);
                Ok(PlayStats {
                    players_day: count(players_day),
                    sessions_day: count(sessions_day),
                    players_week: count(players_week),
                    median_minutes_week: median.unwrap_or(0.0),
                    newcomers: count(newcomers),
                    returned: count(returned),
                })
            }
        }
    }
}
