CREATE TABLE IF NOT EXISTS spelling (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    language TEXT,
    skip_uppercase INTEGER NOT NULL,
    ignored_words TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS startup (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    settings TEXT NOT NULL
);
