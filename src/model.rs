//! Data model of the todo list.
//!
//! The origin keeps one object `data = {todo: [], completed: []}` and stores it
//! in `localStorage` under the key `todoList` as `JSON.stringify(data)`
//! (`resources/js/main.js:2-5`, `51-53`). An item is only its text; its status
//! is the array it belongs to.

use serde::{Deserialize, Serialize};

/// Storage key of the origin (`localStorage.getItem('todoList')`).
pub const STORAGE_KEY: &str = "todoList";

/// The whole todo list state: exactly the two arrays `todo` and `completed`.
///
/// Field order and names match `JSON.stringify(data)` of the origin, so the
/// serialised text is `{"todo":[...],"completed":[...]}`. Items are plain
/// strings without id, timestamp or any other attribute.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TodoListState {
    /// Open items, in insertion order (the last entry is shown first).
    pub todo: Vec<String>,
    /// Completed items, in insertion order (the last entry is shown first).
    pub completed: Vec<String>,
}

/// The list an item belongs to; the DOM ids of the origin are `todo` and
/// `completed`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ListId {
    Todo,
    Completed,
}

impl ListId {
    /// The id as used in the origin (`parent.id`).
    pub fn as_str(self) -> &'static str {
        match self {
            ListId::Todo => "todo",
            ListId::Completed => "completed",
        }
    }

    /// The other list: completing moves an item from `todo` to `completed`
    /// and back.
    pub fn other(self) -> ListId {
        match self {
            ListId::Todo => ListId::Completed,
            ListId::Completed => ListId::Todo,
        }
    }
}

impl TodoListState {
    /// `JSON.stringify(data)` of the origin.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("a struct of string vectors always serialises")
    }

    /// `JSON.parse(localStorage.getItem('todoList'))` of the origin, with the
    /// shape checked: both fields must be present and no other field is
    /// allowed.
    pub fn from_json(text: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(text)
    }

    /// The array of one list.
    pub fn list(&self, id: ListId) -> &Vec<String> {
        match id {
            ListId::Todo => &self.todo,
            ListId::Completed => &self.completed,
        }
    }

    /// The array of one list, mutable.
    pub fn list_mut(&mut self, id: ListId) -> &mut Vec<String> {
        match id {
            ListId::Todo => &mut self.todo,
            ListId::Completed => &mut self.completed,
        }
    }

    /// True when both lists are empty (`renderTodoList` returns early).
    pub fn is_empty(&self) -> bool {
        self.todo.is_empty() && self.completed.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storage_key_is_the_origin_key() {
        assert_eq!(STORAGE_KEY, "todoList");
    }

    #[test]
    fn default_state_has_two_empty_arrays() {
        let state = TodoListState::default();
        assert!(state.todo.is_empty());
        assert!(state.completed.is_empty());
        assert!(state.is_empty());
        assert_eq!(state.to_json(), r#"{"todo":[],"completed":[]}"#);
    }

    #[test]
    fn serialises_like_json_stringify_of_the_origin() {
        let state = TodoListState {
            todo: vec!["Buy milk".into(), "Call mum".into()],
            completed: vec!["Pay rent".into()],
        };
        assert_eq!(
            state.to_json(),
            r#"{"todo":["Buy milk","Call mum"],"completed":["Pay rent"]}"#
        );
    }

    #[test]
    fn items_are_plain_strings_without_other_attributes() {
        let state = TodoListState {
            todo: vec!["a".into()],
            completed: vec![],
        };
        let value: serde_json::Value = serde_json::from_str(&state.to_json()).unwrap();
        assert!(value["todo"][0].is_string());
        let object = value.as_object().unwrap();
        assert_eq!(object.len(), 2, "exactly the fields todo and completed");
    }

    #[test]
    fn parses_a_value_written_by_the_origin() {
        let state =
            TodoListState::from_json(r#"{"todo":["x","<b>y</b>"],"completed":["ü ✓"]}"#).unwrap();
        assert_eq!(state.todo, vec!["x", "<b>y</b>"]);
        assert_eq!(state.completed, vec!["ü ✓"]);
    }

    #[test]
    fn rejects_values_of_another_shape() {
        assert!(TodoListState::from_json("not json").is_err());
        assert!(TodoListState::from_json(r#"{"todo":[]}"#).is_err());
        assert!(TodoListState::from_json(r#"{"todo":[],"completed":[],"x":1}"#).is_err());
        assert!(TodoListState::from_json(r#"{"todo":[{"id":1}],"completed":[]}"#).is_err());
    }

    #[test]
    fn list_ids_match_the_dom_ids_and_toggle() {
        assert_eq!(ListId::Todo.as_str(), "todo");
        assert_eq!(ListId::Completed.as_str(), "completed");
        assert_eq!(ListId::Todo.other(), ListId::Completed);
        assert_eq!(ListId::Completed.other(), ListId::Todo);
    }
}
