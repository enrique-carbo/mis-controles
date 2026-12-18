CREATE TABLE medication_revisions (
    medication_id TEXT NOT NULL REFERENCES medications(id) ON DELETE CASCADE,
    effective_from TEXT NOT NULL,
    dosage TEXT,
    schedule TEXT NOT NULL,
    tolerance_minutes INTEGER NOT NULL,
    start_date TEXT NOT NULL,
    end_date TEXT,
    created_at INTEGER NOT NULL,
    PRIMARY KEY (medication_id, effective_from)
);

CREATE INDEX idx_medication_revisions_med ON medication_revisions(medication_id, effective_from);

-- Backfill: los medicamentos existentes arrancan con su pauta actual como
-- primera revisión desde su fecha de inicio.
INSERT INTO medication_revisions (
    medication_id, effective_from, dosage, schedule, tolerance_minutes,
    start_date, end_date, created_at
)
SELECT id, start_date, dosage, scheduled_times, tolerance_minutes,
       start_date, end_date, created_at
FROM medications;
