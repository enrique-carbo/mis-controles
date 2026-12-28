use std::collections::BTreeMap;
use std::path::PathBuf;

use chrono::{Duration, NaiveDate, NaiveTime, TimeZone, Utc};
use chrono_tz::America::Argentina::Buenos_Aires;
use mc_db::Database;
use mc_domain::{
    derive_dose_slots, DoseSlotStatus, DoseStatus, Event, MeasurementData, MeasurementInputType,
    MeasurementSnapshot, Medication, MedicationSchedule, Member, Profile, Role, ScheduledDose,
    ValidationRange,
};
use tempfile::TempDir;
use uuid::Uuid;

fn temp_db() -> (TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("miscontroles.db");
    (dir, path)
}

async fn seed_profile_and_member(db: &Database) -> (Profile, Member) {
    let created_at = Utc.with_ymd_and_hms(2026, 3, 1, 12, 0, 0).unwrap();
    let profile = Profile {
        id: Uuid::now_v7(),
        display_name: "Paciente de Prueba".into(),
        timezone: Buenos_Aires,
        sex: Some(mc_domain::Sex::Female),
        birth_date: Some(NaiveDate::from_ymd_opt(1960, 5, 12).unwrap()),
        created_at,
    };
    let member = Member {
        id: Uuid::now_v7(),
        display_name: "Admin".into(),
        role: Role::Admin,
        revoked_at: None,
        created_at,
    };
    db.insert_profile(&profile).await.unwrap();
    db.insert_member(&member).await.unwrap();
    (profile, member)
}

fn sample_medication(profile_id: Uuid) -> Medication {
    Medication {
        id: Uuid::now_v7(),
        profile_id,
        name: "Enalapril".into(),
        dosage: Some("10 mg".into()),
        schedule: MedicationSchedule::Daily {
            times: vec![
                ScheduledDose {
                    time: NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
                    dose: None,
                },
                ScheduledDose {
                    time: NaiveTime::from_hms_opt(21, 0, 0).unwrap(),
                    dose: None,
                },
            ],
        },
        timezone: Buenos_Aires,
        start_date: NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(),
        end_date: None,
        prescriber: Some("Dra. Pérez".into()),
        instructions: Some("con comida".into()),
        tolerance_minutes: 60,
        color: Some("#3b82f6".into()),
        is_temporary: false,
        finished_at: None,
        revisions: Vec::new(),
    }
}

fn contains_subslice(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|window| window == needle)
}

#[tokio::test]
async fn opens_encrypted_db_and_rejects_wrong_key() {
    let (_dir, path) = temp_db();
    let dek = [7u8; 32];

    let db = Database::open(&path, &dek).await.unwrap();
    let cipher_version: String = sqlx::query_scalar("PRAGMA cipher_version")
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert!(
        !cipher_version.trim().is_empty(),
        "la base debe estar respaldada por SQLCipher"
    );

    let (profile, _) = seed_profile_and_member(&db).await;
    db.close().await;

    let wrong_key = [8u8; 32];
    assert!(Database::open(&path, &wrong_key).await.is_err());

    let reopened = Database::open(&path, &dek).await.unwrap();
    let fetched = reopened.get_profile(profile.id).await.unwrap().unwrap();
    assert_eq!(fetched, profile);
}

#[tokio::test]
async fn roundtrips_weekly_medication_schedule() {
    let (_dir, path) = temp_db();
    let dek = [11u8; 32];
    let db = Database::open(&path, &dek).await.unwrap();
    let (profile, _) = seed_profile_and_member(&db).await;
    let mut med = sample_medication(profile.id);
    med.name = "Acenocumarol".into();
    med.dosage = None;
    med.schedule = MedicationSchedule::Weekly {
        days: std::collections::BTreeMap::from([
            (
                0,
                vec![ScheduledDose {
                    time: NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
                    dose: Some("1 mg".into()),
                }],
            ),
            (
                1,
                vec![ScheduledDose {
                    time: NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
                    dose: Some("2 mg".into()),
                }],
            ),
        ]),
    };
    db.save_medication(&med).await.unwrap();
    let fetched = db.get_medication(med.id).await.unwrap().unwrap();
    assert_eq!(fetched.schedule, med.schedule);
    let slots = derive_dose_slots(
        &[fetched],
        &[],
        NaiveDate::from_ymd_opt(2026, 3, 9).unwrap(),
        NaiveDate::from_ymd_opt(2026, 3, 10).unwrap(),
        Utc::now(),
    );
    assert_eq!(slots.len(), 2);
    assert_eq!(slots[0].expected_dose.as_deref(), Some("1 mg"));
    assert_eq!(slots[1].expected_dose.as_deref(), Some("2 mg"));
}

