//! HTTP interface with axum.
//!
//! The origin is a static page that keeps its state in `localStorage`. The
//! target serves the same page and moves the storage to the server:
//!
//! * `GET /api/todo-list` is `localStorage.getItem('todoList')` parsed with
//!   `JSON.parse`, or `{"todo":[],"completed":[]}` when nothing is stored.
//! * `PUT /api/todo-list` is `localStorage.setItem('todoList',
//!   JSON.stringify(data))`: the body replaces the whole stored value.
//! * `GET /health` reports that the service runs.
//! * `/`, `/index.html` and `/resources/...` serve the page and its assets
//!   with the same relative paths as the origin.

use std::sync::Arc;

use axum::Json;
use axum::Router;
use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use serde_json::json;
use tracing::error;

use crate::model::TodoListState;
use crate::service::{ServiceError, TodoService};

/// `index.html` of the origin, unchanged.
pub const INDEX_HTML: &[u8] = include_bytes!("../static/index.html");
/// `resources/css/reset.min.css` of the origin, unchanged.
pub const RESET_CSS: &[u8] = include_bytes!("../static/resources/css/reset.min.css");
/// `resources/css/style.css` of the origin, unchanged.
pub const STYLE_CSS: &[u8] = include_bytes!("../static/resources/css/style.css");
/// `resources/js/main.js` of the origin with the storage calls moved to the
/// API (see `MIGRATION.md`, Deliberate changes).
pub const MAIN_JS: &[u8] = include_bytes!("../static/resources/js/main.js");

const HTML: &str = "text/html; charset=utf-8";
const CSS: &str = "text/css; charset=utf-8";
const JS: &str = "text/javascript; charset=utf-8";

/// Shared state of the handlers.
pub type AppState = Arc<TodoService>;

/// The router of the app.
pub fn router(service: AppState) -> Router {
    Router::new()
        .route("/", get(index))
        .route("/index.html", get(index))
        .route("/resources/css/reset.min.css", get(reset_css))
        .route("/resources/css/style.css", get(style_css))
        .route("/resources/js/main.js", get(main_js))
        .route("/api/todo-list", get(get_todo_list).put(put_todo_list))
        .route("/health", get(health))
        .with_state(service)
}

impl IntoResponse for ServiceError {
    fn into_response(self) -> Response {
        let status = match &self {
            ServiceError::Invalid(_) => StatusCode::UNPROCESSABLE_ENTITY,
            ServiceError::Store(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        if status.is_server_error() {
            error!(error = %self, "todo list storage failed");
        }
        (status, Json(json!({ "error": self.to_string() }))).into_response()
    }
}

async fn get_todo_list(State(service): State<AppState>) -> Result<Json<TodoListState>, ServiceError> {
    Ok(Json(service.load().await?))
}

async fn put_todo_list(
    State(service): State<AppState>,
    Json(state): Json<TodoListState>,
) -> Result<StatusCode, ServiceError> {
    service.replace(&state).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn health() -> Json<serde_json::Value> {
    Json(json!({ "status": "ok" }))
}

async fn index() -> impl IntoResponse {
    asset(HTML, INDEX_HTML)
}

async fn reset_css() -> impl IntoResponse {
    asset(CSS, RESET_CSS)
}

async fn style_css() -> impl IntoResponse {
    asset(CSS, STYLE_CSS)
}

async fn main_js() -> impl IntoResponse {
    asset(JS, MAIN_JS)
}

fn asset(content_type: &'static str, body: &'static [u8]) -> impl IntoResponse {
    ([(header::CONTENT_TYPE, content_type)], body)
}
