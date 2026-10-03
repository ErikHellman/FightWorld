-- Uniqueness is decided by a key computed in the server, so it does not depend on the
-- database's locale.
ALTER TABLE characters ADD COLUMN name_key TEXT;
UPDATE characters SET name_key = lower(name);
ALTER TABLE characters ALTER COLUMN name_key SET NOT NULL;
DROP INDEX characters_name_lower;
CREATE UNIQUE INDEX characters_name_key ON characters (name_key);
