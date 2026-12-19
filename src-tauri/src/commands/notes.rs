//! Notas clínicas libres (`event_type = note`), autoría por miembro y listado.

use std::collections::HashMap;

use chrono::Utc;
use mc_domain::{EventPayloadData, EventType, Role};
use serde::{Deserialize, Serialize};
use tauri::State;
use uuid::Uuid;

use crate::error::CommandError;
use crate::state::{AppState, Session, require_role};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateNoteInput {
    pub text: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteDto {
    pub event_id: String,
    pub text: String,
    pub created_at: String,
    pub recorded_by: Option<String>,
}

pub(crate) async fn list_notes_for_session(
    session: &Session,
) -> Result<Vec<NoteDto>, CommandError> {
    let members: HashMap<Uuid, String> = session
        .db
        .list_members()
        .await?
        .into_iter()
        .map(|member| (member.id, member.display_name))
        .collect();
    let events = session.db.list_events(session.profile.id).await?;
    let mut notes: Vec<NoteDto> = events
        .into_iter()
        .filter(|event| event.event_type == EventType::Note)
        .filter_map(|event| match &event.payload.data {
            EventPayloadData::Note { text } => Some(NoteDto {
                event_id: event.id.to_string(),
                text: text.clone(),
                created_at: event.created_at.to_rfc3339(),
                recorded_by: members.get(&event.recorded_by).cloned(),
            }),
            _ => None,
        })
        .collect();
    notes.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(notes)
}

pub(crate) async fn create_note_for_session(
    session: &Session,
    input: CreateNoteInput,
) -> Result<NoteDto, CommandError> {
    require_role(session, &[Role::Admin, Role::Editor])?;
    let text = input.text.trim().to_string();
    let event = mc_domain::Event::note(
        session.profile.id,
        session.member.id,
        text.clone(),
        Utc::now(),
    )?;
    session.db.insert_event(&event).await?;
    Ok(NoteDto {
        event_id: event.id.to_string(),
        text,
        created_at: event.created_at.to_rfc3339(),
        recorded_by: Some(session.member.display_name.clone()),
    })
}

#[tauri::command]
pub async fn list_notes(state: State<'_, AppState>) -> Result<Vec<NoteDto>, CommandError> {
    let guard = state.session.lock().await;
    let session = guard
        .as_ref()
        .ok_or_else(|| CommandError::new("locked", "el vault está bloqueado"))?;
    list_notes_for_session(session).await
}

#[tauri::command]
pub async fn create_note(
    state: State<'_, AppState>,
    input: CreateNoteInput,
) -> Result<NoteDto, CommandError> {
    let guard = state.session.lock().await;
    let session = guard
        .as_ref()
        .ok_or_else(|| CommandError::new("locked", "el vault está bloqueado"))?;
    create_note_for_session(session, input).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{NaiveDate, TimeZone};
    use chrono_tz::America::Argentina::Buenos_Aires;
    use mc_db::Database;
    use mc_domain::{Member, Profile, Sex};
    use std::path::Path;
    use zeroize::Zeroizing;

    async fn seed_session(dir: &Path, role: Role) -> Session {
        let dek = [13u8; 32];
        let db = Database::open(dir.join("miscontroles.db"), &dek)
            .await
            .unwrap();
        let created_at = Utc.with_ymd_and_hms(2026, 12, 19, 12, 0, 0).unwrap();
        let profile = Profile {
            id: Uuid::now_v7(),
            display_name: "Paciente".into(),
            timezone: Buenos_Aires,
            sex: Some(Sex::Female),
            birth_date: Some(NaiveDate::from_ymd_opt(1960, 5, 12).unwrap()),
            created_at,
        };
        let member = Member {
            id: Uuid::now_v7(),
            display_name: "Cuidador".into(),
            role,
            revoked_at: None,
            created_at,
        };
        db.insert_profile(&profile).await.unwrap();
        db.insert_member(&member).await.unwrap();
        Session {
            db,
            profile,
            member,
            dek: Zeroizing::new(dek),
        }
    }

    #[tokio::test]
    async fn creates_and_lists_notes_with_authorship() {
        let dir = tempfile::tempdir().unwrap();
        let session = seed_session(dir.path(), Role::Editor).await;

        let first = create_note_for_session(
            &session,
            CreateNoteInput {
                text: "  Primera observación  ".into(),
            },
        )
        .await
        .unwrap();
        assert_eq!(first.text, "Primera observación");
        assert_eq!(first.recorded_by.as_deref(), Some("Cuidador"));

        create_note_for_session(
            &session,
            CreateNoteInput {
                text: "Segunda nota".into(),
            },
        )
        .await
        .unwrap();

        let notes = list_notes_for_session(&session).await.unwrap();
        assert_eq!(notes.len(), 2);
        assert!(notes.iter().any(|note| note.text == "Primera observación"));
        assert!(notes.iter().any(|note| note.text == "Segunda nota"));
        assert!(
            notes
                .iter()
                .all(|note| note.recorded_by.as_deref() == Some("Cuidador"))
        );
        assert!(
            notes
                .windows(2)
                .all(|pair| pair[0].created_at >= pair[1].created_at)
        );

        session.db.close().await;
    }

    #[tokio::test]
    async fn viewer_cannot_create_notes_and_empty_text_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let viewer = seed_session(dir.path(), Role::Viewer).await;
        let error = create_note_for_session(
            &viewer,
            CreateNoteInput {
                text: "No permitida".into(),
            },
        )
        .await
        .unwrap_err();
        assert_eq!(error.code, "forbidden");
        assert!(list_notes_for_session(&viewer).await.unwrap().is_empty());
        viewer.db.close().await;

        let dir = tempfile::tempdir().unwrap();
        let editor = seed_session(dir.path(), Role::Editor).await;
        let error = create_note_for_session(&editor, CreateNoteInput { text: "   ".into() })
            .await
            .unwrap_err();
        assert_eq!(error.code, "validation_error");
        editor.db.close().await;
    }
}