#[tokio::test]
async fn updates_member_role_and_revokes_member() {
    let (_dir, path) = temp_db();
    let dek = [12u8; 32];
    let db = Database::open(&path, &dek).await.unwrap();
    let (_, admin) = seed_profile_and_member(&db).await;
    let editor = mc_domain::Member {
        id: Uuid::now_v7(),
        display_name: "Cuidador".into(),
        role: mc_domain::Role::Editor,
        revoked_at: None,
        created_at: admin.created_at,
    };
    db.insert_member(&editor).await.unwrap();
    db.update_member_role(editor.id, mc_domain::Role::Viewer)
        .await
        .unwrap();
    assert_eq!(
        db.get_member(editor.id).await.unwrap().unwrap().role,
        mc_domain::Role::Viewer
    );
    db.revoke_member(editor.id, admin.created_at).await.unwrap();
    assert!(db
        .get_member(editor.id)
        .await
        .unwrap()
        .unwrap()
        .revoked_at
        .is_some());
}

#[tokio::test]
async fn updates_profile_patient_info() {
    let (_dir, path) = temp_db();
    let dek = [9u8; 32];
    let db = Database::open(&path, &dek).await.unwrap();
    let (profile, _) = seed_profile_and_member(&db).await;

    let new_birth = NaiveDate::from_ymd_opt(1955, 8, 20).unwrap();
    db.update_profile(
        profile.id,
        Some("Paciente Actualizado"),
        Some(Some(mc_domain::Sex::Male)),
        Some(Some(new_birth)),
    )
    .await
    .unwrap();

    let updated = db.get_profile(profile.id).await.unwrap().unwrap();
    assert_eq!(updated.display_name, "Paciente Actualizado");
    assert_eq!(updated.sex, Some(mc_domain::Sex::Male));
    assert_eq!(updated.birth_date, Some(new_birth));
}

#[tokio::test]
async fn does_not_store_plaintext_on_disk() {
    let (_dir, path) = temp_db();
    let dek = [42u8; 32];
    let db = Database::open(&path, &dek).await.unwrap();
    let (profile, _) = seed_profile_and_member(&db).await;
    let med = sample_medication(profile.id);
    db.save_medication(&med).await.unwrap();
    db.close().await;

    let bytes = std::fs::read(&path).unwrap();
    assert!(!bytes.is_empty());
    assert!(!contains_subslice(&bytes, b"Enalapril"));
    assert!(!contains_subslice(&bytes, b"Paciente de Prueba"));
    assert!(!contains_subslice(&bytes, b"Dra. Perez"));
}

#[tokio::test]
async fn roundtrips_medications() {
    let (_dir, path) = temp_db();
    let dek = [3u8; 32];
    let db = Database::open(&path, &dek).await.unwrap();
    let (profile, _) = seed_profile_and_member(&db).await;

    let mut med = sample_medication(profile.id);
    db.save_medication(&med).await.unwrap();
    let fetched = db.get_medication(med.id).await.unwrap().unwrap();
    assert_eq!(fetched.revisions.len(), 1);
    med.revisions = fetched.revisions.clone();
    assert_eq!(fetched, med);

    med.name = "Enalapril 20".into();
    med.tolerance_minutes = 90;
    med.end_date = Some(NaiveDate::from_ymd_opt(2026, 12, 31).unwrap());
    db.save_medication(&med).await.unwrap();
    let listed = db.list_medications(profile.id).await.unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].revisions.len(), 1);
    assert_eq!(listed[0].tolerance_minutes, 90);
    assert_eq!(listed[0].end_date, med.end_date);

    med.finished_at = Some(Utc::now());
    db.save_medication_version(&med, NaiveDate::from_ymd_opt(2026, 12, 28).unwrap())
        .await
        .unwrap();
    let listed = db.list_medications(profile.id).await.unwrap();
    assert_eq!(listed.len(), 1);
    assert!(listed[0].finished_at.is_some());
    assert_eq!(listed[0].revisions.len(), 2);

    assert!(db.delete_medication(med.id).await.unwrap());
    assert!(db.list_medications(profile.id).await.unwrap().is_empty());
}

