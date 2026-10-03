# FightWorld Plan 3: Sign-in, Persistence and Character Creation — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Players sign in with Google, GitHub or (when enabled) a dev login, create one persistent character (name, class, gender label, colour scheme, accessory toggles) with a live 3D preview, and enter the world as that character; accounts, sessions and characters survive server restarts in PostgreSQL.

**Architecture:** The server gains a `Store` (PostgreSQL via `sqlx`, or in-memory when `DATABASE_URL` is unset), an OAuth authorization-code + PKCE flow implemented directly on `reqwest` behind a data-driven `Provider`, cookie sessions, and a small JSON API. The WebSocket upgrade is authenticated by the session cookie and loads the character from the store, so the `Hello` message goes away. The client gets sign-in, character creation and lobby screens in plain DOM, and characters render with their chosen colour scheme and accessories.

**Tech Stack:** adds `sqlx` (Postgres, migrations), `reqwest`, `sha2`, `base64`, `rand`, `serde_json`; PostgreSQL 17 in docker-compose.

**Spec:** `docs/superpowers/specs/2026-10-03-fightworld-design.md` (sections "Sign-in and persistence", "Characters", "HUD and screens")

## Scope notes

- OAuth is hand-rolled on `reqwest` rather than the `oauth2`/`openidconnect` crates the spec named: the flow is about 80 lines, and data-driven endpoints let the tests run it end to end against a mock provider.
- Only identity and look are persisted here. Level, XP, gold, inventory and position arrive with the plans that introduce them, each with its own migration.
- "Accessory toggles" are two switches: headgear (helmet, hat, bear hat, goggles) and back item (cape, backpack, quiver).
- A character re-roll replaces the existing character.
- Real Google/GitHub sign-in needs the user's own OAuth app credentials and cannot be verified here; the flow is verified against a mock provider.

## Global Constraints

- All earlier Global Constraints still hold.
- Session tokens and OAuth secrets are never logged and never stored in plain form: the database holds only the SHA-256 of a session token.
- Cookies are `HttpOnly; SameSite=Lax`, plus `Secure` when `PUBLIC_URL` starts with `https://`.
- The dev login exists only when `DEV_LOGIN=true`; otherwise `/auth/dev` is 404 and is not listed.
- Dependencies are added with `cargo add` so current versions and valid feature names are resolved by cargo, not guessed.
- SQL is written with runtime-checked `sqlx::query` (no compile-time database).
- Store behaviour is specified once in `tests/store.rs` and runs against the in-memory store always and against PostgreSQL when `TEST_DATABASE_URL` is set.

## Review Focus

1. OAuth callback with a missing, mismatched or reused `state`, or with the provider's `error` parameter: no session is created and the user lands on `/?auth_error=…` (Task 4, `callback_rejects_a_wrong_state`, `callback_without_the_state_cookie_is_rejected`, `provider_denial_creates_no_session`).
2. Provider failures (token endpoint error, user info without a subject): redirect with `auth_error=provider`, no panic (Task 4, `token_failure_is_reported`).
3. Character names: empty, one character, control characters, over-long, and names differing only by case from an existing one (Task 5, `invalid_characters_are_rejected`, `names_are_unique_ignoring_case`).
4. WebSocket without a session, with an expired session, or without a character: refused before upgrade (Task 6, `websocket_requires_a_session`, `websocket_requires_a_character`; Task 2, `expired_sessions_are_not_found`).
5. The same account connecting twice: the older connection is told why and closed; the world holds one entity for it (Task 6, `a_second_connection_replaces_the_first`).

---

### Task 1: Protocol — appearance, character and account types

**Files:**
- Modify: `crates/protocol/Cargo.toml`, `crates/protocol/src/lib.rs`, `crates/game/src/world.rs`, `crates/server/src/game_loop.rs`, `crates/server/src/ws.rs`, `crates/server/tests/ws.rs`
- Generated: `client/src/protocol/{Appearance,Character,Gender,Me,ProviderInfo,EntityInfo,ClientMsg}.ts`

**Interfaces:**
- Produces:
  - `ClassId::{ALL: [ClassId; 7], name(self) -> &'static str, from_name(&str) -> Option<ClassId>}`
  - `Gender::{She, He, They}` with the same three helpers (`ALL: [Gender; 3]`)
  - `COLOR_SCHEMES: u8 = 4`
  - `Appearance { class: ClassId, color_scheme: u8, show_headgear: bool, show_back: bool }` (`Copy`)
  - `Character { name: String, gender: Gender, appearance: Appearance }`
  - `EntityInfo { id, name, appearance: Appearance }` (the `class` field is replaced)
  - `ProviderInfo { id: String, name: String }`, `Me { display_name: String, provider: String, character: Option<Character> }`
  - `World::add_player(name: &str, appearance: Appearance) -> EntityId`
  - `ClientMsg::Hello` still exists in this task; it is removed in Task 6.

- [ ] **Step 1: Write the failing tests**

Run: `cargo add -p fightworld-protocol --dev serde_json`

Add inside `mod tests` in `crates/protocol/src/lib.rs`:

```rust
    #[test]
    fn class_and_gender_names_round_trip() {
        for class in ClassId::ALL {
            assert_eq!(ClassId::from_name(class.name()), Some(class));
        }
        for gender in Gender::ALL {
            assert_eq!(Gender::from_name(gender.name()), Some(gender));
        }
        assert_eq!(ClassId::Mage.name(), "Mage");
        assert_eq!(ClassId::from_name("mage"), None);
        assert_eq!(Gender::from_name(""), None);
    }

    #[test]
    fn character_json_uses_the_same_names() {
        let character = Character {
            name: "Ada".into(),
            gender: Gender::She,
            appearance: Appearance { class: ClassId::Mage, color_scheme: 2, show_headgear: true, show_back: false },
        };
        let json = serde_json::to_value(&character).unwrap();
        assert_eq!(json["gender"], "She");
        assert_eq!(json["appearance"]["class"], "Mage");
        assert_eq!(serde_json::from_value::<Character>(json).unwrap(), character);
    }
```

Run: `cargo test -p fightworld-protocol`
Expected: compile errors, `Gender`, `Character`, `Appearance` not found.

- [ ] **Step 2: Implement the protocol types**

In `crates/protocol/src/lib.rs`, add after the `ClassId` enum:

```rust
impl ClassId {
    pub const ALL: [ClassId; 7] = [
        ClassId::Knight,
        ClassId::Barbarian,
        ClassId::Rogue,
        ClassId::Ranger,
        ClassId::Engineer,
        ClassId::Mage,
        ClassId::Druid,
    ];

    /// The name used on the wire and in the database.
    pub fn name(self) -> &'static str {
        match self {
            ClassId::Knight => "Knight",
            ClassId::Barbarian => "Barbarian",
            ClassId::Rogue => "Rogue",
            ClassId::Ranger => "Ranger",
            ClassId::Engineer => "Engineer",
            ClassId::Mage => "Mage",
            ClassId::Druid => "Druid",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|class| class.name() == name)
    }
}

/// A label on the character sheet; it does not change the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum Gender {
    She,
    He,
    They,
}

impl Gender {
    pub const ALL: [Gender; 3] = [Gender::She, Gender::He, Gender::They];

    pub fn name(self) -> &'static str {
        match self {
            Gender::She => "She",
            Gender::He => "He",
            Gender::They => "They",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|gender| gender.name() == name)
    }
}

/// Number of colour schemes per class: 0 is the default texture, 1-3 the alternates.
pub const COLOR_SCHEMES: u8 = 4;

/// Everything needed to draw a character.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Appearance {
    pub class: ClassId,
    pub color_scheme: u8,
    /// Helmet, hat, bear hat or goggles.
    pub show_headgear: bool,
    /// Cape, backpack or quiver.
    pub show_back: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Character {
    pub name: String,
    pub gender: Gender,
    pub appearance: Appearance,
}

/// A way to sign in, as listed by `GET /auth/providers`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ProviderInfo {
    pub id: String,
    pub name: String,
}

/// The signed-in account, as returned by `GET /api/me`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Me {
    pub display_name: String,
    pub provider: String,
    pub character: Option<Character>,
}
```

and replace `EntityInfo` with

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct EntityInfo {
    pub id: EntityId,
    pub name: String,
    pub appearance: Appearance,
}
```

- [ ] **Step 3: Carry the appearance through the world and server**

In `crates/game/src/world.rs`:
- import `Appearance` instead of `ClassId` in the non-test `use fightworld_protocol::{…}` line;
- in `struct Player` replace `class: ClassId,` with `appearance: Appearance,`;
- change `add_player` to `pub fn add_player(&mut self, name: &str, appearance: Appearance) -> EntityId` and store `appearance`;
- in `info` and `infos` build `EntityInfo { id, name: p.name.clone(), appearance: p.appearance }`;
- in the tests add

```rust
    use fightworld_protocol::ClassId;

    fn look(class: ClassId) -> Appearance {
        Appearance { class, color_scheme: 0, show_headgear: true, show_back: true }
    }
```

  replace every `add_player("<name>", ClassId::<X>)` with `add_player("<name>", look(ClassId::<X>))`, and in `info_reports_sanitised_name_and_class` expect `EntityInfo { id, name: "Bo".into(), appearance: look(ClassId::Druid) }`.

In `crates/server/src/game_loop.rs`, `Command::Join` keeps `class: ClassId` for now; build the appearance where the player is added:

```rust
            let appearance = Appearance { class, color_scheme: 0, show_headgear: true, show_back: true };
            let id = world.add_player(&name, appearance);
```

(importing `Appearance` from `fightworld_protocol`).

- [ ] **Step 4: Run tests**

Run: `cargo fmt && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings`
Expected: all pass; `client/src/protocol/` gains `Appearance.ts`, `Character.ts`, `Gender.ts`, `Me.ts`, `ProviderInfo.ts`, and `EntityInfo.ts` has `appearance`.

- [ ] **Step 5: Commit**

```bash
git add Cargo.lock crates client/src/protocol
git commit -m "Add appearance, character and account types to the protocol"
```

---

### Task 2: Secrets and the store

**Files:**
- Create: `crates/server/src/secrets.rs`, `crates/server/src/store.rs`, `crates/server/migrations/0001_init.sql`
- Modify: `crates/server/Cargo.toml` (via `cargo add`), `crates/server/src/lib.rs`
- Test: `crates/server/tests/store.rs`

**Interfaces:**
- Produces:
  - `secrets::{random_token() -> String (43 url-safe chars), sha256_hex(&str) -> String, pkce_challenge(verifier: &str) -> String}`
  - `store::{Account { id: i64, provider: String, display_name: String }, StoreError::{NameTaken, Backend(String)}, SESSION_SECONDS: i64}`
  - `store::Store` (`Clone`) with `memory()`, `async postgres(url) -> Result<Store, StoreError>` (connects and runs migrations), and async methods `upsert_account(provider, subject, display_name) -> Result<Account, _>`, `create_session(account_id) -> Result<String, _>` (returns the raw token), `create_session_for(account_id, seconds: i64) -> Result<String, _>`, `account_for_session(token) -> Result<Option<Account>, _>`, `delete_session(token) -> Result<(), _>`, `character(account_id) -> Result<Option<Character>, _>`, `save_character(account_id, &Character) -> Result<(), _>`.

- [ ] **Step 1: Add dependencies**

```bash
cargo add -p fightworld-server sqlx --no-default-features --features runtime-tokio,postgres,migrate,macros
cargo add -p fightworld-server sha2 base64 rand serde_json
cargo add -p fightworld-server serde --features derive
```

If cargo rejects a feature name, run `cargo add -p fightworld-server sqlx` to print the valid ones and pick the equivalents (tokio runtime, Postgres driver, migrations, macros; no TLS needed).

- [ ] **Step 2: Write the failing tests**

File: `crates/server/tests/store.rs`

```rust
use fightworld_protocol::{Appearance, Character, ClassId, Gender};
use fightworld_server::secrets::random_token;
use fightworld_server::store::{Store, StoreError};

/// The in-memory store always; PostgreSQL too when TEST_DATABASE_URL is set.
async fn stores() -> Vec<Store> {
    let mut stores = vec![Store::memory()];
    if let Ok(url) = std::env::var("TEST_DATABASE_URL") {
        stores.push(Store::postgres(&url).await.expect("connect to TEST_DATABASE_URL"));
    }
    stores
}

/// Unique per run so the PostgreSQL tests can be repeated against the same database.
fn unique(prefix: &str) -> String {
    format!("{prefix}{}", &random_token()[..8])
}

fn character(name: &str) -> Character {
    Character {
        name: name.to_string(),
        gender: Gender::They,
        appearance: Appearance { class: ClassId::Ranger, color_scheme: 3, show_headgear: false, show_back: true },
    }
}

#[tokio::test]
async fn upsert_returns_the_same_account_and_updates_the_name() {
    for store in stores().await {
        let subject = unique("sub");
        let first = store.upsert_account("google", &subject, "Ada").await.unwrap();
        let again = store.upsert_account("google", &subject, "Ada L").await.unwrap();
        assert_eq!(first.id, again.id);
        assert_eq!(again.display_name, "Ada L");
        assert_eq!(again.provider, "google");
        // The same subject at another provider is a different account.
        let other = store.upsert_account("github", &subject, "Ada").await.unwrap();
        assert_ne!(other.id, first.id);
    }
}

