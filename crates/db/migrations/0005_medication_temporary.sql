ALTER TABLE medications ADD COLUMN is_temporary INTEGER NOT NULL DEFAULT 0;
UPDATE medications SET is_temporary = 1 WHERE end_date IS NOT NULL;
