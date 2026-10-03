-- What a character has earned. A NULL inventory means it still carries the starter kit.
ALTER TABLE characters
    ADD COLUMN level INTEGER NOT NULL DEFAULT 1,
    ADD COLUMN xp BIGINT NOT NULL DEFAULT 0,
    ADD COLUMN gold BIGINT NOT NULL DEFAULT 0,
    ADD COLUMN kills INTEGER NOT NULL DEFAULT 0,
    ADD COLUMN inventory JSONB;