#[tokio::test]
async fn sessions_resolve_to_their_account_until_deleted() {
    for store in stores().await {
        let account = store.upsert_account("dev", &unique("sub"), "Bo").await.unwrap();
        let token = store.create_session(account.id).await.unwrap();
        assert_eq!(store.account_for_session(&token).await.unwrap(), Some(account.clone()));
        assert_eq!(store.account_for_session("not-a-token").await.unwrap(), None);
        store.delete_session(&token).await.unwrap();
        assert_eq!(store.account_for_session(&token).await.unwrap(), None);
        // Deleting again is harmless.
        store.delete_session(&token).await.unwrap();
    }
}

#[tokio::test]
async fn expired_sessions_are_not_found() {
    for store in stores().await {
        let account = store.upsert_account("dev", &unique("sub"), "Cy").await.unwrap();
        let token = store.create_session_for(account.id, -1).await.unwrap();
        assert_eq!(store.account_for_session(&token).await.unwrap(), None);
    }
}

#[tokio::test]
async fn characters_are_saved_loaded_and_replaced() {
    for store in stores().await {
        let account = store.upsert_account("dev", &unique("sub"), "Di").await.unwrap();
        assert_eq!(store.character(account.id).await.unwrap(), None);
        let first = character(&unique("Di"));
        store.save_character(account.id, &first).await.unwrap();
        assert_eq!(store.character(account.id).await.unwrap(), Some(first));
        let mut second = character(&unique("Dee"));
        second.appearance.class = ClassId::Mage;
        second.gender = Gender::She;
        store.save_character(account.id, &second).await.unwrap();
        assert_eq!(store.character(account.id).await.unwrap(), Some(second));
    }
}

#[tokio::test]
async fn character_names_are_unique_ignoring_case() {
    for store in stores().await {
        let a = store.upsert_account("dev", &unique("sub"), "A").await.unwrap();
        let b = store.upsert_account("dev", &unique("sub"), "B").await.unwrap();
        let name = unique("Echo");
        store.save_character(a.id, &character(&name)).await.unwrap();
        assert_eq!(store.save_character(b.id, &character(&name.to_uppercase())).await, Err(StoreError::NameTaken));
        // The owner may save again under the same name.
        store.save_character(a.id, &character(&name)).await.unwrap();
        assert_eq!(store.character(b.id).await.unwrap(), None);
    }
}
```

Add to `crates/server/src/lib.rs`:

```rust
pub mod secrets;
pub mod store;
```

Run: `cargo test -p fightworld-server --test store`
Expected: compile errors, modules not found.

- [ ] **Step 3: Implement secrets**

File: `crates/server/src/secrets.rs`

```rust
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use sha2::{Digest, Sha256};

/// 256 bits of randomness as 43 URL-safe characters. Used for session tokens,
/// OAuth state and PKCE verifiers.
pub fn random_token() -> String {
    URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>())
}

