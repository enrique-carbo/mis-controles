CREATE TABLE profiles (
    id TEXT PRIMARY KEY NOT NULL,
    display_name TEXT NOT NULL,
    timezone TEXT NOT NULL,
    created_at INTEGER NOT NULL
);

CREATE TABLE members (
    id TEXT PRIMARY KEY NOT NULL,
    display_name TEXT NOT NULL,
    role TEXT NOT NULL CHECK (role IN ('admin', 'editor', 'viewer')),
    revoked_at INTEGER,
    created_at INTEGER NOT NULL
);

CREATE TABLE medications (
    id TEXT PRIMARY KEY NOT NULL,
    profile_id TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    dosage TEXT,
    scheduled_times TEXT NOT NULL,
    timezone TEXT NOT NULL,
    start_date TEXT NOT NULL,
    end_date TEXT,
    prescriber TEXT,
    instructions TEXT,
    tolerance_minutes INTEGER NOT NULL DEFAULT 60,
    color TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE INDEX idx_medications_profile ON medications(profile_id);

CREATE TABLE events (
    id TEXT PRIMARY KEY NOT NULL,
    profile_id TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
    event_type TEXT NOT NULL,
    scheduled_at INTEGER,
    administered_at INTEGER,
    status TEXT,
    recorded_by TEXT NOT NULL REFERENCES members(id),
    created_at INTEGER NOT NULL,
    corrects_event_id TEXT REFERENCES events(id),
    payload_version INTEGER NOT NULL,
    payload TEXT NOT NULL
);

CREATE INDEX idx_events_profile ON events(profile_id);
CREATE INDEX idx_events_profile_scheduled ON events(profile_id, scheduled_at);
CREATE INDEX idx_events_corrects ON events(corrects_event_id);
