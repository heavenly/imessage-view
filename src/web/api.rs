use axum::extract::{Path, Query, State};
use axum::Json;
use chrono::DateTime;
use serde::{Deserialize, Serialize};

use crate::db::queries;
use crate::search;
use crate::state::AppState;

use super::format::{display_initial, format_contact_label, format_contact_value};
use super::pages::{self, ConversationRow};
use super::partials::{
    self, ConversationShellData, MessagesData, MessagesQuery, ATTACHMENTS_PER_PAGE,
};

#[derive(Deserialize)]
pub struct ConversationsApiQuery {
    pub filter: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationsResponse {
    pub conversations: Vec<ConversationRow>,
}

pub async fn conversations(
    State(state): State<AppState>,
    Query(params): Query<ConversationsApiQuery>,
) -> Json<ConversationsResponse> {
    let filter = params.filter.as_deref().filter(|value| !value.is_empty());
    Json(ConversationsResponse {
        conversations: pages::build_conversation_rows(&state, filter),
    })
}

#[derive(Deserialize)]
pub struct ConversationApiQuery {
    pub focus: Option<i64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationResponse {
    pub conversation_id: i64,
    pub contact_initial: String,
    pub contact_name: String,
    pub is_group: bool,
    pub primary_contact_id: Option<i64>,
    pub participant_count: usize,
    pub participant_summary: String,
    pub attachment_count: Option<i64>,
    pub has_photo: bool,
    pub focus_message_id: Option<i64>,
    pub export_participants: Vec<partials::ExportParticipantView>,
}

impl ConversationResponse {
    fn from_shell(shell: ConversationShellData, focus_message_id: Option<i64>) -> Self {
        Self {
            conversation_id: shell.conversation_id,
            contact_initial: shell.contact_initial,
            contact_name: shell.contact_name,
            is_group: shell.is_group,
            primary_contact_id: shell.primary_contact_id,
            participant_count: shell.participant_count,
            participant_summary: shell.participant_summary,
            attachment_count: None,
            has_photo: shell.has_photo,
            focus_message_id,
            export_participants: shell.export_participants,
        }
    }
}

pub async fn conversation(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Query(params): Query<ConversationApiQuery>,
) -> Json<ConversationResponse> {
    let conn = state.db.lock().unwrap();
    let conversation_id = canonical_conversation_id(&conn, id);
    let shell = partials::build_conversation_shell(&conn, conversation_id);
    Json(ConversationResponse::from_shell(shell, params.focus))
}

pub async fn messages(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Query(mut params): Query<MessagesQuery>,
) -> Json<MessagesData> {
    params.conversation_id = Some(id);
    let conn = state.db.lock().unwrap();
    Json(partials::build_messages_data(&conn, &params))
}

#[derive(Deserialize)]
pub struct SearchSuggestionsQuery {
    pub filter: String,
    #[serde(default)]
    pub q: String,
}

pub async fn search_suggestions(
    State(state): State<AppState>,
    Query(params): Query<SearchSuggestionsQuery>,
) -> Json<Vec<String>> {
    let conn = state.db.lock().unwrap();
    Json(search::suggestions(&conn, &params.filter, &params.q).unwrap_or_default())
}

#[derive(Deserialize)]
pub struct SearchApiQuery {
    pub q: Option<String>,
    pub page: Option<u32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchConversationHit {
    pub id: i64,
    pub initial: String,
    pub name: String,
    pub is_group: bool,
    pub has_photo: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchMessageHit {
    pub id: i64,
    pub sender_label: String,
    pub conversation_id: i64,
    pub conversation_label: String,
    pub date_formatted: String,
    pub snippet: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResponse {
    pub query: String,
    pub page: u32,
    pub next_page: u32,
    pub has_more: bool,
    pub conversation_results: Vec<SearchConversationHit>,
    pub message_results: Vec<SearchMessageHit>,
    pub total_message_count: usize,
}

const SEARCH_PAGE_SIZE: usize = 20;

pub async fn search(
    State(state): State<AppState>,
    Query(params): Query<SearchApiQuery>,
) -> Json<SearchResponse> {
    let query = params.q.unwrap_or_default();
    let page = params.page.unwrap_or(0);

    if query.trim().is_empty() {
        return Json(SearchResponse {
            query: String::new(),
            page,
            next_page: page + 1,
            has_more: false,
            conversation_results: Vec::new(),
            message_results: Vec::new(),
            total_message_count: 0,
        });
    }

    let conn = state.db.lock().unwrap();
    let conversation_results = if page == 0 {
        queries::conversation_list(&conn, Some(query.trim()))
            .unwrap_or_default()
            .into_iter()
            .take(20)
            .map(|row| {
                let name = format_contact_label(row.display_name.as_deref(), row.handle.as_deref());
                SearchConversationHit {
                    id: row.id,
                    initial: display_initial(&name),
                    name,
                    is_group: row.is_group,
                    has_photo: row.has_photo,
                }
            })
            .collect()
    } else {
        Vec::new()
    };

    let offset = page as usize * SEARCH_PAGE_SIZE;
    let message_results = search::search(&conn, &query, SEARCH_PAGE_SIZE, offset)
        .unwrap_or_default()
        .into_iter()
        .map(search_message_hit)
        .collect::<Vec<_>>();
    let total_message_count = search::search_count(&conn, &query).unwrap_or(0);
    let has_more = offset + message_results.len() < total_message_count;

    Json(SearchResponse {
        query,
        page,
        next_page: page + 1,
        has_more,
        conversation_results,
        message_results,
        total_message_count,
    })
}

fn search_message_hit(row: search::SearchResult) -> SearchMessageHit {
    let sender_label = if row.is_from_me {
        "Me".to_string()
    } else {
        format_contact_label(row.sender_name.as_deref(), row.sender_handle.as_deref())
    };
    let conversation_label = row
        .conversation_name
        .map(|label| format_contact_value(&label))
        .unwrap_or_else(|| format!("Conversation {}", row.conversation_id));

    SearchMessageHit {
        id: row.id,
        sender_label,
        conversation_id: row.conversation_id,
        conversation_label,
        date_formatted: DateTime::from_timestamp(row.date_unix, 0)
            .map(|dt| dt.format("%b %d, %Y").to_string())
            .unwrap_or_else(|| "Unknown date".to_string()),
        snippet: row.highlighted_body.or(row.body).unwrap_or_default(),
    }
}

#[derive(Deserialize)]
pub struct AttachmentsApiQuery {
    pub filter: Option<String>,
    pub sync: Option<String>,
    pub page: Option<u32>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentResponse {
    pub id: i64,
    pub display_name: String,
    pub mime_type: Option<String>,
    pub mime_category: String,
    pub size: String,
    pub file_exists: bool,
    pub conversation_name: Option<String>,
    pub conversation_id: Option<i64>,
    pub date: String,
    pub is_image: bool,
    pub is_video: bool,
    pub is_audio: bool,
    pub has_preview: bool,
    pub sync_status: String,
    pub preview_url: String,
    pub thumbnail_url: String,
    pub download_url: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentsResponse {
    pub attachments: Vec<AttachmentResponse>,
    pub filter: String,
    pub page: u32,
    pub total_pages: u32,
    pub has_prev: bool,
    pub has_next: bool,
    pub total_count: i64,
    pub image_count: i64,
    pub video_count: i64,
    pub audio_count: i64,
    pub other_count: i64,
    pub sync_filter: String,
}

pub async fn attachments(
    State(state): State<AppState>,
    Query(params): Query<AttachmentsApiQuery>,
) -> Json<AttachmentsResponse> {
    const PER_PAGE: i64 = 50;

    let page = params.page.unwrap_or(1).max(1) as i64;
    let filter = params.filter.as_deref().filter(|value| !value.is_empty());
    let conn = state.db.lock().unwrap();
    let total_count = queries::count_attachments(&conn, None).unwrap_or(0);
    let image_count = queries::count_attachments(&conn, Some("image")).unwrap_or(0);
    let video_count = queries::count_attachments(&conn, Some("video")).unwrap_or(0);
    let audio_count = queries::count_attachments(&conn, Some("audio")).unwrap_or(0);
    let other_count = queries::count_attachments(&conn, Some("other")).unwrap_or(0);
    let filtered_count = queries::count_attachments(&conn, filter).unwrap_or(0);
    let total_pages = ((filtered_count + PER_PAGE - 1) / PER_PAGE) as u32;
    let offset = (page - 1) * PER_PAGE;
    let attachments = queries::list_attachments(&conn, filter, offset, PER_PAGE)
        .unwrap_or_default()
        .into_iter()
        .map(attachment_response)
        .collect();

    Json(AttachmentsResponse {
        attachments,
        filter: filter.unwrap_or("").to_string(),
        page: page as u32,
        total_pages: total_pages.max(1),
        has_prev: page > 1,
        has_next: page < total_pages as i64,
        total_count,
        image_count,
        video_count,
        audio_count,
        other_count,
        sync_filter: params.sync.unwrap_or_default(),
    })
}

#[derive(Deserialize)]
pub struct ConversationAttachmentsApiQuery {
    pub page: Option<u32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationAttachmentsResponse {
    pub attachments: Vec<AttachmentResponse>,
    pub conversation_id: i64,
    pub page: u32,
    pub has_more: bool,
}

pub async fn conversation_attachments(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Query(params): Query<ConversationAttachmentsApiQuery>,
) -> Json<ConversationAttachmentsResponse> {
    let page = params.page.unwrap_or(0);
    let offset = (page * ATTACHMENTS_PER_PAGE) as i64;
    let limit = (ATTACHMENTS_PER_PAGE + 1) as i64;
    let conn = state.db.lock().unwrap();
    let conversation_id = canonical_conversation_id(&conn, id);
    let rows = queries::conversation_attachments(&conn, conversation_id, offset, limit)
        .unwrap_or_default();
    let has_more = rows.len() > ATTACHMENTS_PER_PAGE as usize;
    let attachments = rows
        .into_iter()
        .take(ATTACHMENTS_PER_PAGE as usize)
        .map(attachment_response)
        .collect();

    Json(ConversationAttachmentsResponse {
        attachments,
        conversation_id,
        page,
        has_more,
    })
}

#[derive(Deserialize)]
pub struct RecoveryApiQuery {
    pub page: Option<u32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryAttachmentResponse {
    pub id: i64,
    pub display_name: String,
    pub conversation_name: Option<String>,
    pub conversation_id: Option<i64>,
    pub date: String,
    pub size: String,
    pub sync_status: String,
    pub has_backup: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryResponse {
    pub attachments: Vec<RecoveryAttachmentResponse>,
    pub page: u32,
    pub total_pages: u32,
    pub has_prev: bool,
    pub has_next: bool,
    pub total_missing: i64,
    pub icloud_count: i64,
    pub backup_count: i64,
}

pub async fn recovery(
    State(state): State<AppState>,
    Query(params): Query<RecoveryApiQuery>,
) -> Json<RecoveryResponse> {
    const PER_PAGE: i64 = 50;

    let page = params.page.unwrap_or(1).max(1) as i64;
    let offset = (page - 1) * PER_PAGE;
    let conn = state.db.lock().unwrap();
    let total_missing = queries::count_missing_attachments(&conn).unwrap_or(0);
    let icloud_count = queries::count_missing_icloud_attachments(&conn).unwrap_or(0);
    let backup_count = queries::count_missing_with_backup(&conn).unwrap_or(0);
    let total_pages = ((total_missing + PER_PAGE - 1) / PER_PAGE).max(1);
    let attachments = queries::get_missing_attachments(&conn, offset, PER_PAGE)
        .unwrap_or_default()
        .into_iter()
        .map(|row| RecoveryAttachmentResponse {
            id: row.id,
            display_name: row.display_name().to_string(),
            conversation_name: row.conversation_name.clone(),
            conversation_id: row.conversation_id,
            date: row.date_formatted(),
            size: row.human_size(),
            sync_status: match row.ck_sync_state {
                0 => "local".to_string(),
                1 => "icloud".to_string(),
                2 => "pending".to_string(),
                _ => "error".to_string(),
            },
            has_backup: row.backup_source_path.is_some(),
        })
        .collect();

    Json(RecoveryResponse {
        attachments,
        page: page as u32,
        total_pages: total_pages as u32,
        has_prev: page > 1,
        has_next: page < total_pages,
        total_missing,
        icloud_count,
        backup_count,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContactInsightsResponse {
    pub contact_id: i64,
    pub contact_name: String,
    pub contact_handle: String,
    pub contact_initial: String,
    pub has_photo: bool,
    pub has_conversation: bool,
    pub conversation_id: Option<i64>,
    pub conversation_link: Option<String>,
}

pub async fn contact_insights(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Json<ContactInsightsResponse> {
    let conn = state.db.lock().unwrap();
    let contact = queries::get_contact_basic_info(&conn, id)
        .unwrap_or_default()
        .unwrap_or(queries::ContactBasicInfo {
            id,
            name: "Unknown".to_string(),
            handle: "Unknown".to_string(),
            has_photo: false,
        });
    let conversation_id = queries::get_contact_conversation_id(&conn, id).unwrap_or_default();
    let contact_name = format_contact_value(&contact.name);
    let contact_handle = format_contact_value(&contact.handle);

    Json(ContactInsightsResponse {
        contact_id: id,
        contact_initial: display_initial(&contact_name),
        contact_name,
        contact_handle,
        has_photo: contact.has_photo,
        has_conversation: conversation_id.is_some(),
        conversation_id,
        conversation_link: conversation_id
            .map(|conversation_id| format!("/conversations/{conversation_id}")),
    })
}

fn attachment_response(row: queries::AttachmentRow) -> AttachmentResponse {
    let mime_category = row.mime_category().to_string();
    let is_image = mime_category == "image";
    let is_video = mime_category == "video";
    let is_audio = mime_category == "audio";
    AttachmentResponse {
        id: row.id,
        display_name: row.display_name().to_string(),
        mime_type: row.mime_type.clone(),
        mime_category,
        size: row.human_size(),
        file_exists: row.is_available(),
        conversation_name: row.conversation_name.clone(),
        conversation_id: row.conversation_id,
        date: row.date_formatted(),
        is_image,
        is_video,
        is_audio,
        has_preview: is_image || is_video,
        sync_status: match row.ck_sync_state {
            0 => "local".to_string(),
            1 => "icloud".to_string(),
            2 => "pending".to_string(),
            _ => "error".to_string(),
        },
        preview_url: format!("/attachments/preview/{}", row.id),
        thumbnail_url: format!("/attachments/thumbnail/{}", row.id),
        download_url: format!("/attachments/download/{}", row.id),
    }
}

fn canonical_conversation_id(conn: &rusqlite::Connection, conversation_id: i64) -> i64 {
    queries::resolve_canonical_conversation_id(conn, conversation_id)
        .ok()
        .flatten()
        .unwrap_or(conversation_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    use rusqlite::Connection;
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex, RwLock};

    use crate::db::schema;

    fn test_conn() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        schema::create_all_tables(&conn).unwrap();
        conn
    }

    fn seed_basic_conversation(conn: &Connection) {
        conn.execute(
            "INSERT INTO contacts (id, handle, display_name) VALUES (1, '+15550000001', 'Maya')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO conversations (id, guid, display_name, is_group, last_message_date, message_count, participant_count)
             VALUES (10, 'chat10', NULL, 0, 200, 2, 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO conversation_participants (conversation_id, contact_id) VALUES (10, 1)",
            [],
        )
        .unwrap();
    }

    fn seed_messages(conn: &Connection, count: i64) {
        for id in 1..=count {
            conn.execute(
                "INSERT INTO messages (id, guid, conversation_id, sender_id, is_from_me, body, date_unix, is_reaction, has_attachments)
                 VALUES (?1, ?2, 10, 1, ?3, ?4, ?5, 0, 0)",
                rusqlite::params![
                    id,
                    format!("m{id}"),
                    id % 2 == 0,
                    format!("message {id}"),
                    1_700_000_000_i64 + id,
                ],
            )
            .unwrap();
        }
    }

    fn app_state(conn: Connection) -> AppState {
        AppState {
            db: Arc::new(Mutex::new(conn)),
            conversation_insights_cache: Arc::new(RwLock::new(HashMap::new())),
            findmy: Arc::new(RwLock::new(None)),
        }
    }

    #[test]
    fn test_canonical_conversation_id_resolves_alias() {
        let conn = test_conn();
        seed_basic_conversation(&conn);
        conn.execute(
            "INSERT INTO conversation_aliases (source_conversation_id, canonical_conversation_id)
             VALUES (99, 10)",
            [],
        )
        .unwrap();

        assert_eq!(canonical_conversation_id(&conn, 99), 10);
        assert_eq!(canonical_conversation_id(&conn, 10), 10);
        assert_eq!(canonical_conversation_id(&conn, 1234), 1234);
    }

    #[test]
    fn test_conversation_rows_build_api_dto_values() {
        let conn = test_conn();
        seed_basic_conversation(&conn);
        seed_messages(&conn, 1);
        let state = app_state(conn);

        let rows = pages::build_conversation_rows(&state, None);

        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, 10);
        assert_eq!(rows[0].name, "Maya");
        assert_eq!(rows[0].last_preview, "message 1");
        assert_eq!(rows[0].message_count, 2);
    }

    #[test]
    fn test_messages_data_default_page_paginates_chronologically() {
        let conn = test_conn();
        seed_basic_conversation(&conn);
        seed_messages(&conn, 51);
        let params = MessagesQuery {
            conversation_id: Some(10),
            page: Some(0),
            focus: None,
            before: None,
            after: None,
        };

        let data = partials::build_messages_data(&conn, &params);
        let ids = data
            .groups
            .iter()
            .flat_map(|group| group.messages.iter().map(|message| message.id))
            .collect::<Vec<_>>();

        assert!(data.has_more, "expected a next older page");
        assert_eq!(ids.len(), 50);
        assert_eq!(ids.first(), Some(&2));
        assert_eq!(ids.last(), Some(&51));
    }

    #[test]
    fn test_messages_data_focus_includes_focus_marker() {
        let conn = test_conn();
        seed_basic_conversation(&conn);
        seed_messages(&conn, 5);
        let params = MessagesQuery {
            conversation_id: Some(10),
            page: None,
            focus: Some(3),
            before: None,
            after: None,
        };

        let data = partials::build_messages_data(&conn, &params);
        let ids = data
            .groups
            .iter()
            .flat_map(|group| group.messages.iter().map(|message| message.id))
            .collect::<Vec<_>>();

        assert_eq!(data.focus_id, Some(3));
        assert!(ids.contains(&3), "focused message should be included");
    }
}