pub fn sha256_hex(input: &str) -> String {
    Sha256::digest(input.as_bytes()).iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The S256 PKCE challenge for a verifier (RFC 7636).
pub fn pkce_challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_long_url_safe_and_different() {
        let (a, b) = (random_token(), random_token());
        assert_eq!(a.len(), 43);
        assert!(a.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
        assert_ne!(a, b);
    }

    #[test]
    fn sha256_matches_the_known_vector() {
        assert_eq!(sha256_hex("abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    #[test]
    fn pkce_matches_the_rfc_example() {
        assert_eq!(
            pkce_challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }
}
```

- [ ] **Step 4: Implement the store**

File: `crates/server/migrations/0001_init.sql`

```sql
CREATE TABLE accounts (
    id BIGSERIAL PRIMARY KEY,
    provider TEXT NOT NULL,
    subject TEXT NOT NULL,
    display_name TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (provider, subject)
);

CREATE TABLE sessions (
    token_hash TEXT PRIMARY KEY,
    account_id BIGINT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    expires_at TIMESTAMPTZ NOT NULL
);

CREATE TABLE characters (
    account_id BIGINT PRIMARY KEY REFERENCES accounts (id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    class TEXT NOT NULL,
    gender TEXT NOT NULL,
    color_scheme SMALLINT NOT NULL,
    show_headgear BOOLEAN NOT NULL,
    show_back BOOLEAN NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE UNIQUE INDEX characters_name_lower ON characters (lower(name));
```

File: `crates/server/src/store.rs`

```rust
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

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

fn character_from_row((name, class, gender, color_scheme, show_headgear, show_back): CharacterRow) -> Result<Character, StoreError> {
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
        let pool = PgPoolOptions::new().max_connections(5).connect(url).await?;
        sqlx::migrate!("./migrations").run(&pool).await.map_err(|e| StoreError::Backend(e.to_string()))?;
        Ok(Store::Postgres(pool))
    }

    /// Finds or creates the account for an identity and refreshes its display name.
    pub async fn upsert_account(&self, provider: &str, subject: &str, display_name: &str) -> Result<Account, StoreError> {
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
                Ok(memory.accounts.iter().find(|(account, _)| account.id == account_id).map(|(account, _)| account.clone()))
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
                let wanted = character.name.to_lowercase();
                if memory.characters.iter().any(|(&owner, c)| owner != account_id && c.name.to_lowercase() == wanted) {
                    return Err(StoreError::NameTaken);
                }
                memory.characters.insert(account_id, character.clone());
                Ok(())
            }
            Store::Postgres(pool) => {
                let look = character.appearance;
                let result = sqlx::query(
                    "INSERT INTO characters (account_id, name, class, gender, color_scheme, show_headgear, show_back) \
                     VALUES ($1, $2, $3, $4, $5, $6, $7) \
                     ON CONFLICT (account_id) DO UPDATE SET name = EXCLUDED.name, class = EXCLUDED.class, \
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
```

- [ ] **Step 5: Run tests (memory)**

Run: `cargo fmt && cargo test -p fightworld-server --lib --test store`
Expected: 3 secrets tests + the existing game-loop tests + 5 store tests pass.

- [ ] **Step 6: Run the store tests against PostgreSQL**

```bash
docker run --rm -d --name fightworld-test-db -e POSTGRES_PASSWORD=test -p 5433:5432 postgres:17-alpine
```

Wait until `docker exec fightworld-test-db pg_isready -U postgres` succeeds, then

Run: `TEST_DATABASE_URL=postgres://postgres:test@localhost:5433/postgres cargo test -p fightworld-server --test store`
Expected: 5 pass (each now also exercising PostgreSQL). Run it a second time: still 5 pass (migrations are idempotent, names are unique per run). Then `docker stop fightworld-test-db`.

- [ ] **Step 7: Commit**

```bash
git add Cargo.toml Cargo.lock crates/server
git commit -m "Add account, session and character store with PostgreSQL and memory backends"
```

---

### Task 3: Configuration and application state

**Files:**
- Create: `crates/server/src/config.rs`, `crates/server/src/oauth.rs`
- Modify: `crates/server/Cargo.toml` (via `cargo add`), `crates/server/src/lib.rs`, `crates/server/src/main.rs`, `crates/server/tests/http.rs`, `crates/server/tests/ws.rs`
- Create: `crates/server/tests/common/mod.rs`

**Interfaces:**
- Consumes: `Store` from Task 2.
- Produces:
  - `oauth::Provider { id, name, client_id, client_secret, auth_url, token_url, userinfo_url, scope, subject_field, name_fields: Vec<String> }` (`Clone`), `Provider::google(client_id, client_secret)`, `Provider::github(client_id, client_secret)`, `Provider::authorize_url(&self, redirect_uri, state, challenge) -> String`, `oauth::Identity { subject, display_name }`, `async Provider::identify(&self, http: &reqwest::Client, code, redirect_uri, verifier) -> Result<Identity, String>`
  - `config::Config { static_dir, dev_login, world_seed, database_url: Option<String>, public_url: String, providers: Vec<Provider> }`, `Config::from_env()`, `Config::for_tests()`
  - `AppState { game, store: Store, dev_login, providers: Arc<Vec<Provider>>, public_url: String, secure_cookies: bool, http: reqwest::Client }`
  - `pub async fn app(config: Config) -> Result<Router, String>`
  - test helpers in `tests/common/mod.rs`: `TestServer { http, ws }`, `start(Config) -> TestServer`, `client() -> reqwest::Client` (no redirects), `cookie_from(&Response, name) -> Option<String>`, `dev_login(&TestServer, name) -> String`, `character(name, ClassId) -> Character`, `save_character(&TestServer, cookie, &Character) -> reqwest::Response`

- [ ] **Step 1: Add dependencies**

```bash
cargo add -p fightworld-server reqwest --features json,form
```

If cargo says a feature does not exist, drop it (in some versions form bodies need no feature) and keep TLS enabled by default features.

- [ ] **Step 2: Write the failing tests**

File: `crates/server/tests/common/mod.rs`

```rust
#![allow(dead_code)]

use fightworld_protocol::{Appearance, Character, ClassId, Gender};
use fightworld_server::config::Config;

pub struct TestServer {
    pub http: String,
    pub ws: String,
}

pub async fn start(config: Config) -> TestServer {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let router = fightworld_server::app(config).await.unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    TestServer { http: format!("http://{addr}"), ws: format!("ws://{addr}/ws") }
}

/// An HTTP client that reports redirects instead of following them.
pub fn client() -> reqwest::Client {
    reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).build().unwrap()
}

/// The `name=value` pair of a cookie set by a response.
pub fn cookie_from(response: &reqwest::Response, name: &str) -> Option<String> {
    let prefix = format!("{name}=");
    response
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .filter_map(|value| value.split(';').next())
        .find(|pair| pair.starts_with(&prefix))
        .map(str::to_string)
}

pub async fn dev_login(server: &TestServer, name: &str) -> String {
    let response = client()
        .post(format!("{}/auth/dev", server.http))
        .json(&serde_json::json!({ "name": name }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 204);
    cookie_from(&response, "fw_session").expect("session cookie")
}

pub fn character(name: &str, class: ClassId) -> Character {
    Character {
        name: name.to_string(),
        gender: Gender::They,
        appearance: Appearance { class, color_scheme: 0, show_headgear: true, show_back: true },
    }
}

pub async fn save_character(server: &TestServer, cookie: &str, character: &Character) -> reqwest::Response {
    client()
        .put(format!("{}/api/character", server.http))
        .header("cookie", cookie)
        .json(character)
        .send()
        .await
        .unwrap()
}
```

File: `crates/server/tests/http.rs`

```rust
mod common;

use fightworld_server::config::Config;

#[tokio::test]
async fn healthz_returns_ok() {
    let server = common::start(Config::for_tests()).await;
    let response = common::client().get(format!("{}/healthz", server.http)).send().await.unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(response.text().await.unwrap(), "ok");
}

#[tokio::test]
async fn unknown_path_serves_index_html() {
    let dir = std::env::temp_dir().join("fightworld-http-test-index");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("index.html"), "<h1>FightWorld</h1>").unwrap();
    let server = common::start(Config { static_dir: dir, ..Config::for_tests() }).await;
    let response = common::client().get(format!("{}/some/client/route", server.http)).send().await.unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(response.text().await.unwrap(), "<h1>FightWorld</h1>");
}

#[tokio::test]
async fn an_unreachable_database_is_a_startup_error_not_a_panic() {
    let config = Config { database_url: Some("postgres://nobody@127.0.0.1:1/none".into()), ..Config::for_tests() };
    let error = fightworld_server::app(config).await.err().expect("startup must fail");
    assert!(error.contains("database"), "{error}");
}
```

In `crates/server/tests/ws.rs`, replace the two `start_server*` functions with

```rust
async fn start_server(dev_login: bool) -> String {
    start_server_with(dev_login, None).await
}

async fn start_server_with(dev_login: bool, world_seed: Option<u64>) -> String {
    let config = fightworld_server::config::Config { dev_login, world_seed, ..fightworld_server::config::Config::for_tests() };
    common::start(config).await.ws
}
```

add `mod common;` at the top, and remove the now-unused `Config`/`app` import.

Run: `cargo test -p fightworld-server --test http`
Expected: compile errors, `fightworld_server::config` not found.

- [ ] **Step 3: Implement**

File: `crates/server/src/oauth.rs`

```rust
use reqwest::header::{ACCEPT, USER_AGENT};
use serde_json::Value;

/// One OAuth 2.0 identity provider, described by data so a new one is configuration
/// plus, at most, a field name.
#[derive(Clone, Debug)]
pub struct Provider {
    /// Used in URLs: `/auth/<id>/login`.
    pub id: String,
    /// Shown on the sign-in button.
    pub name: String,
    pub client_id: String,
    pub client_secret: String,
    pub auth_url: String,
    pub token_url: String,
    pub userinfo_url: String,
    pub scope: String,
    /// JSON field of the user info response that identifies the user for good.
    pub subject_field: String,
    /// Fields to try, in order, for a display name.
    pub name_fields: Vec<String>,
}

/// Who the provider says the user is.
#[derive(Debug, PartialEq)]
pub struct Identity {
    pub subject: String,
    pub display_name: String,
}

impl Provider {
    pub fn google(client_id: String, client_secret: String) -> Self {
        Self {
            id: "google".into(),
            name: "Google".into(),
            client_id,
            client_secret,
            auth_url: "https://accounts.google.com/o/oauth2/v2/auth".into(),
            token_url: "https://oauth2.googleapis.com/token".into(),
            userinfo_url: "https://openidconnect.googleapis.com/v1/userinfo".into(),
            scope: "openid profile".into(),
            subject_field: "sub".into(),
            name_fields: vec!["name".into()],
        }
    }

    pub fn github(client_id: String, client_secret: String) -> Self {
        Self {
            id: "github".into(),
            name: "GitHub".into(),
            client_id,
            client_secret,
            auth_url: "https://github.com/login/oauth/authorize".into(),
            token_url: "https://github.com/login/oauth/access_token".into(),
            userinfo_url: "https://api.github.com/user".into(),
            scope: "read:user".into(),
            subject_field: "id".into(),
            name_fields: vec!["name".into(), "login".into()],
        }
    }

    /// Where to send the browser to start signing in.
    pub fn authorize_url(&self, redirect_uri: &str, state: &str, challenge: &str) -> String {
        let params = [
            ("response_type", "code"),
            ("client_id", self.client_id.as_str()),
            ("redirect_uri", redirect_uri),
            ("scope", self.scope.as_str()),
            ("state", state),
            ("code_challenge", challenge),
            ("code_challenge_method", "S256"),
        ];
        match reqwest::Url::parse_with_params(&self.auth_url, params) {
            Ok(url) => url.to_string(),
            Err(_) => self.auth_url.clone(),
        }
    }

    /// Exchanges the authorization code and asks the provider who the user is.
    /// Errors are descriptions for the server log; they never contain secrets.
    pub async fn identify(&self, http: &reqwest::Client, code: &str, redirect_uri: &str, verifier: &str) -> Result<Identity, String> {
        let form = [
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect_uri),
            ("client_id", self.client_id.as_str()),
            ("client_secret", self.client_secret.as_str()),
            ("code_verifier", verifier),
        ];
        let token: Value = http
            .post(&self.token_url)
            .header(ACCEPT, "application/json")
            .form(&form)
            .send()
            .await
            .and_then(|response| response.error_for_status())
            .map_err(|e| format!("token request failed: {}", e.without_url()))?
            .json()
            .await
            .map_err(|e| format!("token response was not JSON: {}", e.without_url()))?;
        let access_token = token["access_token"].as_str().ok_or("token response had no access_token")?;

        let user: Value = http
            .get(&self.userinfo_url)
            .bearer_auth(access_token)
            .header(ACCEPT, "application/json")
            .header(USER_AGENT, "fightworld")
            .send()
            .await
            .and_then(|response| response.error_for_status())
            .map_err(|e| format!("user info request failed: {}", e.without_url()))?
            .json()
            .await
            .map_err(|e| format!("user info was not JSON: {}", e.without_url()))?;

        let subject = match &user[self.subject_field.as_str()] {
            Value::String(s) if !s.is_empty() => s.clone(),
            Value::Number(n) => n.to_string(),
            _ => return Err("user info had no subject".into()),
        };
        let display_name = self
            .name_fields
            .iter()
            .filter_map(|field| user[field.as_str()].as_str())
            .find(|name| !name.trim().is_empty())
            .unwrap_or("Adventurer")
            .to_string();
        Ok(Identity { subject, display_name })
    }
}
```

File: `crates/server/src/config.rs`

```rust
use std::path::PathBuf;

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
}

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.trim().is_empty())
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
            static_dir: PathBuf::from(env("STATIC_DIR").unwrap_or_else(|| "client/dist".into())),
            dev_login: env("DEV_LOGIN").is_some_and(|v| v == "true"),
            world_seed: Some(env("WORLD_SEED").and_then(|s| s.parse().ok()).unwrap_or(1)),
            database_url: env("DATABASE_URL"),
            public_url: env("PUBLIC_URL").unwrap_or_else(|| "http://localhost:8080".into()).trim_end_matches('/').to_string(),
            providers,
        }
    }

    /// Dev login on, empty flat world, in-memory store, no providers.
    pub fn for_tests() -> Self {
        Self {
            static_dir: std::env::temp_dir(),
            dev_login: true,
            world_seed: None,
            database_url: None,
            public_url: "http://localhost:8080".into(),
            providers: Vec::new(),
        }
    }
}
```

File: `crates/server/src/lib.rs`

```rust
use std::sync::Arc;

use axum::Router;
use axum::routing::get;
use fightworld_game::map::{WORLD_RADIUS, WorldMap};
use tokio::sync::mpsc;
use tower_http::services::{ServeDir, ServeFile};

use crate::config::Config;
use crate::oauth::Provider;
use crate::store::Store;

pub mod config;
pub mod game_loop;
pub mod oauth;
pub mod secrets;
pub mod store;
pub mod ws;

#[derive(Clone)]
pub struct AppState {
    pub game: mpsc::Sender<game_loop::Command>,
    pub store: Store,
    pub dev_login: bool,
    pub providers: Arc<Vec<Provider>>,
    pub public_url: String,
    /// Cookies get the `Secure` attribute when the site is served over HTTPS.
    pub secure_cookies: bool,
    pub http: reqwest::Client,
}

/// Connects the store, starts the game loop and builds the router.
pub async fn app(config: Config) -> Result<Router, String> {
    let store = match &config.database_url {
        Some(url) => Store::postgres(url).await.map_err(|error| format!("database: {error:?}"))?,
        None => {
            tracing::warn!("DATABASE_URL is not set: accounts and characters live in memory and are lost on restart");
            Store::memory()
        }
    };
    let map = match config.world_seed {
        Some(seed) => WorldMap::generate(seed),
        None => WorldMap::empty(WORLD_RADIUS),
    };
    let state = AppState {
        game: game_loop::spawn_game(map),
        store,
        dev_login: config.dev_login,
        providers: Arc::new(config.providers),
        secure_cookies: config.public_url.starts_with("https://"),
        public_url: config.public_url,
        http: reqwest::Client::new(),
    };
    let index = config.static_dir.join("index.html");
    Ok(Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/ws", get(ws::ws_handler))
        .fallback_service(ServeDir::new(&config.static_dir).fallback(ServeFile::new(index)))
        .with_state(state))
}
```

File: `crates/server/src/main.rs`

```rust
use std::net::SocketAddr;

use fightworld_server::app;
use fightworld_server::config::Config;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    let port: u16 = std::env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8080);
    let config = Config::from_env();
    let providers: Vec<&str> = config.providers.iter().map(|p| p.id.as_str()).collect();
    tracing::info!(
        "dev_login={}, world_seed={:?}, database={}, public_url={}, providers={providers:?}",
        config.dev_login,
        config.world_seed,
        config.database_url.is_some(),
        config.public_url
    );
    let router = match app(config).await {
        Ok(router) => router,
        Err(error) => {
            tracing::error!("could not start: {error}");
            std::process::exit(1);
        }
    };
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    let listener = tokio::net::TcpListener::bind(addr).await.expect("bind port");
    tracing::info!("listening on {addr}");
    axum::serve(listener, router)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .expect("server error");
}
```

- [ ] **Step 4: Run tests**

Run: `cargo fmt && cargo test -p fightworld-server && cargo clippy --workspace --all-targets -- -D warnings`
Expected: http 3 pass, ws 7 pass (still using `Hello`), store 5, lib tests pass. The database test must finish within a few seconds; if it hangs, add `.acquire_timeout(std::time::Duration::from_secs(5))` to `PgPoolOptions` in `store.rs`.

- [ ] **Step 5: Commit**

```bash
git add Cargo.toml Cargo.lock crates/server
git commit -m "Add configuration, OAuth provider definitions and shared app state"
```

---

### Task 4: Sign-in routes and sessions

**Files:**
- Create: `crates/server/src/auth.rs`
- Modify: `crates/server/src/lib.rs`, `crates/game/src/world.rs`
- Test: `crates/server/tests/auth.rs`

**Interfaces:**
- Consumes: `Store`, `Provider`, `secrets`, `AppState`, test helpers.
- Produces:
  - `fightworld_game::world::clean_name(&str) -> String` (control characters removed, trimmed, at most 16 characters, may be empty); `sanitize_name` is defined through it.
  - `auth::{SESSION_COOKIE = "fw_session", cookie_value(&HeaderMap, name) -> Option<String>, async current_account(&AppState, &HeaderMap) -> Result<Option<Account>, StoreError>, routes() -> Router<AppState>}`
  - Routes: `GET /auth/providers` → `Vec<ProviderInfo>` (configured providers, then `{id: "dev", name: "Dev login"}` when enabled); `POST /auth/dev {name}` → 204 + session cookie (404 when disabled, 400 for an empty name); `POST /auth/logout` → 204, session deleted, cookie cleared; `GET /auth/{provider}/login` → 303 to the provider with `fw_oauth` cookie; `GET /auth/{provider}/callback` → 303 to `/` with a session cookie, or to `/?auth_error=denied|state|provider|server`.

- [ ] **Step 1: Write the failing tests**

File: `crates/server/tests/auth.rs`

```rust
mod common;

use std::sync::{Arc, Mutex};

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Form, Json, Router};
use common::{TestServer, client, cookie_from};
use fightworld_protocol::ProviderInfo;
use fightworld_server::config::Config;
use fightworld_server::oauth::Provider;
use fightworld_server::secrets::pkce_challenge;
use serde_json::{Value, json};

/// A stand-in identity provider: accepts the code "good-code" and records the PKCE verifier.
#[derive(Clone, Default)]
struct Mock {
    verifier: Arc<Mutex<Option<String>>>,
}

async fn mock_token(State(mock): State<Mock>, Form(form): Form<Vec<(String, String)>>) -> Result<Json<Value>, StatusCode> {
    let get = |key: &str| form.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone());
    if get("code").as_deref() != Some("good-code") || get("client_secret").as_deref() != Some("mock-secret") {
        return Err(StatusCode::BAD_REQUEST);
    }
    *mock.verifier.lock().unwrap() = get("code_verifier");
    Ok(Json(json!({ "access_token": "mock-access" })))
}

async fn mock_userinfo(headers: axum::http::HeaderMap) -> Result<Json<Value>, StatusCode> {
    if headers.get("authorization").and_then(|v| v.to_str().ok()) != Some("Bearer mock-access") {
        return Err(StatusCode::UNAUTHORIZED);
    }
    Ok(Json(json!({ "id": 4242, "name": null, "login": "ada-l" })))
}

async fn start_with_mock() -> (TestServer, Mock) {
    let mock = Mock::default();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let router = Router::new().route("/token", post(mock_token)).route("/userinfo", get(mock_userinfo)).with_state(mock.clone());
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });

    let provider = Provider {
        id: "mock".into(),
        name: "Mock".into(),
        client_id: "mock-client".into(),
        client_secret: "mock-secret".into(),
        auth_url: format!("{base}/authorize"),
        token_url: format!("{base}/token"),
        userinfo_url: format!("{base}/userinfo"),
        scope: "profile".into(),
        subject_field: "id".into(),
        name_fields: vec!["name".into(), "login".into()],
    };
    let server = common::start(Config { providers: vec![provider], dev_login: false, ..Config::for_tests() }).await;
    (server, mock)
}

/// Starts a sign-in and returns (state, code_challenge, oauth cookie).
async fn begin_login(server: &TestServer) -> (String, String, String) {
    let response = client().get(format!("{}/auth/mock/login", server.http)).send().await.unwrap();
    assert_eq!(response.status(), 303);
    let location = reqwest::Url::parse(response.headers()["location"].to_str().unwrap()).unwrap();
    let param = |key: &str| location.query_pairs().find(|(k, _)| k == key).map(|(_, v)| v.to_string()).unwrap();
    assert!(location.as_str().contains("/authorize?"));
    assert_eq!(param("client_id"), "mock-client");
    assert_eq!(param("redirect_uri"), "http://localhost:8080/auth/mock/callback");
    assert_eq!(param("code_challenge_method"), "S256");
    let set_cookie = response.headers()["set-cookie"].to_str().unwrap().to_string();
    assert!(set_cookie.contains("HttpOnly") && set_cookie.contains("SameSite=Lax"));
    (param("state"), param("code_challenge"), cookie_from(&response, "fw_oauth").unwrap())
}

async fn callback(server: &TestServer, query: &str, cookie: Option<&str>) -> reqwest::Response {
    let mut request = client().get(format!("{}/auth/mock/callback?{query}", server.http));
    if let Some(cookie) = cookie {
        request = request.header("cookie", cookie);
    }
    request.send().await.unwrap()
}

fn location(response: &reqwest::Response) -> &str {
    response.headers()["location"].to_str().unwrap()
}

async fn me(server: &TestServer, cookie: &str) -> reqwest::Response {
    client().get(format!("{}/api/me", server.http)).header("cookie", cookie).send().await.unwrap()
}

#[tokio::test]
async fn providers_lists_configured_ones_and_dev_only_when_enabled() {
    let (server, _) = start_with_mock().await;
    let listed: Vec<ProviderInfo> = client().get(format!("{}/auth/providers", server.http)).send().await.unwrap().json().await.unwrap();
    assert_eq!(listed, vec![ProviderInfo { id: "mock".into(), name: "Mock".into() }]);

    let dev = common::start(Config::for_tests()).await;
    let listed: Vec<ProviderInfo> = client().get(format!("{}/auth/providers", dev.http)).send().await.unwrap().json().await.unwrap();
    assert_eq!(listed, vec![ProviderInfo { id: "dev".into(), name: "Dev login".into() }]);
}

#[tokio::test]
async fn oauth_sign_in_creates_a_session() {
    let (server, mock) = start_with_mock().await;
    let (state, challenge, oauth_cookie) = begin_login(&server).await;
    let response = callback(&server, &format!("code=good-code&state={state}"), Some(&oauth_cookie)).await;
    assert_eq!(response.status(), 303);
    assert_eq!(location(&response), "/");
    let session = cookie_from(&response, "fw_session").expect("session cookie");

    // The verifier sent to the provider matches the challenge from the first step.
    let verifier = mock.verifier.lock().unwrap().clone().expect("verifier was sent");
    assert_eq!(pkce_challenge(&verifier), challenge);

    let body: Value = me(&server, &session).await.json().await.unwrap();
    assert_eq!(body["display_name"], "ada-l");
    assert_eq!(body["provider"], "mock");
    assert_eq!(body["character"], Value::Null);
}

#[tokio::test]
async fn signing_in_again_reaches_the_same_account() {
    let (server, _) = start_with_mock().await;
    let mut sessions = Vec::new();
    for _ in 0..2 {
        let (state, _, oauth_cookie) = begin_login(&server).await;
        let response = callback(&server, &format!("code=good-code&state={state}"), Some(&oauth_cookie)).await;
        sessions.push(cookie_from(&response, "fw_session").unwrap());
    }
    assert_ne!(sessions[0], sessions[1]);
    let saved = common::save_character(&server, &sessions[0], &common::character("Ada", fightworld_protocol::ClassId::Mage)).await;
    assert_eq!(saved.status(), 204);
    let body: Value = me(&server, &sessions[1]).await.json().await.unwrap();
    assert_eq!(body["character"]["name"], "Ada");
}

#[tokio::test]
async fn callback_rejects_a_wrong_state() {
    let (server, _) = start_with_mock().await;
    let (_, _, oauth_cookie) = begin_login(&server).await;
    let response = callback(&server, "code=good-code&state=forged", Some(&oauth_cookie)).await;
    assert_eq!(location(&response), "/?auth_error=state");
    assert!(cookie_from(&response, "fw_session").is_none());
}

#[tokio::test]
async fn callback_without_the_state_cookie_is_rejected() {
    let (server, _) = start_with_mock().await;
    let (state, _, _) = begin_login(&server).await;
    let response = callback(&server, &format!("code=good-code&state={state}"), None).await;
    assert_eq!(location(&response), "/?auth_error=state");
    assert!(cookie_from(&response, "fw_session").is_none());
}

#[tokio::test]
async fn provider_denial_creates_no_session() {
    let (server, _) = start_with_mock().await;
    let (state, _, oauth_cookie) = begin_login(&server).await;
    let response = callback(&server, &format!("error=access_denied&state={state}"), Some(&oauth_cookie)).await;
    assert_eq!(location(&response), "/?auth_error=denied");
    assert!(cookie_from(&response, "fw_session").is_none());
}

#[tokio::test]
async fn token_failure_is_reported() {
    let (server, _) = start_with_mock().await;
    let (state, _, oauth_cookie) = begin_login(&server).await;
    let response = callback(&server, &format!("code=bad-code&state={state}"), Some(&oauth_cookie)).await;
    assert_eq!(location(&response), "/?auth_error=provider");
    assert!(cookie_from(&response, "fw_session").is_none());
}

#[tokio::test]
async fn unknown_provider_is_not_found() {
    let (server, _) = start_with_mock().await;
    assert_eq!(client().get(format!("{}/auth/nope/login", server.http)).send().await.unwrap().status(), 404);
    assert_eq!(client().get(format!("{}/auth/nope/callback?code=x&state=y", server.http)).send().await.unwrap().status(), 404);
}

#[tokio::test]
async fn dev_login_works_only_when_enabled() {
    let (disabled, _) = start_with_mock().await;
    let response = client().post(format!("{}/auth/dev", disabled.http)).json(&json!({ "name": "Ada" })).send().await.unwrap();
    assert_eq!(response.status(), 404);

    let enabled = common::start(Config::for_tests()).await;
    let session = common::dev_login(&enabled, "Ada").await;
    let body: Value = me(&enabled, &session).await.json().await.unwrap();
    assert_eq!(body["display_name"], "Ada");
    assert_eq!(body["provider"], "dev");
    // The same dev name is the same account, whatever its case.
    let again = common::dev_login(&enabled, "ADA").await;
    common::save_character(&enabled, &session, &common::character("Hero", fightworld_protocol::ClassId::Knight)).await;
    let body: Value = me(&enabled, &again).await.json().await.unwrap();
    assert_eq!(body["character"]["name"], "Hero");

    let empty = client().post(format!("{}/auth/dev", enabled.http)).json(&json!({ "name": " \t " })).send().await.unwrap();
    assert_eq!(empty.status(), 400);
}

#[tokio::test]
async fn logout_ends_the_session() {
    let server = common::start(Config::for_tests()).await;
    let session = common::dev_login(&server, "Ada").await;
    let response = client().post(format!("{}/auth/logout", server.http)).header("cookie", &session).send().await.unwrap();
    assert_eq!(response.status(), 204);
    assert!(response.headers()["set-cookie"].to_str().unwrap().contains("Max-Age=0"));
    assert_eq!(me(&server, &session).await.status(), 401);
}
```

Run: `cargo test -p fightworld-server --test auth`
Expected: every test fails (404 for the auth routes; `/api/me` arrives in Task 5, so tests that call it stay red until then).

- [ ] **Step 2: Implement**

In `crates/game/src/world.rs`, replace `sanitize_name` with

```rust
/// Control characters removed, trimmed, at most 16 characters. May be empty.
pub fn clean_name(raw: &str) -> String {
    let cleaned: String = raw.chars().filter(|c| !c.is_control()).collect();
    cleaned.trim().chars().take(MAX_NAME_CHARS).collect()
}

pub fn sanitize_name(raw: &str) -> String {
    let name = clean_name(raw);
    if name.is_empty() { "Adventurer".to_string() } else { name }
}
```

File: `crates/server/src/auth.rs`

```rust
use std::collections::HashMap;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{AppendHeaders, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use fightworld_game::world::clean_name;
use fightworld_protocol::ProviderInfo;
use serde::Deserialize;

use crate::AppState;
use crate::oauth::Provider;
use crate::secrets::{pkce_challenge, random_token};
use crate::store::{Account, SESSION_SECONDS, StoreError};

pub const SESSION_COOKIE: &str = "fw_session";
/// Holds `<state>.<pkce verifier>` between the redirect to the provider and its callback.
const OAUTH_COOKIE: &str = "fw_oauth";
const OAUTH_SECONDS: i64 = 600;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/auth/providers", get(providers))
        .route("/auth/dev", post(dev_login))
        .route("/auth/logout", post(logout))
        .route("/auth/{provider}/login", get(login))
        .route("/auth/{provider}/callback", get(callback))
}

/// The value of a cookie in the request, if present.
pub fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| value.to_string())
}

fn cookie(state: &AppState, name: &str, value: &str, path: &str, max_age: i64) -> String {
    let secure = if state.secure_cookies { "; Secure" } else { "" };
    format!("{name}={value}; Path={path}; Max-Age={max_age}; HttpOnly; SameSite=Lax{secure}")
}

/// The account the request's session cookie belongs to.
pub async fn current_account(state: &AppState, headers: &HeaderMap) -> Result<Option<Account>, StoreError> {
    match cookie_value(headers, SESSION_COOKIE) {
        Some(token) => state.store.account_for_session(&token).await,
        None => Ok(None),
    }
}

async fn providers(State(state): State<AppState>) -> Json<Vec<ProviderInfo>> {
    let mut list: Vec<ProviderInfo> =
        state.providers.iter().map(|p| ProviderInfo { id: p.id.clone(), name: p.name.clone() }).collect();
    if state.dev_login {
        list.push(ProviderInfo { id: "dev".into(), name: "Dev login".into() });
    }
    Json(list)
}

/// Creates a session and returns the Set-Cookie value for it.
async fn start_session(state: &AppState, provider: &str, subject: &str, display_name: &str) -> Result<String, StoreError> {
    let account = state.store.upsert_account(provider, subject, display_name).await?;
    let token = state.store.create_session(account.id).await?;
    Ok(cookie(state, SESSION_COOKIE, &token, "/", SESSION_SECONDS))
}

#[derive(Deserialize)]
struct DevLogin {
    name: String,
}

async fn dev_login(State(state): State<AppState>, Json(body): Json<DevLogin>) -> Response {
    if !state.dev_login {
        return StatusCode::NOT_FOUND.into_response();
    }
    let name = clean_name(&body.name);
    if name.is_empty() {
        return (StatusCode::BAD_REQUEST, "A name is required.").into_response();
    }
    match start_session(&state, "dev", &name.to_lowercase(), &name).await {
        Ok(session) => (StatusCode::NO_CONTENT, [(header::SET_COOKIE, session)]).into_response(),
        Err(error) => {
            tracing::error!("dev login failed: {error:?}");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

async fn logout(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Some(token) = cookie_value(&headers, SESSION_COOKIE)
        && let Err(error) = state.store.delete_session(&token).await
    {
        tracing::error!("logout failed: {error:?}");
    }
    (StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie(&state, SESSION_COOKIE, "", "/", 0))]).into_response()
}

fn find_provider<'a>(state: &'a AppState, id: &str) -> Option<&'a Provider> {
    state.providers.iter().find(|p| p.id == id)
}

fn redirect_uri(state: &AppState, provider: &Provider) -> String {
    format!("{}/auth/{}/callback", state.public_url, provider.id)
}

async fn login(State(state): State<AppState>, Path(id): Path<String>) -> Response {
    let Some(provider) = find_provider(&state, &id) else { return StatusCode::NOT_FOUND.into_response() };
    let (oauth_state, verifier) = (random_token(), random_token());
    let url = provider.authorize_url(&redirect_uri(&state, provider), &oauth_state, &pkce_challenge(&verifier));
    let pending = cookie(&state, OAUTH_COOKIE, &format!("{oauth_state}.{verifier}"), "/auth", OAUTH_SECONDS);
    ([(header::SET_COOKIE, pending)], Redirect::to(&url)).into_response()
}

async fn callback(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(params): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    let Some(provider) = find_provider(&state, &id) else { return StatusCode::NOT_FOUND.into_response() };
    // Whatever happens, the pending sign-in is over.
    let clear = cookie(&state, OAUTH_COOKIE, "", "/auth", 0);
    let fail = |code: &str| ([(header::SET_COOKIE, clear.clone())], Redirect::to(&format!("/?auth_error={code}"))).into_response();

    if params.contains_key("error") {
        return fail("denied");
    }
    let (Some(code), Some(returned_state)) = (params.get("code"), params.get("state")) else { return fail("state") };
    let Some(pending) = cookie_value(&headers, OAUTH_COOKIE) else { return fail("state") };
    let Some((expected_state, verifier)) = pending.split_once('.') else { return fail("state") };
    if expected_state != returned_state {
        return fail("state");
    }

    let identity = match provider.identify(&state.http, code, &redirect_uri(&state, provider), verifier).await {
        Ok(identity) => identity,
        Err(error) => {
            tracing::warn!("sign-in with {} failed: {error}", provider.id);
            return fail("provider");
        }
    };
    let display_name = match clean_name(&identity.display_name) {
        name if name.is_empty() => "Adventurer".to_string(),
        name => name,
    };
    match start_session(&state, &provider.id, &identity.subject, &display_name).await {
        Ok(session) => {
            (AppendHeaders([(header::SET_COOKIE, session), (header::SET_COOKIE, clear)]), Redirect::to("/")).into_response()
        }
        Err(error) => {
            tracing::error!("could not start a session: {error:?}");
            fail("server")
        }
    }
}
```

In `crates/server/src/lib.rs` add `pub mod auth;` and `.merge(auth::routes())` before `.fallback_service(…)`.

- [ ] **Step 3: Run tests**

Run: `cargo fmt && cargo test -p fightworld-server --test auth`
Expected: `callback_rejects_a_wrong_state`, `callback_without_the_state_cookie_is_rejected`, `provider_denial_creates_no_session`, `token_failure_is_reported`, `unknown_provider_is_not_found` and `providers_lists_configured_ones_and_dev_only_when_enabled` pass; the four tests that call `/api/me` or `/api/character` still fail with 404/200-HTML. That is the expected state at the end of this task; Task 5 turns them green.

- [ ] **Step 4: Commit**

```bash
git add crates
git commit -m "Add OAuth sign-in, dev login, logout and cookie sessions"
```

---

### Task 5: Account and character API

**Files:**
- Create: `crates/server/src/api.rs`
- Modify: `crates/server/src/lib.rs`
- Test: `crates/server/tests/api.rs`

**Interfaces:**
- Consumes: `auth::current_account`, `Store`, `clean_name`, `Character`, `COLOR_SCHEMES`, `Me`.
- Produces:
  - `api::{routes() -> Router<AppState>, validate_character(Character) -> Result<Character, &'static str>}`
  - `GET /api/me` → 200 `Me` or 401 `{"error": …}`
  - `PUT /api/character` (body `Character`) → 204; 400 `{"error"}` for an invalid name or colour scheme; 409 `{"error": "That name is taken."}`; 401 without a session.

- [ ] **Step 1: Write the failing tests**

File: `crates/server/tests/api.rs`

```rust
mod common;

use common::{character, client, dev_login, save_character};
use fightworld_protocol::{Character, ClassId, Me};
use fightworld_server::config::Config;
use serde_json::Value;

async fn me(server: &common::TestServer, cookie: &str) -> Me {
    client().get(format!("{}/api/me", server.http)).header("cookie", cookie).send().await.unwrap().json().await.unwrap()
}

#[tokio::test]
async fn me_requires_a_session() {
    let server = common::start(Config::for_tests()).await;
    let response = client().get(format!("{}/api/me", server.http)).send().await.unwrap();
    assert_eq!(response.status(), 401);
    assert!(response.json::<Value>().await.unwrap()["error"].is_string());
    let forged = client().get(format!("{}/api/me", server.http)).header("cookie", "fw_session=forged").send().await.unwrap();
    assert_eq!(forged.status(), 401);
    let unauthorised = save_character(&server, "fw_session=forged", &character("Ada", ClassId::Mage)).await;
    assert_eq!(unauthorised.status(), 401);
}

#[tokio::test]
async fn a_character_can_be_created_and_rerolled() {
    let server = common::start(Config::for_tests()).await;
    let cookie = dev_login(&server, "ada").await;
    assert_eq!(me(&server, &cookie).await.character, None);

    let mut first = character("  Ada\u{7} ", ClassId::Mage);
    first.appearance.color_scheme = 3;
    first.appearance.show_back = false;
    assert_eq!(save_character(&server, &cookie, &first).await.status(), 204);
    let saved = me(&server, &cookie).await.character.unwrap();
    assert_eq!(saved, Character { name: "Ada".into(), ..first });

    let second = character("Grog", ClassId::Barbarian);
    assert_eq!(save_character(&server, &cookie, &second).await.status(), 204);
    assert_eq!(me(&server, &cookie).await.character, Some(second));
}

#[tokio::test]
async fn invalid_characters_are_rejected() {
    let server = common::start(Config::for_tests()).await;
    let cookie = dev_login(&server, "ada").await;
    for name in ["", "A", " \t\n ", "\u{7}\u{8}"] {
        let response = save_character(&server, &cookie, &character(name, ClassId::Mage)).await;
        assert_eq!(response.status(), 400, "name {name:?}");
        assert!(response.json::<Value>().await.unwrap()["error"].is_string());
    }
    let mut odd = character("Ada", ClassId::Mage);
    odd.appearance.color_scheme = 4;
    assert_eq!(save_character(&server, &cookie, &odd).await.status(), 400);
    assert_eq!(me(&server, &cookie).await.character, None);

    // Over-long names are shortened rather than refused.
    let long = character("Abcdefghijklmnopqrstuvwxyz", ClassId::Mage);
    assert_eq!(save_character(&server, &cookie, &long).await.status(), 204);
    assert_eq!(me(&server, &cookie).await.character.unwrap().name, "Abcdefghijklmnop");
}

#[tokio::test]
async fn names_are_unique_ignoring_case() {
    let server = common::start(Config::for_tests()).await;
    let ada = dev_login(&server, "ada").await;
    let bo = dev_login(&server, "bo").await;
    assert_eq!(save_character(&server, &ada, &character("Hero", ClassId::Knight)).await.status(), 204);
    let response = save_character(&server, &bo, &character("hERO", ClassId::Rogue)).await;
    assert_eq!(response.status(), 409);
    assert_eq!(response.json::<Value>().await.unwrap()["error"], "That name is taken.");
    assert_eq!(me(&server, &bo).await.character, None);
}

#[tokio::test]
async fn an_unknown_class_is_refused() {
    let server = common::start(Config::for_tests()).await;
    let cookie = dev_login(&server, "ada").await;
    let body = serde_json::json!({
        "name": "Ada", "gender": "She",
        "appearance": { "class": "Wizard", "color_scheme": 0, "show_headgear": true, "show_back": true }
    });
    let response = client().put(format!("{}/api/character", server.http)).header("cookie", &cookie).json(&body).send().await.unwrap();
    assert!(response.status().is_client_error());
    assert_eq!(me(&server, &cookie).await.character, None);
}
```

Run: `cargo test -p fightworld-server --test api`
Expected: all fail (the routes do not exist).

- [ ] **Step 2: Implement**

File: `crates/server/src/api.rs`

```rust
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, put};
use axum::{Json, Router};
use fightworld_game::world::clean_name;
use fightworld_protocol::{COLOR_SCHEMES, Character, Me};
use serde_json::json;

use crate::AppState;
use crate::auth::current_account;
use crate::store::{Account, StoreError};

pub fn routes() -> Router<AppState> {
    Router::new().route("/api/me", get(me)).route("/api/character", put(save_character))
}

/// An error the client can show: a status and a sentence.
struct ApiError(StatusCode, &'static str);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}

impl From<StoreError> for ApiError {
    fn from(error: StoreError) -> Self {
        match error {
            StoreError::NameTaken => ApiError(StatusCode::CONFLICT, "That name is taken."),
            StoreError::Backend(detail) => {
                tracing::error!("store error: {detail}");
                ApiError(StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong on the server.")
            }
        }
    }
}

async fn require_account(state: &AppState, headers: &HeaderMap) -> Result<Account, ApiError> {
    current_account(state, headers).await?.ok_or(ApiError(StatusCode::UNAUTHORIZED, "Sign in first."))
}

/// Cleans the name and checks the look. The returned character is safe to store.
pub fn validate_character(mut character: Character) -> Result<Character, &'static str> {
    character.name = clean_name(&character.name);
    if character.name.chars().count() < 2 {
        return Err("Names need at least 2 characters.");
    }
    if character.appearance.color_scheme >= COLOR_SCHEMES {
        return Err("Unknown colour scheme.");
    }
    Ok(character)
}

async fn me(State(state): State<AppState>, headers: HeaderMap) -> Result<Json<Me>, ApiError> {
    let account = require_account(&state, &headers).await?;
    let character = state.store.character(account.id).await?;
    Ok(Json(Me { display_name: account.display_name, provider: account.provider, character }))
}

async fn save_character(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(character): Json<Character>,
) -> Result<StatusCode, ApiError> {
    let account = require_account(&state, &headers).await?;
    let character = validate_character(character).map_err(|reason| ApiError(StatusCode::BAD_REQUEST, reason))?;
    state.store.save_character(account.id, &character).await?;
    Ok(StatusCode::NO_CONTENT)
}
```

In `crates/server/src/lib.rs` add `pub mod api;` and `.merge(api::routes())`.

- [ ] **Step 3: Run tests**

Run: `cargo fmt && cargo test -p fightworld-server --test api --test auth && cargo clippy --workspace --all-targets -- -D warnings`
Expected: api 5 pass, auth 10 pass.

- [ ] **Step 4: Commit**

```bash
git add crates/server
git commit -m "Add account and character API"
```

---

### Task 6: Authenticated WebSocket

**Files:**
- Modify: `crates/protocol/src/lib.rs`, `crates/server/src/ws.rs`, `crates/server/src/game_loop.rs`
- Test: `crates/server/tests/ws.rs` (rewritten)

**Interfaces:**
- Consumes: `auth::current_account`, `Store::character`, `Character`.
- Produces:
  - `ClientMsg` has only `Input`; `Hello` is gone.
  - `GET /ws`: 401 without a valid session, 409 when the account has no character; otherwise upgrades and joins as the stored character.
  - `Command::Join { account_id: i64, character: Character, out, reply }`. When the account is already in the world, the older connection receives `Rejected { reason: "You signed in from another window." }` and is removed before the new one joins.

- [ ] **Step 1: Write the failing tests**

File: `crates/server/tests/ws.rs`

```rust
mod common;

use std::time::Duration;

use common::{TestServer, character, dev_login, save_character};
use fightworld_protocol::{ClassId, ClientMsg, EntityState, ServerMsg, decode, encode};
use fightworld_server::config::Config;
use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

async fn start() -> TestServer {
    common::start(Config::for_tests()).await
}

/// Opens the game socket with a session cookie. Err holds the HTTP status of a refused upgrade.
async fn open(server: &TestServer, cookie: Option<&str>) -> Result<Ws, u16> {
    let mut request = server.ws.as_str().into_client_request().unwrap();
    if let Some(cookie) = cookie {
        request.headers_mut().insert("cookie", cookie.parse().unwrap());
    }
    match connect_async(request).await {
        Ok((ws, _)) => Ok(ws),
        Err(tokio_tungstenite::tungstenite::Error::Http(response)) => Err(response.status().as_u16()),
        Err(other) => panic!("unexpected connect error: {other}"),
    }
}

async fn send(ws: &mut Ws, msg: &ClientMsg) {
    ws.send(Message::Binary(encode(msg).into())).await.unwrap();
}

/// Next decoded server message, or None if the connection closed.
async fn recv(ws: &mut Ws) -> Option<ServerMsg> {
    loop {
        let frame =
            tokio::time::timeout(Duration::from_secs(3), ws.next()).await.expect("timed out waiting for server");
        match frame {
            Some(Ok(Message::Binary(bytes))) => return Some(decode(&bytes).unwrap()),
            Some(Ok(Message::Close(_))) | Some(Err(_)) | None => return None,
            Some(Ok(_)) => continue,
        }
    }
}

/// Fails instead of hanging if the server keeps the connection open.
async fn expect_closed(ws: &mut Ws) {
    tokio::time::timeout(Duration::from_secs(3), async { while recv(ws).await.is_some() {} })
        .await
        .expect("server did not close the connection");
}

/// Signs in, creates a character named after the account, and joins. Returns (socket, entity id, cookie).
async fn join(server: &TestServer, name: &str, class: ClassId) -> (Ws, u32, String) {
    let cookie = dev_login(server, name).await;
    assert_eq!(save_character(server, &cookie, &character(name, class)).await.status(), 204);
    let (ws, id) = connect(server, &cookie).await;
    (ws, id, cookie)
}

async fn connect(server: &TestServer, cookie: &str) -> (Ws, u32) {
    let mut ws = open(server, Some(cookie)).await.expect("upgrade");
    match recv(&mut ws).await {
        Some(ServerMsg::Welcome { your_id, tick_rate, .. }) => {
            assert_eq!(tick_rate, 20);
            (ws, your_id)
        }
        other => panic!("expected Welcome, got {other:?}"),
    }
}

/// Reads until a snapshot satisfies `pred`, returning (last_input_seq, entities).
async fn snapshot_where(ws: &mut Ws, pred: impl Fn(u32, &[EntityState]) -> bool) -> (u32, Vec<EntityState>) {
    loop {
        if let Some(ServerMsg::Snapshot { last_input_seq, entities, .. }) = recv(ws).await
            && pred(last_input_seq, &entities)
        {
            return (last_input_seq, entities);
        }
    }
}

fn find(entities: &[EntityState], id: u32) -> &EntityState {
    entities.iter().find(|e| e.id == id).unwrap()
}

#[tokio::test]
async fn websocket_requires_a_session() {
    let server = start().await;
    assert_eq!(open(&server, None).await.err(), Some(401));
    assert_eq!(open(&server, Some("fw_session=forged")).await.err(), Some(401));
}

#[tokio::test]
async fn websocket_requires_a_character() {
    let server = start().await;
    let cookie = dev_login(&server, "ada").await;
    assert_eq!(open(&server, Some(&cookie)).await.err(), Some(409));
}

#[tokio::test]
async fn players_join_as_their_stored_character() {
    let server = start().await;
    let cookie = dev_login(&server, "ada").await;
    let mut look = character("Ada", ClassId::Mage);
    look.appearance.color_scheme = 2;
    look.appearance.show_headgear = false;
    save_character(&server, &cookie, &look).await;
    let (mut ws, id) = connect(&server, &cookie).await;
    loop {
        if let Some(ServerMsg::Spawned { info }) = recv(&mut ws).await {
            assert_eq!(info.id, id);
            assert_eq!(info.name, "Ada");
            assert_eq!(info.appearance, look.appearance);
            break;
        }
    }
}

#[tokio::test]
async fn two_clients_see_each_other_move() {
    let server = start().await;
    let (mut a, a_id, _) = join(&server, "Ada", ClassId::Knight).await;
    let (mut b, b_id, _) = join(&server, "Bob", ClassId::Mage).await;
    assert_ne!(a_id, b_id);

    let (_, before) = snapshot_where(&mut a, |_, e| e.len() == 2).await;
    let start_x = find(&before, a_id).x;

    for seq in 1..=10 {
        send(&mut a, &ClientMsg::Input { seq, move_x: 1.0, move_z: 0.0, aim_x: 1.0, aim_z: 0.0 }).await;
    }
    let (_, after) = snapshot_where(&mut a, |seq, _| seq == 10).await;
    let moved = find(&after, a_id).x - start_x;
    assert!((moved - 3.5).abs() < 1e-3, "moved {moved}");

    let (_, seen_by_b) = snapshot_where(&mut b, |_, e| (find(e, a_id).x - start_x - 3.5).abs() < 1e-3).await;
    assert_eq!(seen_by_b.len(), 2);
}

#[tokio::test]
async fn joiner_is_told_about_existing_players_and_leavers() {
    let server = start().await;
    let (mut a, a_id, _) = join(&server, "Ada", ClassId::Knight).await;
    let (mut b, b_id, _) = join(&server, "Bob", ClassId::Mage).await;

    let mut spawned = vec![];
    while spawned.len() < 2 {
        if let Some(ServerMsg::Spawned { info }) = recv(&mut b).await {
            spawned.push(info.id);
        }
    }
    spawned.sort();
    assert_eq!(spawned, vec![a_id, b_id]);

    drop(b);
    loop {
        if let Some(ServerMsg::Despawned { id }) = recv(&mut a).await {
            assert_eq!(id, b_id);
            break;
        }
    }
    snapshot_where(&mut a, |_, e| e.len() == 1).await;
}

#[tokio::test]
async fn a_second_connection_replaces_the_first() {
    let server = start().await;
    let (mut first, first_id, cookie) = join(&server, "Ada", ClassId::Knight).await;
    let (mut second, second_id) = connect(&server, &cookie).await;
    assert_ne!(first_id, second_id);

    let mut told = false;
    while let Some(msg) = recv(&mut first).await {
        if let ServerMsg::Rejected { reason } = msg {
            assert_eq!(reason, "You signed in from another window.");
            told = true;
        }
    }
    assert!(told, "the first connection was closed without an explanation");
    let (_, entities) = snapshot_where(&mut second, |_, e| e.iter().all(|s| s.id != first_id)).await;
    assert_eq!(entities.len(), 1);
}

#[tokio::test]
async fn garbage_frame_disconnects_only_that_client() {
    let server = start().await;
    let (mut good, _, _) = join(&server, "Good", ClassId::Knight).await;
    let (mut bad, bad_id, _) = join(&server, "Bad", ClassId::Knight).await;

    bad.send(Message::Binary(vec![0xff, 0x00, 0x13].into())).await.unwrap();
    expect_closed(&mut bad).await;
    loop {
        if let Some(ServerMsg::Despawned { id }) = recv(&mut good).await {
            assert_eq!(id, bad_id);
            break;
        }
    }
    // Server still accepts new players.
    join(&server, "Later", ClassId::Knight).await;
}

#[tokio::test]
async fn oversized_frame_closes_the_connection() {
    let server = start().await;
    let (mut ws, _, _) = join(&server, "Big", ClassId::Knight).await;
    // Valid MessagePack that only the frame size limit can refuse: a long string.
    let big = encode(&"x".repeat(4000));
    let _ = ws.send(Message::Binary(big.into())).await;
    expect_closed(&mut ws).await;
}

#[tokio::test]
async fn world_is_sent_right_after_welcome() {
    let server = common::start(Config { world_seed: Some(7), ..Config::for_tests() }).await;
    let (mut ws, _, _) = join(&server, "Ada", ClassId::Knight).await;
    match recv(&mut ws).await {
        Some(ServerMsg::World { world }) => {
            assert_eq!(world.radius, 250.0);
            assert_eq!(world.heights.len(), (world.grid_size * world.grid_size * 2) as usize);
            assert!(world.placements.len() > 2000);
            assert!(!world.models.is_empty());
        }
        other => panic!("expected World, got {other:?}"),
    }
}
```

Run: `cargo test -p fightworld-server --test ws`
Expected: the tests fail — sockets open without a session, and `Welcome` never arrives without `Hello`.

- [ ] **Step 2: Implement**

In `crates/protocol/src/lib.rs`, remove the `Hello` variant from `ClientMsg` and update the protocol tests that used it: in `encoding_uses_named_fields_and_type_tag` encode `ClientMsg::Input { seq: 1, move_x: 0.0, move_z: 0.0, aim_x: 0.0, aim_z: 1.0 }` and assert the text contains `type`, `Input` and `move_x`.

File: `crates/server/src/ws.rs`

```rust
use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use fightworld_game::world::MoveInput;
use fightworld_protocol::{Character, ClientMsg, decode};
use futures_util::stream::SplitStream;
use futures_util::{SinkExt, StreamExt};
use tokio::sync::{mpsc, oneshot};

use crate::AppState;
use crate::auth::current_account;
use crate::game_loop::{Command, OUT_QUEUE};

const MAX_FRAME_BYTES: usize = 1024;

/// The game socket. The session cookie says who is connecting, and the stored
/// character says what they play, so nothing is asked of the client.
pub async fn ws_handler(ws: WebSocketUpgrade, State(state): State<AppState>, headers: HeaderMap) -> Response {
    let account = match current_account(&state, &headers).await {
        Ok(Some(account)) => account,
        Ok(None) => return (StatusCode::UNAUTHORIZED, "Sign in first.").into_response(),
        Err(error) => {
            tracing::error!("session lookup failed: {error:?}");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };
    let character = match state.store.character(account.id).await {
        Ok(Some(character)) => character,
        Ok(None) => return (StatusCode::CONFLICT, "Create a character first.").into_response(),
        Err(error) => {
            tracing::error!("character lookup failed: {error:?}");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };
    ws.max_message_size(MAX_FRAME_BYTES).on_upgrade(move |socket| handle_socket(socket, state, account.id, character))
}

async fn handle_socket(socket: WebSocket, state: AppState, account_id: i64, character: Character) {
    let (mut sink, mut stream) = socket.split();

    let (out_tx, mut out_rx) = mpsc::channel::<Vec<u8>>(OUT_QUEUE);
    let (reply_tx, reply_rx) = oneshot::channel();
    if state.game.send(Command::Join { account_id, character, out: out_tx, reply: reply_tx }).await.is_err() {
        return;
    }
    let Ok(id) = reply_rx.await else { return };

    // Ends when the game loop drops this client's sender.
    let writer = tokio::spawn(async move {
        while let Some(bytes) = out_rx.recv().await {
            if sink.send(Message::Binary(bytes.into())).await.is_err() {
                break;
            }
        }
        let _ = sink.close().await;
    });

    while let Some(msg) = next_client_msg(&mut stream).await {
        match msg {
            ClientMsg::Input { seq, move_x, move_z, aim_x, aim_z } => {
                let input = MoveInput { seq, move_x, move_z, aim_x, aim_z };
                if state.game.send(Command::Input { id, input }).await.is_err() {
                    break;
                }
            }
        }
    }

    let _ = state.game.send(Command::Leave { id }).await;
    let _ = writer.await;
}

/// Next valid client message. None on close, error, or an undecodable frame.
async fn next_client_msg(stream: &mut SplitStream<WebSocket>) -> Option<ClientMsg> {
    loop {
        match stream.next().await? {
            Ok(Message::Binary(bytes)) => return decode::<ClientMsg>(&bytes).ok(),
            Ok(Message::Ping(_)) | Ok(Message::Pong(_)) => continue,
            _ => return None,
        }
    }
}
```

In `crates/server/src/game_loop.rs`:

1. Change the imports to `use fightworld_protocol::{Character, EntityId, ServerMsg, encode};` and the `Join` variant to

```rust
    Join { account_id: i64, character: Character, out: mpsc::Sender<Vec<u8>>, reply: oneshot::Sender<EntityId> },
```

2. Add `account_id: i64,` to `struct Client`.
3. Replace the start of the `Command::Join` arm (up to and including the `add_player` call) with

```rust
        Command::Join { account_id, character, out, reply } => {
            // One connection per account: a newer one takes over.
            let previous = clients.iter().find(|(_, client)| client.account_id == account_id).map(|(&id, _)| id);
            if let Some(previous) = previous {
                if let Some(client) = clients.get(&previous) {
                    let notice = ServerMsg::Rejected { reason: "You signed in from another window.".into() };
                    let _ = client.out.try_send(encode(&notice));
                }
                remove(world, clients, previous);
            }
            let id = world.add_player(&character.name, character.appearance);
```

   and insert the client with `clients.insert(id, Client { out, account_id, starved_ticks: 0 });`.

- [ ] **Step 3: Run tests**

Run: `cargo fmt && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings`
Expected: everything passes; ws has 9 tests. `client/src/protocol/ClientMsg.ts` no longer has `Hello`.

- [ ] **Step 4: Commit**

```bash
git add crates client/src/protocol
git commit -m "Authenticate the game socket with the session and join as the stored character"
```

---

### Task 7: Client — character looks

**Files:**
- Create: `client/src/render/appearance.ts`
- Modify: `tools/import-assets/import.mjs`, `client/src/assets/manifest.ts`, `client/src/render/entityView.ts`, `client/src/render/characters.ts`
- Generated: `client/public/assets/characters/*_texture_alt_{A,B,C}.png`, `client/public/assets/manifest.json`
- Test: `client/src/render/appearance.test.ts`

**Interfaces:**
- Produces: `partVisible(nodeName: string, look: Pick<Appearance, "show_headgear" | "show_back">): boolean`; `ViewFactory = (appearance: Appearance) => EntityView`; manifest key `character_textures: Record<ClassId, [string, string, string]>`.

- [ ] **Step 1: Write the failing test**

File: `client/src/render/appearance.test.ts`

```ts
import { describe, expect, it } from "vitest";
import { partVisible } from "./appearance";

const all = { show_headgear: true, show_back: true };
const bare = { show_headgear: false, show_back: false };

describe("partVisible", () => {
  it("shows everything by default", () => {
    for (const part of ["Knight_Body", "Knight_Helmet", "Knight_Cape", "Ranger_Quiver", "Engineer_Goggles"]) {
      expect(partVisible(part, all)).toBe(true);
    }
  });

  it("hides headgear of every class", () => {
    for (const part of ["Knight_Helmet", "Knight_HelmetVisor", "Barbarian_BearHat", "Mage_Hat", "Engineer_Goggles"]) {
      expect(partVisible(part, { ...all, show_headgear: false })).toBe(false);
      expect(partVisible(part, { ...all, show_back: false })).toBe(true);
    }
  });

  it("hides back items of every class", () => {
    for (const part of ["Knight_Cape", "Rogue_Cape", "Ranger_Quiver", "Druid_Backpack", "Engineer_Backpack"]) {
      expect(partVisible(part, { ...all, show_back: false })).toBe(false);
      expect(partVisible(part, { ...all, show_headgear: false })).toBe(true);
    }
  });

  it("never hides the body", () => {
    for (const part of ["Mage_Head", "Mage_Body", "Mage_ArmLeft", "Mage_LegRight", "Rig_Medium", ""]) {
      expect(partVisible(part, bare)).toBe(true);
    }
  });
});
```

Run: `npm --prefix client test`
Expected: FAIL, `./appearance` not found.

- [ ] **Step 2: Implement**

File: `client/src/render/appearance.ts`

```ts
import type { Appearance } from "../protocol/Appearance";

// Mesh names in the KayKit Adventurers models are "<Class>_<Part>".
const HEADGEAR = /_(Helmet|HelmetVisor|Hat|BearHat|Goggles)$/;
const BACK = /_(Cape|Backpack|Quiver)$/;

/** Whether a mesh of a character model is shown for this look. */
export function partVisible(nodeName: string, look: Pick<Appearance, "show_headgear" | "show_back">): boolean {
  if (HEADGEAR.test(nodeName)) return look.show_headgear;
  if (BACK.test(nodeName)) return look.show_back;
  return true;
}
```

In `tools/import-assets/import.mjs`, after the loop that adds the class GLBs, add

```js
const TEXTURE_VARIANTS = ["A", "B", "C"];
const characterTextures = {};
for (const c of CLASSES) {
  characterTextures[c] = TEXTURE_VARIANTS.map((v) => {
    const file = `${c.toLowerCase()}_texture_alt_${v}.png`;
    add(`KayKit Adventurers 2.0/Textures/${file}`, `characters/${file}`);
    return `characters/${file}`;
  });
}
```

and add `character_textures: characterTextures,` to the manifest object after `characters`.

Run: `node tools/import-assets/import.mjs`
Expected: 21 more files copied; `manifest.json` has `character_textures`.

In `client/src/assets/manifest.ts` add the field

```ts
  /** Alternate colour schemes 1-3 for each class; scheme 0 is the texture inside the model. */
  character_textures: Record<ClassId, string[]>;
```

File: `client/src/render/entityView.ts`

```ts
import type * as THREE from "three";
import type { Appearance } from "../protocol/Appearance";

export interface EntityView {
  object: THREE.Object3D;
  setMoving(moving: boolean): void;
  update(dt: number): void;
}

export type ViewFactory = (appearance: Appearance) => EntityView;
```

File: `client/src/render/characters.ts`

```ts
import * as THREE from "three";
import type { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { clone as cloneSkinned } from "three/addons/utils/SkeletonUtils.js";
import type { Manifest } from "../assets/manifest";
import type { ClassId } from "../protocol/ClassId";
import { partVisible } from "./appearance";
import type { EntityView, ViewFactory } from "./entityView";

const IDLE = "Idle_A";
const RUN = "Running_A";
const FADE_SECONDS = 0.15;

class CharacterView implements EntityView {
  object: THREE.Object3D;
  private mixer: THREE.AnimationMixer;
  private idle: THREE.AnimationAction;
  private run: THREE.AnimationAction;
  private moving = false;

  constructor(model: THREE.Object3D, clips: Map<string, THREE.AnimationClip>) {
    this.object = new THREE.Group();
    this.object.add(model);
    this.mixer = new THREE.AnimationMixer(model);
    this.idle = this.mixer.clipAction(clips.get(IDLE)!);
    this.run = this.mixer.clipAction(clips.get(RUN)!);
    this.idle.play();
  }

  setMoving(moving: boolean): void {
    if (moving === this.moving) return;
    this.moving = moving;
    const from = moving ? this.idle : this.run;
    const to = moving ? this.run : this.idle;
    to.reset().play();
    from.crossFadeTo(to, FADE_SECONDS, false);
  }

  update(dt: number): void {
    this.mixer.update(dt);
  }
}

/** Loads every class model, its colour schemes and the shared Rig_Medium clips once, then clones per entity. */
export async function loadCharacterFactory(manifest: Manifest, loader: GLTFLoader): Promise<ViewFactory> {
  const clips = new Map<string, THREE.AnimationClip>();
  const classes = Object.keys(manifest.characters) as ClassId[];
  const textureLoader = new THREE.TextureLoader();
  const [animFiles, models, textures] = await Promise.all([
    Promise.all(manifest.animations.map((path) => loader.loadAsync(`/assets/${path}`))),
    Promise.all(classes.map((cls) => loader.loadAsync(`/assets/${manifest.characters[cls]}`))),
    Promise.all(
      classes.map((cls) =>
        Promise.all((manifest.character_textures[cls] ?? []).map((path) => textureLoader.loadAsync(`/assets/${path}`))),
      ),
    ),
  ]);
  for (const file of animFiles) {
    for (const clip of file.animations) clips.set(clip.name, clip);
  }
  for (const name of [IDLE, RUN]) {
    if (!clips.has(name)) throw new Error(`Animation clip ${name} not found in imported assets`);
  }

  const templates = new Map<ClassId, THREE.Object3D>();
  const schemes = new Map<ClassId, THREE.Texture[]>();
  classes.forEach((cls, i) => {
    templates.set(cls, models[i].scene);
    for (const texture of textures[i]) {
      // Match how GLTFLoader sets up the texture inside the model.
      texture.flipY = false;
      texture.colorSpace = THREE.SRGBColorSpace;
    }
    schemes.set(cls, textures[i]);
  });

  // One recoloured material per (original material, scheme), shared by every character using it.
  const recoloured = new Map<string, THREE.Material>();

  return (appearance) => {
    const model = cloneSkinned(templates.get(appearance.class)!);
    const texture = schemes.get(appearance.class)?.[appearance.color_scheme - 1];
    model.traverse((node) => {
      if (!(node instanceof THREE.Mesh)) return;
      node.visible = partVisible(node.name, appearance);
      if (!texture) return;
      const base = node.material as THREE.MeshStandardMaterial;
      const key = `${base.uuid}:${appearance.color_scheme}`;
      let material = recoloured.get(key);
      if (!material) {
        const copy = base.clone();
        copy.map = texture;
        material = copy;
        recoloured.set(key, material);
      }
      node.material = material;
    });
    return new CharacterView(model, clips);
  };
}
```

- [ ] **Step 3: Run tests**

Run: `npm --prefix client test`
Expected: all pass, including 4 `partVisible` tests. (`npm run typecheck` fails in `game.ts` until Task 8.)

- [ ] **Step 4: Commit**

```bash
git add tools client
git commit -m "Render characters with their colour scheme and accessory toggles"
```

---

### Task 8: Client — sign-in, character creation and lobby

**Files:**
- Create: `client/src/api.ts`, `client/src/ui/preview.ts`, `client/src/ui/messages.ts`
- Modify: `client/index.html`, `client/src/style.css`, `client/src/main.ts`, `client/src/game/game.ts`, `client/src/net/connection.ts`, `client/vite.config.ts`
- Test: `client/src/ui/messages.test.ts`

**Interfaces:**
- Consumes: `/auth/*` and `/api/*` from Tasks 4–5; `ViewFactory` from Task 7; generated `Me`, `Character`, `ProviderInfo`, `Appearance`.
- Produces: `fetchMe(): Promise<Me | null>`, `fetchProviders()`, `devLogin(name)`, `saveCharacter(character)`, `logout()`; `authErrorMessage(code: string | null): string`; `createPreview(canvas, factory): { show(appearance): void; dispose(): void }`; `startGame(canvas, assets, onEnded: (reason: string) => void)`; `new Connection()` (no hello).

- [ ] **Step 1: Write the failing test**

File: `client/src/ui/messages.test.ts`

```ts
import { describe, expect, it } from "vitest";
import { authErrorMessage } from "./messages";

describe("authErrorMessage", () => {
  it("is empty when there is no error", () => {
    expect(authErrorMessage(null)).toBe("");
    expect(authErrorMessage("")).toBe("");
  });

  it("explains each known error", () => {
    expect(authErrorMessage("denied")).toMatch(/cancelled/i);
    expect(authErrorMessage("state")).toMatch(/try again/i);
    expect(authErrorMessage("provider")).toMatch(/provider/i);
    expect(authErrorMessage("server")).toMatch(/server/i);
  });

  it("never echoes an unknown code back to the page", () => {
    const message = authErrorMessage("<img src=x onerror=alert(1)>");
    expect(message).not.toContain("<");
    expect(message.length).toBeGreaterThan(0);
  });
});
```

Run: `npm --prefix client test`
Expected: FAIL, `./messages` not found.

- [ ] **Step 2: Implement messages, API and preview**

File: `client/src/ui/messages.ts`

```ts
const AUTH_ERRORS: Record<string, string> = {
  denied: "Sign-in was cancelled.",
  state: "That sign-in attempt expired. Please try again.",
  provider: "The sign-in provider did not confirm who you are. Please try again.",
  server: "The server could not sign you in. Please try again in a moment.",
};

/** The message for the `auth_error` query parameter the server redirects with. */
export function authErrorMessage(code: string | null): string {
  if (!code) return "";
  return AUTH_ERRORS[code] ?? "Sign-in did not work. Please try again.";
}
```

File: `client/src/api.ts`

```ts
import type { Character } from "./protocol/Character";
import type { Me } from "./protocol/Me";
import type { ProviderInfo } from "./protocol/ProviderInfo";

/** The server's `{ "error": "…" }` sentence, or a generic one. */
async function errorOf(response: Response): Promise<Error> {
  try {
    const body: unknown = await response.json();
    if (body && typeof body === "object" && "error" in body && typeof body.error === "string") {
      return new Error(body.error);
    }
  } catch {
    // Not JSON; fall through.
  }
  return new Error(`The server refused the request (${response.status}).`);
}

/** The signed-in account, or null when nobody is signed in. */
export async function fetchMe(): Promise<Me | null> {
  const response = await fetch("/api/me");
  if (response.status === 401) return null;
  if (!response.ok) throw await errorOf(response);
  return (await response.json()) as Me;
}

export async function fetchProviders(): Promise<ProviderInfo[]> {
  const response = await fetch("/auth/providers");
  if (!response.ok) throw await errorOf(response);
  return (await response.json()) as ProviderInfo[];
}

async function send(method: string, url: string, body?: unknown): Promise<void> {
  const response = await fetch(url, {
    method,
    headers: body === undefined ? undefined : { "content-type": "application/json" },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  if (!response.ok) throw await errorOf(response);
}

export const devLogin = (name: string) => send("POST", "/auth/dev", { name });
export const saveCharacter = (character: Character) => send("PUT", "/api/character", character);
export const logout = () => send("POST", "/auth/logout");
```

File: `client/src/ui/preview.ts`

```ts
import * as THREE from "three";
import type { Appearance } from "../protocol/Appearance";
import type { EntityView, ViewFactory } from "../render/entityView";

export interface Preview {
  show(appearance: Appearance): void;
  dispose(): void;
}

/** A small turntable showing the character being created. */
export function createPreview(canvas: HTMLCanvasElement, factory: ViewFactory): Preview {
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: true });
  renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
  renderer.setSize(canvas.clientWidth, canvas.clientHeight, false);

  const scene = new THREE.Scene();
  scene.add(new THREE.HemisphereLight(0xffffff, 0x8a7a5a, 1.3));
  const key = new THREE.DirectionalLight(0xfff2cc, 1.5);
  key.position.set(3, 5, 4);
  scene.add(key);

  const camera = new THREE.PerspectiveCamera(32, canvas.clientWidth / canvas.clientHeight, 0.1, 50);
  camera.position.set(0, 1.9, 6.2);
  camera.lookAt(0, 1.25, 0);

  let view: EntityView | null = null;
  let angle = 0.4;
  let stopped = false;
  let last = performance.now();

  const frame = (now: number) => {
    if (stopped) return;
    requestAnimationFrame(frame);
    const dt = (now - last) / 1000;
    last = now;
    if (view) {
      angle += dt * 0.6;
      view.object.rotation.y = angle;
      view.update(dt);
    }
    renderer.render(scene, camera);
  };
  requestAnimationFrame(frame);

  return {
    show: (appearance) => {
      if (view) scene.remove(view.object);
      view = factory(appearance);
      scene.add(view.object);
    },
    dispose: () => {
      stopped = true;
      renderer.dispose();
    },
  };
}
```

- [ ] **Step 3: Connection and game no longer say hello**

In `client/src/net/connection.ts`, change the constructor to take no arguments and remove the `onopen` line:

```ts
  constructor() {
    const scheme = location.protocol === "https:" ? "wss" : "ws";
    this.ws = new WebSocket(`${scheme}://${location.host}/ws`);
    this.ws.binaryType = "arraybuffer";
    this.ws.onmessage = (ev) => this.onMessage(decode(new Uint8Array(ev.data as ArrayBuffer)) as ServerMsg);
    this.ws.onclose = () => this.onClose();
  }
```

In `client/src/game/game.ts`:
- change the signature to `export function startGame(canvas: HTMLCanvasElement, assets: Assets, onEnded: (reason: string) => void): void` and remove the `ClassId` import;
- call `onEnded(reason)` where it called `onRejected(reason)`;
- create the connection with `new Connection()`;
- in the `Spawned` case use `assets.characters(msg.info.appearance)`.

In `client/vite.config.ts`, extend the proxy:

```ts
    proxy: {
      "/ws": { target: "ws://localhost:8080", ws: true },
      "/auth": "http://localhost:8080",
      "/api": "http://localhost:8080",
    },
```

- [ ] **Step 4: Screens**

File: `client/index.html`

```html
<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>FightWorld</title>
    <link rel="stylesheet" href="/src/style.css" />
  </head>
  <body>
    <canvas id="game"></canvas>
    <main id="menu">
      <h1>FightWorld</h1>
      <p id="error" role="alert"></p>

      <section id="signin" hidden>
        <p>Sign in to play.</p>
        <div id="providers"></div>
        <form id="dev" hidden>
          <label>Dev name <input id="dev-name" maxlength="16" autocomplete="off" required /></label>
          <button type="submit">Dev sign in</button>
        </form>
      </section>

      <section id="create" hidden>
        <canvas id="preview"></canvas>
        <form id="create-form">
          <label>Name <input id="name" minlength="2" maxlength="16" autocomplete="off" required /></label>
          <label>Class <select id="class"></select></label>
          <label>Pronoun
            <select id="gender">
              <option value="She">She</option>
              <option value="He">He</option>
              <option value="They" selected>They</option>
            </select>
          </label>
          <fieldset>
            <legend>Colours</legend>
            <label><input type="radio" name="scheme" value="0" checked /> Classic</label>
            <label><input type="radio" name="scheme" value="1" /> A</label>
            <label><input type="radio" name="scheme" value="2" /> B</label>
            <label><input type="radio" name="scheme" value="3" /> C</label>
          </fieldset>
          <label class="check"><input id="headgear" type="checkbox" checked /> Headgear</label>
          <label class="check"><input id="back" type="checkbox" checked /> Cape or pack</label>
          <button type="submit">Create character</button>
          <button id="cancel-create" type="button" hidden>Keep my current character</button>
        </form>
      </section>

      <section id="lobby" hidden>
        <p id="who"></p>
        <button id="play" type="button">Enter the world</button>
        <button id="reroll" type="button" class="quiet">Create a new character</button>
        <button id="signout" type="button" class="quiet">Sign out</button>
      </section>
    </main>
    <script type="module" src="/src/main.ts"></script>
  </body>
</html>
```

File: `client/src/style.css`

```css
html, body { margin: 0; height: 100%; overflow: hidden; font-family: system-ui, sans-serif; background: #8fd3f4; }
#game { position: fixed; inset: 0; width: 100%; height: 100%; display: block; }
#menu {
  position: fixed; top: 50%; left: 50%; transform: translate(-50%, -50%);
  max-height: calc(100vh - 32px); overflow-y: auto; box-sizing: border-box;
  padding: 24px 28px; min-width: 300px; max-width: calc(100vw - 32px);
  background: #fff8e7; border: 3px solid #7a5230; border-radius: 16px; color: #4a3520;
}
#menu[hidden], #menu section[hidden], #menu form[hidden], #menu button[hidden] { display: none; }
#menu h1 { margin: 0 0 8px; color: #7a5230; text-align: center; }
#menu section, #menu form { display: flex; flex-direction: column; gap: 12px; }
#menu p { margin: 0; }
#create { flex-direction: row !important; gap: 20px !important; align-items: flex-start; flex-wrap: wrap; }
#preview { width: 220px; height: 280px; background: #f3e6c8; border-radius: 12px; border: 2px solid #c9a36b; }
#menu label { display: flex; flex-direction: column; gap: 4px; font-weight: 600; }
#menu label.check, #menu fieldset label { flex-direction: row; align-items: center; gap: 6px; font-weight: 500; }
#menu fieldset { border: 2px solid #c9a36b; border-radius: 8px; display: flex; gap: 12px; padding: 8px 10px; margin: 0; }
#menu legend { font-weight: 600; padding: 0 4px; }
#menu input:not([type]), #menu select, #menu button, #menu a.provider {
  font: inherit; padding: 8px 10px; border-radius: 8px; border: 2px solid #c9a36b;
}
#menu button, #menu a.provider {
  background: #6bbf59; border-color: #3f8f3a; color: #fff; font-weight: 700; cursor: pointer;
  text-align: center; text-decoration: none; display: block;
}
#menu button.quiet { background: transparent; color: #7a5230; border-color: #c9a36b; font-weight: 600; }
#providers { display: flex; flex-direction: column; gap: 8px; }
#error { color: #b3261e; min-height: 1.2em; margin-bottom: 8px !important; }
```

File: `client/src/main.ts`

```ts
import { devLogin, fetchMe, fetchProviders, logout, saveCharacter } from "./api";
import { loadAssets } from "./assets/load";
import { startGame } from "./game/game";
import type { Appearance } from "./protocol/Appearance";
import type { Character } from "./protocol/Character";
import type { ClassId } from "./protocol/ClassId";
import type { Gender } from "./protocol/Gender";
import type { Me } from "./protocol/Me";
import { authErrorMessage } from "./ui/messages";
import { type Preview, createPreview } from "./ui/preview";

const CLASSES: ClassId[] = ["Knight", "Barbarian", "Rogue", "Ranger", "Engineer", "Mage", "Druid"];

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const menu = $("menu");
const error = $("error");
const sections = { signin: $("signin"), create: $("create"), lobby: $("lobby") };
const canvas = $<HTMLCanvasElement>("game");
const nameInput = $<HTMLInputElement>("name");
const classSelect = $<HTMLSelectElement>("class");
const genderSelect = $<HTMLSelectElement>("gender");
const headgear = $<HTMLInputElement>("headgear");
const back = $<HTMLInputElement>("back");
const createForm = $<HTMLFormElement>("create-form");
const cancelCreate = $<HTMLButtonElement>("cancel-create");

const assets = loadAssets();
let preview: Preview | null = null;
let current: Me | null = null;

for (const cls of CLASSES) classSelect.add(new Option(cls, cls));

function show(section: keyof typeof sections): void {
  menu.hidden = false;
  for (const [name, element] of Object.entries(sections)) element.hidden = name !== section;
  if (section !== "create" && preview) {
    preview.dispose();
    preview = null;
  }
}

function fail(err: unknown): void {
  error.textContent = err instanceof Error ? err.message : String(err);
}

/** Runs a UI action, showing whatever goes wrong instead of failing silently. */
async function attempt(action: () => Promise<void>): Promise<void> {
  error.textContent = "";
  try {
    await action();
  } catch (err) {
    fail(err);
  }
}

function formAppearance(): Appearance {
  const scheme = createForm.querySelector<HTMLInputElement>('input[name="scheme"]:checked');
  return {
    class: classSelect.value as ClassId,
    color_scheme: Number(scheme?.value ?? 0),
    show_headgear: headgear.checked,
    show_back: back.checked,
  };
}

async function showSignIn(): Promise<void> {
  show("signin");
  const providers = await fetchProviders();
  const list = $("providers");
  list.replaceChildren();
  for (const provider of providers) {
    if (provider.id === "dev") continue;
    const link = document.createElement("a");
    link.className = "provider";
    link.href = `/auth/${encodeURIComponent(provider.id)}/login`;
    link.textContent = `Sign in with ${provider.name}`;
    list.append(link);
  }
  $("dev").hidden = !providers.some((p) => p.id === "dev");
  if (providers.length === 0) fail("No sign-in method is configured on this server.");
}

async function showCreate(existing: Character | null): Promise<void> {
  show("create");
  cancelCreate.hidden = existing === null;
  if (existing) {
    nameInput.value = existing.name;
    classSelect.value = existing.appearance.class;
    genderSelect.value = existing.gender;
    headgear.checked = existing.appearance.show_headgear;
    back.checked = existing.appearance.show_back;
    const scheme = createForm.querySelector<HTMLInputElement>(`input[name="scheme"][value="${existing.appearance.color_scheme}"]`);
    if (scheme) scheme.checked = true;
  }
  const loaded = await assets;
  preview = createPreview($<HTMLCanvasElement>("preview"), loaded.characters);
  preview.show(formAppearance());
}

function showLobby(me: Me): void {
  show("lobby");
  const c = me.character!;
  $("who").textContent = `${c.name} the ${c.appearance.class}, signed in as ${me.display_name}.`;
}

async function refresh(): Promise<void> {
  current = await fetchMe();
  if (!current) await showSignIn();
  else if (!current.character) await showCreate(null);
  else showLobby(current);
}

createForm.addEventListener("input", () => preview?.show(formAppearance()));

createForm.addEventListener("submit", (e) => {
  e.preventDefault();
  void attempt(async () => {
    await saveCharacter({ name: nameInput.value, gender: genderSelect.value as Gender, appearance: formAppearance() });
    await refresh();
  });
});

cancelCreate.addEventListener("click", () => void attempt(refresh));

$("dev").addEventListener("submit", (e) => {
  e.preventDefault();
  void attempt(async () => {
    await devLogin($<HTMLInputElement>("dev-name").value);
    await refresh();
  });
});

$("reroll").addEventListener("click", () => void attempt(() => showCreate(current?.character ?? null)));

$("signout").addEventListener("click", () =>
  void attempt(async () => {
    await logout();
    await refresh();
  }),
);

$("play").addEventListener("click", () =>
  void attempt(async () => {
    const loaded = await assets;
    menu.hidden = true;
    startGame(canvas, loaded, (reason) => {
      // Back to the menu; the session may have ended, so ask the server again.
      void attempt(async () => {
        await refresh();
        fail(reason);
      });
    });
  }),
);

const params = new URLSearchParams(location.search);
const authError = authErrorMessage(params.get("auth_error"));
if (params.has("auth_error")) history.replaceState(null, "", location.pathname);
void attempt(async () => {
  await refresh();
  if (authError) fail(authError);
});
```

- [ ] **Step 5: Verify types, tests and build**

Run: `cd client && npm run typecheck && npm test && npm run build`
Expected: no type errors, all tests pass, build succeeds.

- [ ] **Step 6: Verify in the browser**

Start the `fightworld` preview (dev login on, in-memory store). Check:

1. First load shows "Sign in to play" with only the dev form.
2. Dev sign-in leads to the creation screen with a rotating preview; changing class, colours and the two checkboxes updates the preview at once (hat/helmet and cape/pack appear and disappear; colours change).
3. A one-letter name shows "Names need at least 2 characters."
4. Creating the character leads to the lobby line "<name> the <class>, signed in as <dev name>."; "Enter the world" starts the game with that look.
5. Reloading the page returns to the lobby without signing in again.
6. In a second tab, signing in with a different dev name and trying the same character name shows "That name is taken."; with another name both characters see each other with their own looks.
7. Opening the game in a second tab with the same account shows "You signed in from another window." in the first.
8. "Create a new character" pre-fills the form, and "Keep my current character" returns to the lobby unchanged.
9. Sign out returns to the sign-in screen; `/?auth_error=state` shows the expiry message and the address bar is cleaned.
10. The console has no errors.

- [ ] **Step 7: Commit**

```bash
git add client
git commit -m "Add sign-in, character creation with live preview, and lobby screens"
```

---

### Task 9: PostgreSQL in Docker, configuration and README

**Files:**
- Modify: `docker-compose.yml`, `.env.example`, `README.md`, `.claude/launch.json`

**Interfaces:**
- Consumes: `Config::from_env` variables: `DATABASE_URL`, `PUBLIC_URL`, `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET`, `GITHUB_CLIENT_ID`, `GITHUB_CLIENT_SECRET`.

- [ ] **Step 1: Compose and environment**

File: `docker-compose.yml`

```yaml
services:
  server:
    build: .
    ports:
      - "8080:8080"
    environment:
      DEV_LOGIN: "${DEV_LOGIN:-false}"
      WORLD_SEED: "${WORLD_SEED:-1}"
      DATABASE_URL: "postgres://fightworld:${POSTGRES_PASSWORD:-fightworld}@db:5432/fightworld"
      PUBLIC_URL: "${PUBLIC_URL:-http://localhost:8080}"
      GOOGLE_CLIENT_ID: "${GOOGLE_CLIENT_ID:-}"
      GOOGLE_CLIENT_SECRET: "${GOOGLE_CLIENT_SECRET:-}"
      GITHUB_CLIENT_ID: "${GITHUB_CLIENT_ID:-}"
      GITHUB_CLIENT_SECRET: "${GITHUB_CLIENT_SECRET:-}"
    depends_on:
      db:
        condition: service_healthy
    init: true

  db:
    image: postgres:17-alpine
    environment:
      POSTGRES_USER: fightworld
      POSTGRES_PASSWORD: "${POSTGRES_PASSWORD:-fightworld}"
      POSTGRES_DB: fightworld
    volumes:
      - db-data:/var/lib/postgresql/data
    healthcheck:
      test: ["CMD-SHELL", "pg_isready -U fightworld -d fightworld"]
      interval: 2s
      timeout: 3s
      retries: 20

volumes:
  db-data:
```

File: `.env.example`

```
# Name-only login for local testing. Never enable on a public server.
DEV_LOGIN=true

# The world is generated from this number; change it for a different map.
WORLD_SEED=1

# The address players open in their browser. OAuth providers redirect back to it.
PUBLIC_URL=http://localhost:8080

# Password of the database container. Change it before exposing the server.
POSTGRES_PASSWORD=fightworld

# Sign-in providers. A provider is offered only when both of its values are set.
# Google: https://console.cloud.google.com/apis/credentials  (OAuth client, type "Web application")
#   Authorised redirect URI: <PUBLIC_URL>/auth/google/callback
GOOGLE_CLIENT_ID=
GOOGLE_CLIENT_SECRET=
# GitHub: https://github.com/settings/developers  (New OAuth App)
#   Authorization callback URL: <PUBLIC_URL>/auth/github/callback
GITHUB_CLIENT_ID=
GITHUB_CLIENT_SECRET=
```

In `README.md`, add after "The world":

````markdown
## Accounts and characters

Players sign in with Google or GitHub (or the dev login when `DEV_LOGIN=true`) and create one character: name, class, pronoun, colour scheme and whether headgear and a cape or pack are shown. Accounts, sessions and characters are stored in PostgreSQL, which `docker compose` starts alongside the server. Without `DATABASE_URL` the server keeps them in memory and forgets them on restart.

To enable a provider, register an OAuth app with it, set its redirect URL to `<PUBLIC_URL>/auth/<google|github>/callback`, and put the client ID and secret in `.env` (see `.env.example`).

The store tests also run against PostgreSQL when a database is given:

```bash
TEST_DATABASE_URL=postgres://postgres:test@localhost:5433/postgres cargo test -p fightworld-server --test store
```
````

- [ ] **Step 2: Full check**

Run: `cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check && (cd client && npm run typecheck && npm test)`
Expected: everything passes.

- [ ] **Step 3: Container check**

Run: `docker compose up --build -d && curl -s --retry 15 --retry-connrefused --retry-delay 2 localhost:8080/healthz`
Expected: `ok`. In the browser: dev sign-in, create a character, enter the world. Then `docker compose restart server`, reload the page: still signed in, character still there (it came from PostgreSQL). Finally `docker compose down` (the `db-data` volume is kept).

- [ ] **Step 4: Commit**

```bash
git add docker-compose.yml .env.example README.md
git commit -m "Run PostgreSQL in docker-compose and document sign-in setup"
```
