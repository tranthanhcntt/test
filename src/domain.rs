//! Business rules of the todo list, ported from `resources/js/main.js`.
//!
//! The rules are kept exactly as the origin implements them:
//!
//! * An item is added only when its text is a non-empty string. The text is
//!   not trimmed and duplicates are allowed (`if (value) addItem(value)`).
//! * The add keys are `Enter` and `NumpadEnter` (`e.code`).
//! * A new item is appended to `todo` (`data.todo.push(value)`).
//! * Complete toggles: an item of `todo` moves to the end of `completed`, an
//!   item of `completed` moves back to the end of `todo`.
//! * Items are found by text with `indexOf`, so duplicates resolve to the
//!   first equal entry, and the result is passed to `splice(index, 1)`
//!   without a check for -1. As in JavaScript, `splice(-1, 1)` removes the
//!   last entry of the array.
//! * Lists are shown newest first: entries are rendered in array order and
//!   each one is inserted at the top, so the last entry is shown first.

use validator::Validate;

use crate::model::{ListId, TodoListState};

/// `e.code` values that add the item typed into `#item`.
pub const ADD_KEYS: [&str; 2] = ["Enter", "NumpadEnter"];

/// The text of a new item, validated like the origin (`if (value)`).
#[derive(Debug, Clone, PartialEq, Eq, Validate)]
pub struct NewItem {
    /// The item text exactly as typed; it is not trimmed.
    #[validate(length(min = 1, message = "item text must not be empty"))]
    pub text: String,
}

impl NewItem {
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into() }
    }
}

impl TodoListState {
    /// `addItem(value)`: appends the text to `todo`.
    ///
    /// # Errors
    ///
    /// Returns the validation errors when the text is empty; the state is
    /// then unchanged, as the origin does not call `addItem` at all.
    pub fn add_item(&mut self, item: NewItem) -> Result<(), validator::ValidationErrors> {
        item.validate()?;
        self.todo.push(item.text);
        Ok(())
    }

    /// `removeItem()`: `data[list].splice(data[list].indexOf(text), 1)`.
    pub fn remove_item(&mut self, list: ListId, text: &str) {
        let entries = self.list_mut(list);
        let index = js_index_of(entries, text);
        js_splice_one(entries, index);
    }

    /// `completeItem()`: removes the text from `list` like `remove_item` and
    /// appends it to the end of the other list.
    pub fn complete_item(&mut self, list: ListId, text: &str) {
        self.remove_item(list, text);
        self.list_mut(list.other()).push(text.to_owned());
    }

    /// The order in which the entries of one list are shown, top first.
    ///
    /// `renderTodoList` walks the array in order and `addItemToDOM` inserts
    /// each `<li>` before the first child, so the last entry is on top.
    pub fn display_order(&self, list: ListId) -> Vec<&str> {
        self.list(list).iter().rev().map(String::as_str).collect()
    }
}

/// True when `code` (`KeyboardEvent.code`) adds the item.
pub fn is_add_key(code: &str) -> bool {
    ADD_KEYS.contains(&code)
}

/// True when the value of `#item` is truthy, i.e. a non-empty string.
pub fn should_add(value: &str) -> bool {
    NewItem::new(value).validate().is_ok()
}

/// The keydown rule: an add key and a non-empty value.
pub fn should_add_on_key(code: &str, value: &str) -> bool {
    is_add_key(code) && should_add(value)
}

/// `Array.prototype.indexOf` for strings: the index of the first equal
/// entry, or -1.
pub fn js_index_of(entries: &[String], text: &str) -> isize {
    entries
        .iter()
        .position(|entry| entry == text)
        .and_then(|index| isize::try_from(index).ok())
        .unwrap_or(-1)
}

