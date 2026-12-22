use askama::Template;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Redirect};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::db::queries;
use crate::findmy::{
    default_db_path, default_key_path, extract_localstorage_key, read_friend_locations,
    FindMyConfig, FriendLocation,
};
use crate::state::AppState;

use super::format::{display_initial, format_contact_label, format_contact_value};
use super::partials::{
    build_conversation_shell, format_conversation_start, format_duration, ExportParticipantView,
};

fn canonical_conversation_id(conn: &rusqlite::Connection, conversation_id: i64) -> i64 {
    queries::resolve_canonical_conversation_id(conn, conversation_id)
        .ok()
        .flatten()
        .unwrap_or(conversation_id)
}

fn relative_time(unix: i64) -> String {
    let now = chrono::Utc::now().timestamp();
    let diff = now - unix;
    if diff < 60 {
        "just now".to_string()
    } else if diff < 3600 {
        let m = diff / 60;
        format!("{m}m ago")
    } else if diff < 86400 {
        let h = diff / 3600;
        format!("{h}h ago")
    } else if diff < 604800 {
        let d = diff / 86400;
        format!("{d}d ago")
    } else {
        chrono::DateTime::from_timestamp(unix, 0)
            .map(|dt| dt.format("%b %d, %Y").to_string())
            .unwrap_or_default()
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationRow {
    pub id: i64,
    pub initial: String,
    pub name: String,
    pub last_preview: String,
    pub relative_date: String,
    pub message_count: i64,
    pub is_group: bool,
    pub has_photo: bool,
}

#[derive(Deserialize)]
pub struct IndexQuery {
    pub filter: Option<String>,
}

#[derive(Template)]
#[template(path = "index.html")]
struct IndexTemplate {
    title: String,
    conversations: Vec<ConversationRow>,
    filter: String,
}

#[derive(Template)]
#[template(path = "partials/conversations.html")]
struct ConversationsPartialTemplate {
    conversations: Vec<ConversationRow>,
}

pub fn build_conversation_rows(state: &AppState, filter: Option<&str>) -> Vec<ConversationRow> {
    let conn = state.db.lock().unwrap();
    let list = queries::conversation_list(&conn, filter).unwrap_or_default();

    list.into_iter()
        .map(|c| {
            let name = format_contact_label(c.display_name.as_deref(), c.handle.as_deref());

            let relative_date = c.last_message_date.map(relative_time).unwrap_or_default();
            let last_preview = c.last_message_preview.unwrap_or_default();
            ConversationRow {
                id: c.id,
                initial: display_initial(&name),
                name,
                last_preview,
                relative_date,
                message_count: c.message_count,
                is_group: c.is_group,
                has_photo: c.has_photo,
            }
        })
        .collect()
}

pub async fn index(
    headers: HeaderMap,
    Query(params): Query<IndexQuery>,
    State(state): State<AppState>,
) -> impl IntoResponse {
    let is_htmx = headers.contains_key("hx-request");
    let filter_str = params.filter.unwrap_or_default();
    let filter_ref = if filter_str.is_empty() {
        None
    } else {
        Some(filter_str.as_str())
    };
    let conversations = build_conversation_rows(&state, filter_ref);

    if is_htmx {
        let t = ConversationsPartialTemplate { conversations };
        Html(t.render().unwrap_or_default())
    } else {
        let t = IndexTemplate {
            title: "iMessage Search".to_string(),
            conversations,
            filter: filter_str,
        };
        Html(t.render().unwrap_or_default())
    }
}

#[derive(Template)]
#[template(path = "conversation.html")]
struct ConversationTemplate {
    title: String,
    conversation_id: i64,
    contact_initial: String,
    contact_name: String,
    is_group: bool,
    participant_count: usize,
    participant_summary: String,
    attachment_count: Option<i64>,
    has_photo: bool,
    focus_message_id: Option<i64>,
    export_participants: Vec<ExportParticipantView>,
}

#[derive(Deserialize)]
pub struct ConversationQuery {
    pub focus: Option<i64>,
}

pub async fn conversation(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Query(params): Query<ConversationQuery>,
) -> impl IntoResponse {
    let conn = state.db.lock().unwrap();
    let canonical_id = canonical_conversation_id(&conn, id);
    if canonical_id != id {
        let url = params
            .focus
            .map(|focus| format!("/conversations/{canonical_id}?focus={focus}"))
            .unwrap_or_else(|| format!("/conversations/{canonical_id}"));
        return Redirect::to(&url).into_response();
    }

    let shell = build_conversation_shell(&conn, canonical_id);

    let t = ConversationTemplate {
        title: format!("Conversation with {}", shell.contact_name),
        conversation_id: canonical_id,
        contact_initial: shell.contact_initial,
        contact_name: shell.contact_name,
        is_group: shell.is_group,
        participant_count: shell.participant_count,
        participant_summary: shell.participant_summary,
        attachment_count: None,
        has_photo: shell.has_photo,
        focus_message_id: params.focus,
        export_participants: shell.export_participants,
    };
    Html(t.render().unwrap_or_default()).into_response()
}

#[derive(Deserialize)]
pub struct SearchQuery {
    pub q: Option<String>,
}

#[derive(Template)]
#[template(path = "search.html")]
struct SearchTemplate {
    title: String,
    query: Option<String>,
}

pub async fn search(
    State(_state): State<AppState>,
    Query(params): Query<SearchQuery>,
) -> impl IntoResponse {
    let t = SearchTemplate {
        title: "Search".to_string(),
        query: params.q,
    };
    Html(t.render().unwrap_or_default())
}

#[derive(Template)]
#[template(path = "findmy.html")]
struct FindMyTemplate {
    title: String,
    is_configured: bool,
    has_error: bool,
    error_message: String,
    status_message: String,
    show_extract_button: bool,
    locations: Vec<FriendLocation>,
    locations_json: String,
    updated_at: String,
}

pub async fn findmy(State(state): State<AppState>) -> impl IntoResponse {
    render_findmy_page(&state, String::new())
}

pub async fn extract_findmy_key(State(state): State<AppState>) -> impl IntoResponse {
    let existing_config = state.findmy.read().unwrap().clone();
    let key_path = existing_config
        .as_ref()
        .map(|config| config.key_path.clone())
        .unwrap_or_else(default_key_path);
    let db_path = existing_config
        .as_ref()
        .map(|config| config.db_path.clone())
        .unwrap_or_else(|| default_db_path().unwrap_or_else(|_| PathBuf::from("LocalStorage.db")));

    let key_path_for_task = key_path.clone();
    let db_path_for_task = db_path.clone();
    let extraction = tokio::task::spawn_blocking(move || {
        extract_localstorage_key(&key_path_for_task, &db_path_for_task)
    })
    .await;

    let status_message = match extraction {
        Ok(Ok(result)) => match FindMyConfig::new(result.key_path, Some(db_path)) {
            Ok(config) => {
                *state.findmy.write().unwrap() = Some(config);
                result.message
            }
            Err(err) => format!("Key was captured, but config failed: {err}"),
        },
        Ok(Err(err)) => format!("{err}"),
        Err(err) => format!("Key extraction task failed: {err}"),
    };

    render_findmy_page(&state, status_message)
}

fn render_findmy_page(state: &AppState, status_message: String) -> Html<String> {
    let mut error_message = String::new();
    let mut locations = Vec::new();
    let findmy_config = state.findmy.read().unwrap().clone();

    if let Some(config) = &findmy_config {
        match read_friend_locations(config) {
            Ok(rows) => locations = enrich_findmy_locations(state, rows),
            Err(err) => error_message = err.to_string(),
        }
    }

    let locations_json = serde_json::to_string(&locations).unwrap_or_else(|_| "[]".to_string());
    let is_configured = findmy_config.is_some();
    let has_error = !error_message.is_empty();
    let t = FindMyTemplate {
        title: "Find My".to_string(),
        is_configured,
        has_error,
        error_message,
        status_message,
        show_extract_button: !is_configured || has_error,
        locations,
        locations_json,
        updated_at: chrono::Local::now()
            .format("%b %d, %Y %-I:%M %p")
            .to_string(),
    };
    Html(t.render().unwrap_or_default())
}

fn enrich_findmy_locations(
    state: &AppState,
    mut locations: Vec<FriendLocation>,
) -> Vec<FriendLocation> {
    let conn = state.db.lock().unwrap();

    for location in &mut locations {
        if let Ok(Some(contact)) = queries::find_contact_by_handle(&conn, &location.handle) {
            location.contact_id = Some(contact.id);
            location.display_name = format_contact_value(&contact.name);
            location.initial = display_initial(&location.display_name);
            location.has_photo = contact.has_photo;
            if contact.has_photo {
                location.photo_url = format!("/contacts/{}/photo", contact.id);
            }
        }
    }

    dedupe_findmy_locations(locations)
}

fn dedupe_findmy_locations(locations: Vec<FriendLocation>) -> Vec<FriendLocation> {
    let mut deduped: Vec<FriendLocation> = Vec::new();

    for location in locations {
        if location.findmy_id.is_empty() {
            deduped.push(location);
            continue;
        }

        if let Some(existing) = deduped
            .iter_mut()
            .find(|existing| existing.findmy_id == location.findmy_id)
        {
            if findmy_display_score(&location) > findmy_display_score(existing) {
                *existing = location;
            }
        } else {
            deduped.push(location);
        }
    }

    deduped
}

fn findmy_display_score(location: &FriendLocation) -> u8 {
    let mut score = 0;
    if location.contact_id.is_some() {
        score += 2;
    }
    if location.has_photo {
        score += 2;
    }
    if !location.display_name.contains('@') {
        score += 1;
    }
    if location.display_name != format_contact_value(&location.handle) {
        score += 1;
    }
    score
}

#[derive(Deserialize)]
pub struct AttachmentsQuery {
    pub filter: Option<String>,
    pub sync: Option<String>,
    pub page: Option<u32>,
}

#[derive(Template)]
#[template(path = "attachments.html")]
struct AttachmentsTemplate {
    title: String,
    attachments: Vec<AttachmentView>,
    filter: String,
    page: u32,
    total_pages: u32,
    has_prev: bool,
    has_next: bool,
    total_count: i64,
    image_count: i64,
    video_count: i64,
    audio_count: i64,
    other_count: i64,
    sync_filter: String,
}

#[derive(Debug, Serialize)]
struct AttachmentView {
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
}
pub async fn attachments_page(
    State(state): State<AppState>,
    Query(params): Query<AttachmentsQuery>,
) -> impl IntoResponse {
    const PER_PAGE: i64 = 50;

    let page = params.page.unwrap_or(1).max(1) as i64;
    let filter = params.filter.as_deref().filter(|f| !f.is_empty());

    let conn = state.db.lock().unwrap();

    // Get counts for each category
    let total_count = queries::count_attachments(&conn, None).unwrap_or(0);
    let image_count = queries::count_attachments(&conn, Some("image")).unwrap_or(0);
    let video_count = queries::count_attachments(&conn, Some("video")).unwrap_or(0);
    let audio_count = queries::count_attachments(&conn, Some("audio")).unwrap_or(0);
    let other_count = queries::count_attachments(&conn, Some("other")).unwrap_or(0);

    // Get filtered count
    let filtered_count = queries::count_attachments(&conn, filter).unwrap_or(0);
    let total_pages = ((filtered_count + PER_PAGE - 1) / PER_PAGE) as u32;
    let offset = (page - 1) * PER_PAGE;

    // Get attachments
    let attachments: Vec<AttachmentView> =
        queries::list_attachments(&conn, filter, offset, PER_PAGE)
            .unwrap_or_default()
            .into_iter()
            .map(|a| {
                let mime_category = a.mime_category().to_string();
                let is_image = mime_category == "image";
                let is_video = mime_category == "video";
                let is_audio = mime_category == "audio";
                let has_preview = is_image || is_video;
                AttachmentView {
                    id: a.id,
                    display_name: a.display_name().to_string(),
                    mime_type: a.mime_type.clone(),
                    mime_category,
                    size: a.human_size(),
                    file_exists: a.is_available(),
                    conversation_name: a.conversation_name.clone(),
                    conversation_id: a.conversation_id,
                    date: a.date_formatted(),
                    is_image,
                    is_video,
                    is_audio,
                    has_preview,
                    sync_status: match a.ck_sync_state {
                        0 => "local".to_string(),
                        1 => "icloud".to_string(),
                        2 => "pending".to_string(),
                        _ => "error".to_string(),
                    },
                }
            })
            .collect();

    let t = AttachmentsTemplate {
        title: "Attachments".to_string(),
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
        sync_filter: params.sync.clone().unwrap_or_default(),
    };

    Html(t.render().unwrap_or_default())
}

#[derive(Debug)]
struct ContactInsightDayBar {
    label: String,
    count: i64,
    pct: f64,
    is_peak: bool,
}

struct ContactMoment {
    label: String,
    detail: String,
    date: String,
    message_id: i64,
}

#[derive(Template)]
#[template(path = "contact_insights.html")]
struct ContactInsightsTemplate {
    title: String,
    contact_id: i64,
    contact_name: String,
    contact_initial: String,
    contact_handle: String,
    has_photo: bool,
    has_conversation: bool,
    conversation_link: String,
    inside_jokes: Vec<ContactMoment>,
    shared_firsts: Vec<ContactMoment>,
    marathons: Vec<ContactMoment>,
    sent_count: i64,
    received_count: i64,
    sent_ratio: String,
    received_ratio: String,
    first_message: String,
    last_message: String,
    longest_streak: i64,
    streak_label: String,
    my_starts: i64,
    their_starts: i64,
    my_initiative_pct: f64,
    their_initiative_pct: f64,
    my_initiative_label: String,
    their_initiative_label: String,
    initiative_summary: String,
    day_bars: Vec<ContactInsightDayBar>,
    my_reactions: i64,
    their_reactions: i64,
    trend_label: String,
    trend_summary: String,
    trend_recent: i64,
    trend_prior: i64,
}

fn format_ratio(count: i64, total: i64) -> String {
    if total <= 0 {
        "0%".to_string()
    } else {
        format!("{:.0}%", (count as f64 / total as f64) * 100.0)
    }
}

fn build_initiative_summary(my_starts: i64, their_starts: i64) -> String {
    match my_starts.cmp(&their_starts) {
        std::cmp::Ordering::Greater => "You usually reopen the conversation first.".to_string(),
        std::cmp::Ordering::Less => "They usually reopen the conversation first.".to_string(),
        std::cmp::Ordering::Equal if my_starts == 0 => "No restart moments yet.".to_string(),
        std::cmp::Ordering::Equal => "You both start conversations equally often.".to_string(),
    }
}

fn build_trend(trend: &queries::ContactTrendStats) -> (String, String) {
    match trend.recent_count.cmp(&trend.prior_count) {
        std::cmp::Ordering::Greater => (
            "Increasing".to_string(),
            format!(
                "{} messages in the last 90 days vs {} in the previous 90.",
                trend.recent_count, trend.prior_count
            ),
        ),
        std::cmp::Ordering::Less => (
            "Declining".to_string(),
            format!(
                "{} messages in the last 90 days vs {} in the previous 90.",
                trend.recent_count, trend.prior_count
            ),
        ),
        std::cmp::Ordering::Equal => (
            "Stable".to_string(),
            format!(
                "{} messages in both the last 90 days and the prior 90.",
                trend.recent_count
            ),
        ),
    }
}

pub async fn contact_insights(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Html<String>, StatusCode> {
    tokio::task::spawn_blocking(move || render_contact_insights(state, id))
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

fn render_contact_insights(state: AppState, id: i64) -> Html<String> {
    let conn = state.db.lock().unwrap();

    let contact = queries::get_contact_basic_info(&conn, id)
        .unwrap_or_default()
        .unwrap_or(queries::ContactBasicInfo {
            id,
            name: "Unknown".to_string(),
            handle: "Unknown".to_string(),
            has_photo: false,
        });
    let contact_name = format_contact_value(&contact.name);
    let contact_handle = format_contact_value(&contact.handle);
    let conversation_id = queries::get_contact_conversation_id(&conn, id)
        .unwrap_or_default()
        .map(|id| canonical_conversation_id(&conn, id));

    let (
        sent_count,
        received_count,
        first_message,
        last_message,
        longest_streak,
        my_starts,
        their_starts,
        day_bars,
        my_reactions,
        their_reactions,
        trend_recent,
        trend_prior,
        trend_label,
        trend_summary,
    ) = if let Some(conversation_id) = conversation_id {
        let message_counts =
            queries::get_contact_message_counts(&conn, conversation_id).unwrap_or_default();
        let date_range =
            queries::get_contact_first_last_dates(&conn, conversation_id).unwrap_or_default();
        let longest_streak =
            queries::get_contact_longest_streak(&conn, conversation_id).unwrap_or(0);
        let initiative =
            queries::get_contact_initiative_stats(&conn, conversation_id).unwrap_or_default();
        let weekday_stats =
            queries::get_contact_day_of_week_stats(&conn, conversation_id).unwrap_or_default();
        let max_day_count = weekday_stats.iter().map(|day| day.count).max().unwrap_or(0);
        let day_bars = weekday_stats
            .into_iter()
            .map(|day| ContactInsightDayBar {
                label: day.label,
                count: day.count,
                pct: day.pct,
                is_peak: max_day_count > 0 && day.count == max_day_count,
            })
            .collect();
        let reactions =
            queries::get_contact_reaction_counts(&conn, conversation_id).unwrap_or_default();
        let trend = queries::get_contact_trend_stats(&conn, conversation_id).unwrap_or_default();
        let (trend_label, trend_summary) = build_trend(&trend);

        (
            message_counts.sent,
            message_counts.received,
            date_range
                .first_message
                .unwrap_or_else(|| "N/A".to_string()),
            date_range.last_message.unwrap_or_else(|| "N/A".to_string()),
            longest_streak,
            initiative.my_starts,
            initiative.their_starts,
            day_bars,
            reactions.my_reactions,
            reactions.their_reactions,
            trend.recent_count,
            trend.prior_count,
            trend_label,
            trend_summary,
        )
    } else {
        (
            0,
            0,
            "N/A".to_string(),
            "N/A".to_string(),
            0,
            0,
            0,
            vec![
                ContactInsightDayBar {
                    label: "Mon".to_string(),
                    count: 0,
                    pct: 0.0,
                    is_peak: false,
                },
                ContactInsightDayBar {
                    label: "Tue".to_string(),
                    count: 0,
                    pct: 0.0,
                    is_peak: false,
                },
                ContactInsightDayBar {
                    label: "Wed".to_string(),
                    count: 0,
                    pct: 0.0,
                    is_peak: false,
                },
                ContactInsightDayBar {
                    label: "Thu".to_string(),
                    count: 0,
                    pct: 0.0,
                    is_peak: false,
                },
                ContactInsightDayBar {
                    label: "Fri".to_string(),
                    count: 0,
                    pct: 0.0,
                    is_peak: false,
                },
                ContactInsightDayBar {
                    label: "Sat".to_string(),
                    count: 0,
                    pct: 0.0,
                    is_peak: false,
                },
                ContactInsightDayBar {
                    label: "Sun".to_string(),
                    count: 0,
                    pct: 0.0,
                    is_peak: false,
                },
            ],
            0,
            0,
            0,
            0,
            "Stable".to_string(),
            "No one-on-one conversation data available yet.".to_string(),
        )
    };

    let total_messages = sent_count + received_count;
    let total_starts = my_starts + their_starts;
    let contact_initial = display_initial(&contact_name);
    let (inside_jokes, shared_firsts, marathons) = conversation_id
        .map(|conversation_id| {
            let inside_jokes = queries::get_contact_phrases(&conn, conversation_id)
                .unwrap_or_default()
                .into_iter()
                .map(|phrase| ContactMoment {
                    label: format!("“{}”", phrase.text),
                    detail: format!("{} messages", phrase.count),
                    date: format_conversation_start(phrase.first_unix)
                        .map(|date| format!("First {date}"))
                        .unwrap_or_default(),
                    message_id: phrase.message_id,
                })
                .collect();
            let shared_firsts = queries::get_contact_firsts(&conn, conversation_id)
                .unwrap_or_default()
                .into_iter()
                .map(|first| ContactMoment {
                    label: first.label.to_string(),
                    detail: String::new(),
                    date: format_conversation_start(first.date_unix).unwrap_or_default(),
                    message_id: first.message_id,
                })
                .collect();
            let marathons = queries::get_contact_marathons(&conn, conversation_id)
                .unwrap_or_default()
                .into_iter()
                .map(|marathon| ContactMoment {
                    label: format_duration((marathon.end_unix - marathon.start_unix) as f64),
                    detail: format!("{} sent · {} received", marathon.sent, marathon.received),
                    date: format_conversation_start(marathon.start_unix).unwrap_or_default(),
                    message_id: marathon.message_id,
                })
                .collect();
            (inside_jokes, shared_firsts, marathons)
        })
        .unwrap_or_default();
    let t = ContactInsightsTemplate {
        title: format!("{contact_name} Insights"),
        contact_id: contact.id,
        contact_name,
        contact_initial,
        contact_handle,
        has_photo: contact.has_photo,
        has_conversation: conversation_id.is_some(),
        conversation_link: conversation_id
            .map(|conversation_id| format!("/conversations/{conversation_id}"))
            .unwrap_or_default(),
        inside_jokes,
        shared_firsts,
        marathons,
        sent_count,
        received_count,
        sent_ratio: format_ratio(sent_count, total_messages),
        received_ratio: format_ratio(received_count, total_messages),
        first_message,
        last_message,
        longest_streak,
        streak_label: if longest_streak == 1 {
            "day".to_string()
        } else {
            "days".to_string()
        },
        my_starts,
        their_starts,
        my_initiative_pct: if total_starts > 0 {
            (my_starts as f64 / total_starts as f64) * 100.0
        } else {
            50.0
        },
        their_initiative_pct: if total_starts > 0 {
            (their_starts as f64 / total_starts as f64) * 100.0
        } else {
            50.0
        },
        my_initiative_label: format_ratio(my_starts, total_starts),
        their_initiative_label: format_ratio(their_starts, total_starts),
        initiative_summary: build_initiative_summary(my_starts, their_starts),
        day_bars,
        my_reactions,
        their_reactions,
        trend_label,
        trend_summary,
        trend_recent,
        trend_prior,
    };

    Html(t.render().unwrap_or_default())
}

pub async fn conversation_photo(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> impl IntoResponse {
    let photo = {
        let conn = state.db.lock().unwrap();
        let canonical_id = canonical_conversation_id(&conn, id);
        queries::get_conversation_photo(&conn, canonical_id)
    };

    match photo {
        Ok(Some(queries::ConversationPhoto::ContactBlob(bytes))) => {
            let content_type = if bytes.starts_with(b"\x89PNG") {
                "image/png"
            } else {
                "image/jpeg"
            };
            (
                axum::http::StatusCode::OK,
                [
                    (axum::http::header::CONTENT_TYPE, content_type),
                    (axum::http::header::CACHE_CONTROL, "public, max-age=86400"),
                ],
                bytes,
            )
                .into_response()
        }
        Ok(Some(queries::ConversationPhoto::GroupFilePath(path))) => {
            match tokio::fs::read(&path).await {
                Ok(bytes) => {
                    let content_type = if path.ends_with(".png") {
                        "image/png"
                    } else {
                        "image/jpeg"
                    };
                    (
                        axum::http::StatusCode::OK,
                        [
                            (axum::http::header::CONTENT_TYPE, content_type),
                            (axum::http::header::CACHE_CONTROL, "public, max-age=86400"),
                        ],
                        bytes,
                    )
                        .into_response()
                }
                Err(_) => axum::http::StatusCode::NOT_FOUND.into_response(),
            }
        }
        _ => axum::http::StatusCode::NOT_FOUND.into_response(),
    }
}

pub async fn contact_photo(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> impl IntoResponse {
    let photo = {
        let conn = state.db.lock().unwrap();
        queries::get_contact_photo(&conn, id)
    };

    match photo {
        Ok(Some(bytes)) => {
            let content_type = if bytes.starts_with(b"\x89PNG") {
                "image/png"
            } else {
                "image/jpeg"
            };
            (
                axum::http::StatusCode::OK,
                [
                    (axum::http::header::CONTENT_TYPE, content_type),
                    (axum::http::header::CACHE_CONTROL, "public, max-age=86400"),
                ],
                bytes,
            )
                .into_response()
        }
        _ => axum::http::StatusCode::NOT_FOUND.into_response(),
    }
}
