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
                let account = Account {
                    id: memory.accounts.len() as i64 + 1,
                    provider: provider.to_string(),
                    display_name: display_name.to_string(),
                };
                memory.accounts.push((account.clone(), subject.to_string()));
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
}
