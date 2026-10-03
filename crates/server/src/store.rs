use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use fightworld_game::world::name_key;
use fightworld_protocol::{Appearance, Character, ClassId, Gender};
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
}

/// Accounts, sessions and characters. PostgreSQL in production; memory for tests and
/// for running without a database.
#[derive(Clone)]
pub enum Store {
    Memory(Arc<Mutex<Memory>>),
    Postgres(PgPool),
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
        let pool = PgPoolOptions::new().max_connections(5).acquire_timeout(Duration::from_secs(5)).connect(url).await?;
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
                     show_headgear = EXCLUDED.show_headgear, show_back = EXCLUDED.show_back, updated_at = now()",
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
}
