//! Tests of the served page: the UI rules of the origin live in the copied
//! `index.html`, `style.css` and `main.js`. These tests fail when a rule is
//! removed from the assets.

use app::api::{INDEX_HTML, MAIN_JS, RESET_CSS, STYLE_CSS};

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).expect("assets are UTF-8")
}

fn html() -> &'static str {
    text(INDEX_HTML)
}

fn css() -> &'static str {
    text(STYLE_CSS)
}

fn js() -> &'static str {
    text(MAIN_JS)
}

/// The body of a JavaScript function `name` of `main.js`.
fn function(name: &str) -> &'static str {
    let source = js();
    let start = source
        .find(&format!("function {name}"))
        .unwrap_or_else(|| panic!("function {name} exists"));
    let rest = &source[start..];
    let end = rest.find("\n}\n").expect("function ends");
    &rest[..end]
}

#[test]
fn embedded_assets_match_the_files_in_static() {
    let root = env!("CARGO_MANIFEST_DIR");
    for (path, bytes) in [
        ("static/index.html", INDEX_HTML),
        ("static/resources/css/reset.min.css", RESET_CSS),
        ("static/resources/css/style.css", STYLE_CSS),
        ("static/resources/js/main.js", MAIN_JS),
    ] {
        let on_disk = std::fs::read(format!("{root}/{path}")).unwrap();
        assert_eq!(on_disk, bytes, "{path}");
    }
}

// QQQ-SCP-3, QQQ-BR-9:C3, QQQ-DEP-2: page shell.

