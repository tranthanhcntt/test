//! HTTP tests of the API and the served page.

use std::sync::Arc;

use app::api::{INDEX_HTML, MAIN_JS, RESET_CSS, STYLE_CSS, router};
use app::db::{Store, connect};
use app::domain::NewItem;
use app::model::{ListId, STORAGE_KEY, TodoListState};
use app::service::TodoService;
use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use http_body_util::BodyExt;
use tower::ServiceExt;

async fn app() -> (Router, Store) {
    let store = Store::new(connect("sqlite::memory:").await.unwrap());
    let service = Arc::new(TodoService::new(store.clone()));
    (router(service), store)
}

async fn send(app: &Router, request: Request<Body>) -> (StatusCode, Option<String>, Vec<u8>) {
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .map(|value| value.to_str().unwrap().to_owned());
    let body = response.into_body().collect().await.unwrap().to_bytes().to_vec();
    (status, content_type, body)
}

fn get(uri: &str) -> Request<Body> {
    Request::get(uri).body(Body::empty()).unwrap()
}

fn put_json(body: &str) -> Request<Body> {
    Request::builder()
        .method(Method::PUT)
        .uri("/api/todo-list")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_owned()))
        .unwrap()
}

async fn get_state(app: &Router) -> TodoListState {
    let (status, _, body) = send(app, get("/api/todo-list")).await;
    assert_eq!(status, StatusCode::OK);
    serde_json::from_slice(&body).unwrap()
}

/// Does what `dataObjectUpdated()` of the ported page does.
async fn save(app: &Router, state: &TodoListState) {
    let (status, _, _) = send(app, put_json(&state.to_json())).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn first_load_returns_two_empty_lists() {
    let (app, _) = app().await;
    let (status, content_type, body) = send(&app, get("/api/todo-list")).await;
    assert_eq!(status, StatusCode::OK);
    assert!(content_type.unwrap().starts_with("application/json"));
    assert_eq!(body, br#"{"todo":[],"completed":[]}"#);
}

#[tokio::test]
async fn put_replaces_the_whole_value_under_the_todo_list_key() {
    let (app, store) = app().await;
    save(
        &app,
        &TodoListState {
            todo: vec!["a".into()],
            completed: vec!["b".into()],
        },
    )
    .await;
    let next = r#"{"todo":["c"],"completed":[]}"#;
    let (status, _, _) = send(&app, put_json(next)).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(store.get_item(STORAGE_KEY).await.unwrap().as_deref(), Some(next));
    assert_eq!(get_state(&app).await.todo, vec!["c"]);
}

#[tokio::test]
async fn stored_items_are_returned_in_stored_order() {
    let (app, store) = app().await;
    store
        .set_item("todoList", r#"{"todo":["one","two"],"completed":["three"]}"#)
        .await
        .unwrap();
    let state = get_state(&app).await;
    assert_eq!(state.todo, vec!["one", "two"]);
    assert_eq!(state.completed, vec!["three"]);
    assert_eq!(state.display_order(ListId::Todo), vec!["two", "one"]);
}

#[tokio::test]
async fn unicode_and_html_text_round_trip_unchanged() {
    let (app, _) = app().await;
    let state = TodoListState {
        todo: vec!["<img src=x onerror=alert(1)>".into(), "Köpa mjölk ✓ 日本".into()],
        completed: vec![],
    };
    save(&app, &state).await;
    assert_eq!(get_state(&app).await, state);
}

#[tokio::test]
async fn wrong_shape_is_rejected_and_nothing_is_stored() {
    let (app, store) = app().await;
    for body in [
        r#"{"todo":[]}"#,
        r#"{"todo":[],"completed":[],"extra":1}"#,
        r#"{"todo":[1],"completed":[]}"#,
    ] {
        let (status, _, _) = send(&app, put_json(body)).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    }
    let (status, _, _) = send(&app, put_json("not json")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(store.get_item(STORAGE_KEY).await.unwrap(), None);
}

#[tokio::test]
async fn corrupt_stored_value_fails_the_load() {
    let (app, store) = app().await;
    store.set_item(STORAGE_KEY, "{broken").await.unwrap();
    let (status, _, body) = send(&app, get("/api/todo-list")).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    let error: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert!(error["error"].is_string());
}

#[tokio::test]
async fn page_flow_add_complete_reopen_remove_is_saved_after_every_change() {
    let (app, store) = app().await;
    // Load, then each handler changes `data` and calls dataObjectUpdated().
    let mut data = get_state(&app).await;

    data.add_item(NewItem::new("Buy milk")).unwrap();
    save(&app, &data).await;
    data.add_item(NewItem::new("Call mum")).unwrap();
    save(&app, &data).await;
    assert_eq!(
        store.get_item(STORAGE_KEY).await.unwrap().as_deref(),
        Some(r#"{"todo":["Buy milk","Call mum"],"completed":[]}"#)
    );

    data.complete_item(ListId::Todo, "Buy milk");
    save(&app, &data).await;
    assert_eq!(get_state(&app).await.completed, vec!["Buy milk"]);

    data.complete_item(ListId::Completed, "Buy milk");
    save(&app, &data).await;
    assert_eq!(get_state(&app).await.todo, vec!["Call mum", "Buy milk"]);

    data.remove_item(ListId::Todo, "Call mum");
    save(&app, &data).await;
    assert_eq!(
        store.get_item(STORAGE_KEY).await.unwrap().as_deref(),
        Some(r#"{"todo":["Buy milk"],"completed":[]}"#)
    );
}

#[tokio::test]
async fn health_reports_ok() {
    let (app, _) = app().await;
    let (status, _, body) = send(&app, get("/health")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, br#"{"status":"ok"}"#);
}

#[tokio::test]
async fn serves_the_page_and_its_assets_at_the_origin_paths() {
    let (app, _) = app().await;
    let cases: [(&str, &str, &[u8]); 5] = [
        ("/", "text/html; charset=utf-8", INDEX_HTML),
        ("/index.html", "text/html; charset=utf-8", INDEX_HTML),
        ("/resources/css/reset.min.css", "text/css; charset=utf-8", RESET_CSS),
        ("/resources/css/style.css", "text/css; charset=utf-8", STYLE_CSS),
        ("/resources/js/main.js", "text/javascript; charset=utf-8", MAIN_JS),
    ];
    for (uri, expected_type, expected_body) in cases {
        let (status, content_type, body) = send(&app, get(uri)).await;
        assert_eq!(status, StatusCode::OK, "{uri}");
        assert_eq!(content_type.as_deref(), Some(expected_type), "{uri}");
        assert_eq!(body, expected_body, "{uri}");
    }
}

#[tokio::test]
async fn unknown_path_is_not_found() {
    let (app, _) = app().await;
    let (status, _, _) = send(&app, get("/resources/js/missing.js")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
