ALTER TABLE medications RENAME COLUMN archived_at TO finished_at;
CREATE INDEX idx_events_profile_type ON events(profile_id, event_type);