#[tokio::test]
async fn versioned_medication_preserves_past_schedule() {
    let (_dir, path) = temp_db();
    let dek = [14u8; 32];
    let db = Database::open(&path, &dek).await.unwrap();
    let (profile, _) = seed_profile_and_member(&db).await;

    let mut med = sample_medication(profile.id);
    med.schedule = MedicationSchedule::Daily {
        times: vec![ScheduledDose {
            time: NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
            dose: None,
        }],
    };
    med.dosage = Some("10 mg".into());
    db.save_medication(&med).await.unwrap();

    // Nueva versión desde 2026-03-10: dos tomas y 20 mg.
    med.dosage = Some("20 mg".into());
    med.schedule = MedicationSchedule::Daily {
        times: vec![
            ScheduledDose {
                time: NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
                dose: None,
            },
            ScheduledDose {
                time: NaiveTime::from_hms_opt(21, 0, 0).unwrap(),
                dose: None,
            },
        ],
    };
    db.save_medication_version(&med, NaiveDate::from_ymd_opt(2026, 3, 10).unwrap())
        .await
        .unwrap();

    let loaded = db.get_medication(med.id).await.unwrap().unwrap();
    assert_eq!(loaded.revisions.len(), 2);
    let slots = derive_dose_slots(
        &[loaded],
        &[],
        NaiveDate::from_ymd_opt(2026, 3, 9).unwrap(),
        NaiveDate::from_ymd_opt(2026, 3, 10).unwrap(),
        Utc::now(),
    );
    assert_eq!(slots.len(), 3);
    assert_eq!(slots[0].expected_dose.as_deref(), Some("10 mg"));
    assert_eq!(slots[1].expected_dose.as_deref(), Some("20 mg"));
    assert_eq!(slots[2].expected_dose.as_deref(), Some("20 mg"));
}

#[tokio::test]
async fn roundtrips_events_and_derives_doses() {
    let (_dir, path) = temp_db();
    let dek = [5u8; 32];
    let db = Database::open(&path, &dek).await.unwrap();
    let (profile, member) = seed_profile_and_member(&db).await;
    let med = sample_medication(profile.id);
    db.save_medication(&med).await.unwrap();

    let date = NaiveDate::from_ymd_opt(2026, 3, 10).unwrap();
    let instants = med.dose_instants_for_local_date(date);

    let taken = Event::medication_taken(
        &med,
        instants[0],
        instants[0] + Duration::minutes(15),
        member.id,
        instants[0] + Duration::minutes(15),
    )
    .unwrap();
    let omitted = Event::medication_omitted(
        &med,
        instants[1],
        member.id,
        instants[1] + Duration::minutes(5),
        Some("sin stock".into()),
    )
    .unwrap();
    let correction = Event::correction(
        profile.id,
        member.id,
        taken.id,
        Some(DoseStatus::Late),
        Some(instants[0] + Duration::minutes(80)),
        Some("hora mal cargada".into()),
        instants[0] + Duration::minutes(90),
    )
    .unwrap();

    let snapshot = MeasurementSnapshot {
        variable_id: "blood_pressure".into(),
        label_key: "variables.blood_pressure.label".into(),
        label: "Presión Arterial".into(),
        unit: None,
        input_type: MeasurementInputType::Composite,
        validation: None,
        sub_fields: vec![
            mc_domain::SubFieldSnapshot {
                key: "sys".into(),
                label_key: "variables.blood_pressure.sys".into(),
                label: "Sistólica".into(),
                unit: Some("mmHg".into()),
                validation: Some(ValidationRange {
                    min: 50.0,
                    max: 250.0,
                    step: None,
                }),
            },
            mc_domain::SubFieldSnapshot {
                key: "dia".into(),
                label_key: "variables.blood_pressure.dia".into(),
                label: "Diastólica".into(),
                unit: Some("mmHg".into()),
                validation: Some(ValidationRange {
                    min: 30.0,
                    max: 150.0,
                    step: None,
                }),
            },
        ],
    };
    let measurement = Event::measurement(
        profile.id,
        member.id,
        MeasurementData {
            variable_id: "blood_pressure".into(),
            values: BTreeMap::from([("sys".to_string(), 120.0), ("dia".to_string(), 80.0)]),
            measured_at: instants[0],
            context: None,
            note: Some("reposo".into()),
            snapshot,
        },
        instants[0] + Duration::minutes(2),
    )
    .unwrap();

    db.insert_events(&[taken.clone(), omitted.clone(), correction.clone(), measurement.clone()])
        .await
        .unwrap();

    let events = db.list_events(profile.id).await.unwrap();
    assert_eq!(events.len(), 4);
    for expected in [&taken, &omitted, &correction, &measurement] {
        assert!(events.contains(expected), "falta el evento {expected:?}");
    }

    let meds = db.list_medications(profile.id).await.unwrap();
    let now = instants[1] + Duration::minutes(10);
    let slots = derive_dose_slots(&meds, &events, date, date, now);
    assert_eq!(slots.len(), 2);
    assert_eq!(slots[0].status, DoseSlotStatus::Late);
    assert_eq!(slots[1].status, DoseSlotStatus::Omitted);
}
