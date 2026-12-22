pub mod api;
pub mod attachments;
pub mod contacts;
pub mod conversations;
pub mod export;
pub mod format;

use axum::routing::get;
use axum::Router;
use tower_http::services::{ServeDir, ServeFile};

use crate::state::AppState;

pub fn router() -> Router<AppState> {
    let app = ServeFile::new("frontend/dist/index.html");
    Router::new()
        .nest(
            "/api",
            Router::new()
                .route("/conversations", get(api::conversations))
                .route("/conversations/{id}", get(api::conversation))
                .route("/conversations/{id}/messages", get(api::messages))
                .route("/conversations/{id}/insights", get(conversations::insights))
                .route(
                    "/conversations/{id}/attachments",
                    get(api::conversation_attachments),
                )
                .route("/search", get(api::search))
                .route("/search/suggestions", get(api::search_suggestions))
                .route("/attachments", get(api::attachments))
                .route("/findmy", get(api::findmy))
                .route("/recovery", get(api::recovery))
                .route("/contacts/{id}/insights", get(contacts::contact_insights)),
        )
        .route("/conversations/{id}/export", get(export::export_messages))
        .route(
            "/conversations/{id}/photo",
            get(contacts::conversation_photo),
        )
        .route("/contacts/{id}/photo", get(contacts::contact_photo))
        .route("/attachments/download/{id}", get(attachments::download))
        .route("/attachments/preview/{id}", get(attachments::preview))
        .route(
            "/attachments/thumbnail/{id}",
            attachments::thumbnail_route(),
        )
        .nest_service("/assets", ServeDir::new("frontend/dist/assets"))
        .route_service("/", app.clone())
        .route_service("/conversations/{id}", app.clone())
        .route_service("/contacts/{id}", app.clone())
        .route_service("/search", app.clone())
        .route_service("/attachments", app.clone())
        .route_service("/findmy", app.clone())
        .route_service("/recovery", app)
}
