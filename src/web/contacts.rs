use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Json;
use serde::Serialize;

use crate::db::queries;
use crate::state::AppState;

use super::conversations::{canonical_conversation_id, format_conversation_start, format_duration};
use super::format::{display_initial, format_contact_value};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ContactInsightDayBar {
    label: String,
    count: i64,
    pct: f64,
    is_peak: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ContactMoment {
    label: String,
    detail: String,
    date: String,
    message_id: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContactInsights {
    contact_id: i64,
    contact_name: String,
    contact_initial: String,
    contact_handle: String,
    has_photo: bool,
    has_conversation: bool,
    conversation_id: Option<i64>,
    conversation_link: Option<String>,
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
) -> Result<Json<ContactInsights>, StatusCode> {
    tokio::task::spawn_blocking(move || build_contact_insights(state, id))
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

fn build_contact_insights(state: AppState, id: i64) -> Json<ContactInsights> {
    let conn = state.background_db.lock().unwrap();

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
            Vec::new(),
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
    Json(ContactInsights {
        contact_id: contact.id,
        contact_name,
        contact_initial,
        contact_handle,
        has_photo: contact.has_photo,
        has_conversation: conversation_id.is_some(),
        conversation_id,
        conversation_link: conversation_id.map(|id| format!("/conversations/{id}")),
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
    })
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
