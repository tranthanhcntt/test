-- Key/value store that replaces the browser localStorage of the origin.
-- The origin keeps the whole todo list under the key 'todoList' as
-- JSON.stringify(data); the same key and the same JSON text are stored here.
CREATE TABLE IF NOT EXISTS storage (
    key   TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
);
