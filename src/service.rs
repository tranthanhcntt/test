//! Todo list service: the state transitions of the origin controller with
//! the save that follows every change (`dataObjectUpdated()` after add,
//! complete and remove).
//!
//! Storage errors are not caught or retried, as in the origin, where no
//! `try`/`catch` surrounds the storage calls: they are returned to the
//! caller.

use tokio::sync::Mutex;
use tracing::info;

use crate::db::{Store, StoreError};
use crate::domain::NewItem;
use crate::model::{ListId, TodoListState};

/// Result type of the service.
pub type Result<T> = std::result::Result<T, ServiceError>;

/// Errors of the service.
#[derive(Debug, thiserror::Error)]
pub enum ServiceError {
    #[error("invalid item: {0}")]
    Invalid(#[from] validator::ValidationErrors),
    #[error(transparent)]
    Store(#[from] StoreError),
}

/// Reads and writes the todo list.
#[derive(Debug)]
pub struct TodoService {
    store: Store,
    /// Serialises read-modify-write cycles, as the single-threaded browser
    /// script did.
    lock: Mutex<()>,
}

impl TodoService {
    pub fn new(store: Store) -> Self {
        Self {
            store,
            lock: Mutex::new(()),
        }
    }

    /// The stored todo list, or two empty lists when nothing is stored.
    ///
    /// # Errors
    ///
    /// Returns `ServiceError::Store` when the database fails or the stored
    /// value is not a valid todo list.
    pub async fn load(&self) -> Result<TodoListState> {
        Ok(self.store.load().await?)
    }

    /// `dataObjectUpdated()`: replaces the whole stored value.
    ///
    /// # Errors
    ///
    /// Returns `ServiceError::Store` when the database fails.
    pub async fn replace(&self, state: &TodoListState) -> Result<()> {
        let _guard = self.lock.lock().await;
        self.store.save(state).await?;
        info!(
            todo = state.todo.len(),
            completed = state.completed.len(),
            "todo list saved"
        );
        Ok(())
    }

    /// `addItem(value)` followed by the save.
    ///
    /// # Errors
    ///
    /// Returns `ServiceError::Invalid` for an empty text (nothing is saved)
    /// and `ServiceError::Store` when the database fails.
    pub async fn add_item(&self, text: &str) -> Result<TodoListState> {
        self.update("item added", |state| state.add_item(NewItem::new(text)))
            .await
    }

    /// `completeItem()` followed by the save.
    ///
    /// # Errors
    ///
    /// Returns `ServiceError::Store` when the database fails.
    pub async fn complete_item(&self, list: ListId, text: &str) -> Result<TodoListState> {
        self.update("item moved", |state| {
            state.complete_item(list, text);
            Ok(())
        })
        .await
    }

    /// `removeItem()` followed by the save.
    ///
    /// # Errors
    ///
    /// Returns `ServiceError::Store` when the database fails.
    pub async fn remove_item(&self, list: ListId, text: &str) -> Result<TodoListState> {
        self.update("item removed", |state| {
            state.remove_item(list, text);
            Ok(())
        })
        .await
    }

    async fn update<F>(&self, event: &'static str, change: F) -> Result<TodoListState>
    where
        F: FnOnce(&mut TodoListState) -> std::result::Result<(), validator::ValidationErrors>,
    {
        let _guard = self.lock.lock().await;
        let mut state = self.store.load().await?;
        change(&mut state)?;
        self.store.save(&state).await?;
        info!(
            todo = state.todo.len(),
            completed = state.completed.len(),
            "{event}"
        );
        Ok(state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::connect;
    use crate::model::STORAGE_KEY;

    async fn service() -> (TodoService, Store) {
        let store = Store::new(connect("sqlite::memory:").await.unwrap());
        (TodoService::new(store.clone()), store)
    }

    async fn stored(store: &Store) -> Option<String> {
        store.get_item(STORAGE_KEY).await.unwrap()
    }

    #[tokio::test]
    async fn add_is_persisted() {
        let (service, store) = service().await;
        service.add_item("Buy milk").await.unwrap();
        assert_eq!(
            stored(&store).await.as_deref(),
            Some(r#"{"todo":["Buy milk"],"completed":[]}"#)
        );
    }

    #[tokio::test]
    async fn empty_add_is_rejected_and_nothing_is_saved() {
        let (service, store) = service().await;
        let result = service.add_item("").await;
        assert!(matches!(result, Err(ServiceError::Invalid(_))));
        assert_eq!(stored(&store).await, None);
    }

    #[tokio::test]
    async fn complete_is_persisted() {
        let (service, store) = service().await;
        service.add_item("a").await.unwrap();
        let state = service.complete_item(ListId::Todo, "a").await.unwrap();
        assert_eq!(state.completed, vec!["a"]);
        assert_eq!(
            stored(&store).await.as_deref(),
            Some(r#"{"todo":[],"completed":["a"]}"#)
        );
    }

    #[tokio::test]
    async fn reopen_is_persisted() {
        let (service, store) = service().await;
        service.add_item("a").await.unwrap();
        service.complete_item(ListId::Todo, "a").await.unwrap();
        service.complete_item(ListId::Completed, "a").await.unwrap();
        assert_eq!(
            stored(&store).await.as_deref(),
            Some(r#"{"todo":["a"],"completed":[]}"#)
        );
    }

    #[tokio::test]
    async fn remove_is_persisted() {
        let (service, store) = service().await;
        service.add_item("a").await.unwrap();
        service.add_item("b").await.unwrap();
        service.remove_item(ListId::Todo, "a").await.unwrap();
        assert_eq!(
            stored(&store).await.as_deref(),
            Some(r#"{"todo":["b"],"completed":[]}"#)
        );
    }

    #[tokio::test]
    async fn replace_writes_the_whole_value() {
        let (service, store) = service().await;
        service.add_item("old").await.unwrap();
        let next = TodoListState {
            todo: vec![],
            completed: vec!["new".into()],
        };
        service.replace(&next).await.unwrap();
        assert_eq!(service.load().await.unwrap(), next);
        assert_eq!(
            stored(&store).await.as_deref(),
            Some(r#"{"todo":[],"completed":["new"]}"#)
        );
    }

    #[tokio::test]
    async fn storage_errors_are_returned_not_swallowed() {
        let (service, store) = service().await;
        store.set_item(STORAGE_KEY, "{broken").await.unwrap();
        assert!(matches!(
            service.load().await,
            Err(ServiceError::Store(StoreError::Corrupt(_)))
        ));
        assert!(matches!(
            service.add_item("a").await,
            Err(ServiceError::Store(StoreError::Corrupt(_)))
        ));
        assert_eq!(stored(&store).await.as_deref(), Some("{broken"), "not overwritten");
    }
}
