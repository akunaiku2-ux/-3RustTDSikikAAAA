CREATE TABLE jobs (
    id INTEGER PRIMARY KEY,
    account INTEGER NOT NULL CHECK (account > 0),
    space INTEGER NOT NULL CHECK (space > 0),
    object INTEGER NOT NULL CHECK (object > 0),
    state INTEGER NOT NULL DEFAULT 0 CHECK (state BETWEEN 0 AND 3),
    checkpoint INTEGER NOT NULL DEFAULT 0 CHECK (checkpoint >= 0),
    generation INTEGER NOT NULL DEFAULT 0 CHECK (generation >= 0),
    lease_until INTEGER,
    CHECK ((state = 1) = (lease_until IS NOT NULL))
) STRICT;
CREATE INDEX jobs_ready ON jobs (state, id);
CREATE TABLE gate (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    cooldown_until INTEGER NOT NULL DEFAULT 0 CHECK (cooldown_until >= 0),
    last_clock INTEGER NOT NULL DEFAULT 0 CHECK (last_clock >= 0)
) STRICT;
INSERT INTO gate (singleton) VALUES (1);
PRAGMA user_version = 1;
