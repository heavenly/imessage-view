pub mod api;
pub mod attachments;
pub mod export;
pub mod format;
pub mod pages;
pub mod partials;
pub mod recovery;

use axum::routing::{get, post};
use axum::Router;
use tower_http::services::ServeDir;

use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .nest(
            "/api",
            Router::new()
                .route("/conversations", get(api::conversations))
                .route("/conversations/{id}", get(api::conversation))
                .route("/conversations/{id}/messages", get(api::messages))
                .route(
                    "/conversations/{id}/attachments",
                    get(api::conversation_attachments),
                )
                .route("/search", get(api::search))
                .route("/search/suggestions", get(api::search_suggestions))
                .route("/attachments", get(api::attachments))
                .route("/recovery", get(api::recovery))
                .route("/contacts/{id}/insights", get(api::contact_insights)),
        )
        .route("/", get(pages::index))
        .route("/conversations/{id}", get(pages::conversation))
        .route("/conversations/{id}/export", get(export::export_messages))
        .route("/conversations/{id}/photo", get(pages::conversation_photo))
        .route("/contacts/{id}", get(pages::contact_insights))
        .route("/contacts/{id}/photo", get(pages::contact_photo))
        .route("/findmy", get(pages::findmy))
        .route("/findmy/extract-key", post(pages::extract_findmy_key))
        .route("/search", get(pages::search))
        .route("/attachments", get(pages::attachments_page))
        .route("/attachments/download/{id}", get(attachments::download))
        .route("/attachments/preview/{id}", get(attachments::preview))
        .route("/attachments/thumbnail/{id}", attachments::thumbnail_route())
        .route("/recovery", get(recovery::recovery_page))
        .route("/partials/messages", get(partials::messages_partial))
        .route(
            "/partials/conversations",
            get(partials::conversations_partial),
        )
        .route(
            "/partials/search-results",
            get(partials::search_results_partial),
        )
        .route(
            "/partials/conversation-attachments",
            get(partials::conversation_attachments_partial),
        )
        .route(
            "/partials/conversation-panel",
            get(partials::conversation_panel_partial),
        )
        .route(
            "/partials/conversation-insights",
            get(partials::conversation_insights_partial),
        )
        .route(
            "/partials/unified-search",
            get(partials::unified_search_partial),
        )
        .nest_service("/static", ServeDir::new("static"))
}