/// `Array.prototype.splice(start, 1)`: a negative start counts from the end
/// (clamped to 0); a start at or past the end removes nothing.
pub fn js_splice_one(entries: &mut Vec<String>, start: isize) -> Option<String> {
    let len = entries.len();
    let index = if start < 0 {
        len.saturating_sub(start.unsigned_abs())
    } else {
        start.unsigned_abs()
    };
    (index < len).then(|| entries.remove(index))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(todo: &[&str], completed: &[&str]) -> TodoListState {
        TodoListState {
            todo: todo.iter().map(|s| s.to_string()).collect(),
            completed: completed.iter().map(|s| s.to_string()).collect(),
        }
    }

    // QQQ-BR-2, QQQ-ENT-3:C2: non-empty text only, not trimmed, duplicates allowed.

    #[test]
    fn empty_text_is_not_added() {
        let mut list = state(&["a"], &[]);
        let result = list.add_item(NewItem::new(""));
        assert!(result.is_err());
        assert_eq!(list, state(&["a"], &[]), "state unchanged");
    }

    #[test]
    fn empty_text_error_has_the_rule_message() {
        let errors = NewItem::new("").validate().unwrap_err();
        let text = errors.to_string();
        assert!(text.contains("item text must not be empty"), "{text}");
    }

    #[test]
    fn whitespace_only_text_is_added_untrimmed() {
        let mut list = TodoListState::default();
        list.add_item(NewItem::new("  ")).unwrap();
        list.add_item(NewItem::new(" padded ")).unwrap();
        assert_eq!(list.todo, vec!["  ", " padded "]);
    }

    #[test]
    fn duplicates_are_added() {
        let mut list = TodoListState::default();
        list.add_item(NewItem::new("x")).unwrap();
        list.add_item(NewItem::new("x")).unwrap();
        assert_eq!(list.todo, vec!["x", "x"]);
    }

    #[test]
    fn should_add_is_true_only_for_non_empty_values() {
        assert!(!should_add(""));
        assert!(should_add(" "));
        assert!(should_add("0"), "the string \"0\" is truthy in JavaScript");
        assert!(should_add("Buy milk"));
    }

    // QQQ-BR-3: Enter or NumpadEnter adds the item.

    #[test]
    fn enter_and_numpad_enter_are_the_add_keys() {
        assert!(is_add_key("Enter"));
        assert!(is_add_key("NumpadEnter"));
        assert!(!is_add_key("Space"));
        assert!(!is_add_key("Escape"));
        assert!(!is_add_key("enter"), "e.code is compared case-sensitively");
    }

    #[test]
    fn keydown_adds_only_with_add_key_and_value() {
        assert!(should_add_on_key("Enter", "a"));
        assert!(should_add_on_key("NumpadEnter", "a"));
        assert!(!should_add_on_key("Enter", ""));
        assert!(!should_add_on_key("KeyA", "a"));
    }

    // QQQ-ENT-2:C4: push to the end.

    #[test]
    fn add_appends_to_the_end_of_todo() {
        let mut list = state(&["first"], &["done"]);
        list.add_item(NewItem::new("second")).unwrap();
        assert_eq!(list, state(&["first", "second"], &["done"]));
    }

    // QQQ-BR-5: complete toggles the status.

    #[test]
    fn completing_moves_text_to_the_end_of_completed() {
        let mut list = state(&["a", "b"], &["c"]);
        list.complete_item(ListId::Todo, "a");
        assert_eq!(list, state(&["b"], &["c", "a"]));
    }

    #[test]
    fn completing_a_completed_item_moves_it_back_to_the_end_of_todo() {
        let mut list = state(&["a"], &["b", "c"]);
        list.complete_item(ListId::Completed, "b");
        assert_eq!(list, state(&["a", "b"], &["c"]));
    }

    #[test]
    fn completing_twice_restores_the_item_to_todo() {
        let mut list = state(&["a", "b"], &[]);
        list.complete_item(ListId::Todo, "a");
        list.complete_item(ListId::Completed, "a");
        assert_eq!(list, state(&["b", "a"], &[]));
    }

    // QQQ-ENT-2:C5, QQQ-BR-6:C2, QQQ-ENT-3:C4, QQQ-IFC-2:C6: lookup by text.

    #[test]
    fn remove_deletes_the_text_from_its_own_list_only() {
        let mut list = state(&["a", "b"], &["a"]);
        list.remove_item(ListId::Completed, "a");
        assert_eq!(list, state(&["a", "b"], &[]));
    }

    #[test]
    fn duplicates_resolve_to_the_first_equal_entry() {
        let mut list = state(&["x", "y", "x"], &[]);
        list.remove_item(ListId::Todo, "x");
        assert_eq!(list.todo, vec!["y", "x"]);
        assert_eq!(js_index_of(&list.todo, "x"), 1);
    }

    #[test]
    fn missing_text_removes_the_last_entry_like_splice_minus_one() {
        let mut list = state(&["a", "b", "c"], &[]);
        list.remove_item(ListId::Todo, "not there");
        assert_eq!(list.todo, vec!["a", "b"]);
    }

    #[test]
    fn missing_text_on_complete_drops_the_last_entry_and_still_pushes() {
        let mut list = state(&["a", "b"], &[]);
        list.complete_item(ListId::Todo, "b ");
        assert_eq!(list, state(&["a"], &["b "]));
    }

    #[test]
    fn missing_text_on_an_empty_list_removes_nothing() {
        let mut list = TodoListState::default();
        list.remove_item(ListId::Todo, "x");
        assert!(list.is_empty());
    }

    #[test]
    fn js_splice_matches_javascript_for_edge_indices() {
        let mut v: Vec<String> = vec!["a".into(), "b".into()];
        assert_eq!(js_splice_one(&mut v, 5), None);
        assert_eq!(js_splice_one(&mut v, -5).as_deref(), Some("a"));
        assert_eq!(js_splice_one(&mut v, 0).as_deref(), Some("b"));
        assert_eq!(js_splice_one(&mut v, -1), None);
    }

    // QQQ-BR-4:C3: newest first.

    #[test]
    fn display_order_shows_the_last_entry_first() {
        let list = state(&["first", "second", "third"], &["x", "y"]);
        assert_eq!(list.display_order(ListId::Todo), vec!["third", "second", "first"]);
        assert_eq!(list.display_order(ListId::Completed), vec!["y", "x"]);
    }
}
