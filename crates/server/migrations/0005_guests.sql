-- "Play as guest" accounts have provider 'guest'. Idle ones are deleted now and then; this finds
-- them without reading every account.
CREATE INDEX accounts_guests ON accounts (created_at) WHERE provider = 'guest';
