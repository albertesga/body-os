-- 0014_app_preferences: switches of the app itself (internet videos). Additive: reversible by
-- dropping app_preference and setting user_version back to 13. A missing row means the
-- default value, which is defined in Rust (`AppPreferences::default`).

CREATE TABLE app_preference (
    key        TEXT PRIMARY KEY CHECK (length(key) BETWEEN 1 AND 64),
    value      TEXT NOT NULL CHECK (length(value) <= 256),
    updated_at TEXT NOT NULL
) STRICT;
