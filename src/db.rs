//! Persistence with sqlx and SQLite.
//!
//! The table `storage` replaces the browser `localStorage`: one row per key,
//! the value is a text. The todo list lives under the key `todoList` as the
//! JSON text of the origin, and every save replaces the whole value
//! (`localStorage.setItem('todoList', JSON.stringify(data))`).

use std::str::FromStr;

use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

use crate::model::{STORAGE_KEY, TodoListState};

/// Errors of the storage layer.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("database migration failed: {0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),
    #[error("stored todo list is not valid: {0}")]
    Corrupt(#[from] serde_json::Error),
}

/// Opens the SQLite database at `url`, creates it when missing and applies
/// the migrations.
pub async fn connect(url: &str) -> Result<SqlitePool, StoreError> {
    let options = SqliteConnectOptions::from_str(url)?.create_if_missing(true);
    // An in-memory database exists once per connection, so keep one.
    let max_connections = if url.contains(":memory:") { 1 } else { 5 };
    let pool = SqlitePoolOptions::new()
        .max_connections(max_connections)
        .connect_with(options)
        .await?;
    sqlx::migrate!("./migrations").run(&pool).await?;
    Ok(pool)
}

/// Key/value store with the semantics of `localStorage`.
#[derive(Debug, Clone)]
pub struct Store {
    pool: SqlitePool,
}

impl Store {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    /// `localStorage.getItem(key)`: the stored text or `None`.
    pub async fn get_item(&self, key: &str) -> Result<Option<String>, StoreError> {
        let value = sqlx::query_scalar::<_, String>("SELECT value FROM storage WHERE key = ?")
            .bind(key)
            .fetch_optional(&self.pool)
            .await?;
        Ok(value)
    }

    /// `localStorage.setItem(key, value)`: replaces the whole value.
    pub async fn set_item(&self, key: &str, value: &str) -> Result<(), StoreError> {
        sqlx::query(
            "INSERT INTO storage (key, value) VALUES (?, ?) \
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        )
        .bind(key)
        .bind(value)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Reads the todo list. A missing value gives `{todo: [], completed: []}`;
    /// a value that is not a valid todo list is an error, as `JSON.parse`
    /// failing in the origin.
    pub async fn load(&self) -> Result<TodoListState, StoreError> {
        match self.get_item(STORAGE_KEY).await? {
            Some(text) => Ok(TodoListState::from_json(&text)?),
            None => Ok(TodoListState::default()),
        }
    }

    /// Writes the whole todo list as `JSON.stringify(data)` under `todoList`.
    pub async fn save(&self, state: &TodoListState) -> Result<(), StoreError> {
        self.set_item(STORAGE_KEY, &state.to_json()).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn memory_store() -> Store {
        Store::new(connect("sqlite::memory:").await.unwrap())
    }

    #[tokio::test]
    async fn missing_value_loads_two_empty_lists() {
        let store = memory_store().await;
        assert_eq!(store.get_item(STORAGE_KEY).await.unwrap(), None);
        assert_eq!(store.load().await.unwrap(), TodoListState::default());
    }

    #[tokio::test]
    async fn stores_the_origin_json_under_the_origin_key() {
        let store = memory_store().await;
        let state = TodoListState {
            todo: vec!["a".into(), "b".into()],
            completed: vec!["c".into()],
        };
        store.save(&state).await.unwrap();
        assert_eq!(
            store.get_item("todoList").await.unwrap().as_deref(),
            Some(r#"{"todo":["a","b"],"completed":["c"]}"#)
        );
        assert_eq!(store.load().await.unwrap(), state);
    }

    #[tokio::test]
    async fn save_replaces_the_whole_value() {
        let store = memory_store().await;
        store
            .save(&TodoListState {
                todo: vec!["old".into()],
                completed: vec!["older".into()],
            })
            .await
            .unwrap();
        let next = TodoListState {
            todo: vec![],
            completed: vec!["new".into()],
        };
        store.save(&next).await.unwrap();
        assert_eq!(store.load().await.unwrap(), next);
    }

    #[tokio::test]
    async fn reads_a_value_written_in_the_origin_format() {
        let store = memory_store().await;
        store
            .set_item("todoList", r#"{"todo":["x"],"completed":[]}"#)
            .await
            .unwrap();
        let state = store.load().await.unwrap();
        assert_eq!(state.todo, vec!["x"]);
        assert!(state.completed.is_empty());
    }

    #[tokio::test]
    async fn corrupt_value_is_an_error() {
        let store = memory_store().await;
        store.set_item("todoList", "{not json").await.unwrap();
        assert!(matches!(store.load().await, Err(StoreError::Corrupt(_))));
    }

    #[tokio::test]
    async fn file_database_survives_a_restart() {
        let dir = std::env::temp_dir().join(format!("todo-db-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("restart.db");
        let _ = std::fs::remove_file(&path);
        let url = format!("sqlite://{}", path.display());
        let state = TodoListState {
            todo: vec!["kept".into()],
            completed: vec![],
        };
        {
            let pool = connect(&url).await.unwrap();
            Store::new(pool.clone()).save(&state).await.unwrap();
            pool.close().await;
        }
        let pool = connect(&url).await.unwrap();
        assert_eq!(Store::new(pool.clone()).load().await.unwrap(), state);
        pool.close().await;
        let _ = std::fs::remove_dir_all(&dir);
    }
}