#[test]
fn page_declares_input_button_and_two_empty_lists() {
    let page = html();
    assert!(page.contains(r#"<input type="text" placeholder="Enter an activity.." id="item">"#));
    assert!(page.contains(r#"<button id="add">"#));
    assert!(page.contains(r#"<ul class="todo" id="todo"></ul>"#));
    assert!(page.contains(r#"<ul class="todo" id="completed"></ul>"#));
}

#[test]
fn page_loads_assets_by_the_origin_relative_paths() {
    let page = html();
    assert!(page.contains(r#"href="resources/css/reset.min.css""#));
    assert!(page.contains(r#"href="resources/css/style.css""#));
    assert!(page.contains(r#"<script src="resources/js/main.js"></script>"#));
}

#[test]
fn page_keeps_the_roboto_font_link() {
    assert!(html().contains("https://fonts.googleapis.com/css?family=Roboto:400,500,700"));
}

#[test]
fn reset_stylesheet_is_a_single_minified_line() {
    let reset = text(RESET_CSS);
    assert_eq!(reset.trim_end().lines().count(), 1);
    assert!(!reset.starts_with("/*"), "no header comment, as in the origin");
}

// QQQ-BR-8:C3, QQQ-BR-8:C4: encoding and wrapping.

#[test]
fn page_and_stylesheet_declare_utf8() {
    assert!(html().contains("charset=UTF-8"));
    assert!(css().starts_with("@charset \"UTF-8\";"));
}

#[test]
fn long_text_wraps() {
    assert!(css().contains("word-break: break-word"));
}

// QQQ-BR-9:C1, QQQ-BR-9:C2: empty states.

#[test]
fn empty_lists_show_the_hint_messages() {
    let style = css();
    assert!(style.contains(
        "ul.todo#todo:empty:after {\n  content: 'You have nothing to-do!';"
    ));
    assert!(style.contains(
        "ul.todo#completed:empty:after {\n  content: 'You have yet to complete any tasks.';"
    ));
}

// QQQ-IFC-2:C1, QQQ-BR-2:C1: click on #add.

#[test]
fn click_on_add_adds_only_a_non_empty_value() {
    let source = js();
    assert!(source.contains(
        "document.getElementById('add').addEventListener('click', function() {\n  var value = document.getElementById('item').value;\n  if (value) {\n    addItem(value);\n  }\n});"
    ));
}

// QQQ-IFC-2:C2, QQQ-BR-2:C2, QQQ-BR-3:C1: Enter and NumpadEnter.

#[test]
fn enter_and_numpad_enter_add_a_non_empty_value() {
    let source = js();
    assert!(source.contains("document.getElementById('item').addEventListener('keydown'"));
    assert!(source.contains(
        "if ((e.code === 'Enter' || e.code === 'NumpadEnter') && value) {\n    addItem(value);"
    ));
}

#[test]
fn add_keys_match_the_domain_rule() {
    for key in app::domain::ADD_KEYS {
        assert!(js().contains(&format!("e.code === '{key}'")), "{key}");
    }
}

// QQQ-IFC-2:C3, QQQ-BR-2:C3: addItem.

#[test]
fn add_item_renders_clears_pushes_and_saves_without_trimming() {
    let body = function("addItem");
    let render = body.find("addItemToDOM(value);").unwrap();
    let clear = body.find("document.getElementById('item').value = '';").unwrap();
    let push = body.find("data.todo.push(value);").unwrap();
    let save = body.find("dataObjectUpdated();").unwrap();
    assert!(render < clear && clear < push && push < save);
    assert!(!js().contains(".trim("), "the value is not trimmed");
}

// QQQ-IFC-2:C4, QQQ-BR-4:C2, QQQ-BR-5:C3: complete moves the <li> to the top.

#[test]
fn complete_toggles_and_moves_the_item_to_the_top_of_the_other_list() {
    let body = function("completeItem");
    assert!(body.contains("data.todo.splice(data.todo.indexOf(value), 1);\n    data.completed.push(value);"));
    assert!(body.contains(
        "data.completed.splice(data.completed.indexOf(value), 1);\n    data.todo.push(value);"
    ));
    assert!(body.contains("dataObjectUpdated();"));
    assert!(body.contains("target.insertBefore(item, target.childNodes[0]);"));
}

// QQQ-IFC-2:C5: remove.

#[test]
fn remove_deletes_from_its_list_saves_and_removes_the_li() {
    let body = function("removeItem");
    assert!(body.contains("if (id === 'todo') {\n    data.todo.splice(data.todo.indexOf(value), 1);"));
    assert!(body.contains("data.completed.splice(data.completed.indexOf(value), 1);"));
    let save = body.find("dataObjectUpdated();").unwrap();
    let remove = body.find("parent.removeChild(item);").unwrap();
    assert!(save < remove);
}

// QQQ-IFC-2:C6, QQQ-BR-6:C1, QQQ-BR-6:C2: lookup by innerText without -1 check.

#[test]
fn remove_and_complete_look_up_by_inner_text_without_a_minus_one_check() {
    for name in ["removeItem", "completeItem"] {
        let body = function(name);
        assert!(body.contains("var value = item.innerText;"), "{name}");
        assert!(body.contains(".indexOf(value), 1)"), "{name}");
        assert!(!body.contains("-1"), "{name}");
    }
}

// QQQ-IFC-2:C7, QQQ-ENT-3:C3, QQQ-BR-8:C1, QQQ-BR-8:C2: plain text.

#[test]
fn item_text_is_set_with_inner_text_and_inner_html_only_gets_icons() {
    let source = js();
    assert!(function("addItemToDOM").contains("item.innerText = text;"));
    let inner_html: Vec<&str> = source
        .lines()
        .filter(|line| line.contains("innerHTML"))
        .map(str::trim)
        .collect();
    assert_eq!(inner_html, vec!["remove.innerHTML = removeSVG;", "complete.innerHTML = completeSVG;"]);
}

// QQQ-BR-4:C1: newest at the top.

#[test]
fn new_items_are_inserted_before_the_first_child() {
    assert!(function("addItemToDOM").contains("list.insertBefore(item, list.childNodes[0]);"));
}

// QQQ-IFC-2:C8, QQQ-BP-2: load and render at start-up.

#[test]
fn the_page_loads_the_state_from_the_api_and_renders_it_before_handlers() {
    let source = js();
    let load = source.find("var data = loadTodoList();").unwrap();
    let render = source.find("\nrenderTodoList();").unwrap();
    let handlers = source.find("addEventListener('click', function()").unwrap();
    assert!(load < render && render < handlers);
    let loader = function("loadTodoList");
    assert!(loader.contains("request.open('GET', 'api/todo-list', false);"));
    assert!(loader.contains("return JSON.parse(request.responseText);"));
    let renderer = function("renderTodoList");
    assert!(renderer.contains("addItemToDOM(value);"));
    assert!(renderer.contains("addItemToDOM(value, true);"));
}

// QQQ-IFC-3:C2, QQQ-BR-7:C1: the save replaces the whole value via the API.

#[test]
fn save_puts_the_whole_state_to_the_api() {
    let save = function("dataObjectUpdated");
    assert!(save.contains("var body = JSON.stringify(data);"));
    assert!(save.contains("fetch('api/todo-list', {\n      method: 'PUT'"));
}

#[test]
fn the_page_no_longer_uses_browser_storage() {
    assert!(!js().contains("localStorage"));
}

// QQQ-BR-7:C2, QQQ-IFC-3:C3: every change saves.

#[test]
fn add_remove_and_complete_each_save() {
    for name in ["addItem", "removeItem", "completeItem"] {
        assert!(function(name).contains("dataObjectUpdated();"), "{name}");
    }
}

// QQQ-IFC-3:C4: no try/catch around storage.

#[test]
fn storage_calls_have_no_try_catch() {
    assert!(!js().contains("try {"));
    assert!(!js().contains("catch"));
}
