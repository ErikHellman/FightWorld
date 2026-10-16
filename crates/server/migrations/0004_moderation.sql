-- A banned account cannot play. A NULL banned_until with banned set is a ban without end.
ALTER TABLE accounts
    ADD COLUMN banned BOOLEAN NOT NULL DEFAULT false,
    ADD COLUMN banned_until TIMESTAMPTZ,
    ADD COLUMN ban_reason TEXT;

-- What players report about each other, for the admins to read.
CREATE TABLE reports (
    id BIGSERIAL PRIMARY KEY,
    reporter BIGINT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    target BIGINT REFERENCES accounts (id) ON DELETE SET NULL,
    target_name TEXT NOT NULL,
    reason TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- One row per time someone played, for the admins' /stats.
CREATE TABLE play_sessions (
    id BIGSERIAL PRIMARY KEY,
    account_id BIGINT NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
    started_at TIMESTAMPTZ NOT NULL,
    seconds INTEGER NOT NULL,
    start_level INTEGER NOT NULL
);
CREATE INDEX play_sessions_started_at ON play_sessions (started_at);
CREATE INDEX play_sessions_account ON play_sessions (account_id, started_at);
