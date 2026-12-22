use rusqlite::Connection;

pub const CREATE_CONTACTS: &str = "
CREATE TABLE IF NOT EXISTS contacts (
    id INTEGER PRIMARY KEY,
    handle TEXT NOT NULL UNIQUE,
    display_name TEXT,
    service TEXT,
    person_centric_id TEXT,
    photo BLOB
);";

pub const CREATE_CONVERSATIONS: &str = "
CREATE TABLE IF NOT EXISTS conversations (
    id INTEGER PRIMARY KEY,
    apple_chat_id INTEGER,
    guid TEXT UNIQUE,
    display_name TEXT,
    is_group BOOLEAN NOT NULL,
    service TEXT,
    last_message_date INTEGER,
    message_count INTEGER DEFAULT 0,
    participant_count INTEGER DEFAULT 0,
    group_photo_path TEXT
);";

pub const CREATE_CONVERSATION_PARTICIPANTS: &str = "
CREATE TABLE IF NOT EXISTS conversation_participants (
    conversation_id INTEGER REFERENCES conversations(id),
    contact_id INTEGER REFERENCES contacts(id),
    PRIMARY KEY (conversation_id, contact_id)
);";

pub const CREATE_CONVERSATION_ALIASES: &str = "
CREATE TABLE IF NOT EXISTS conversation_aliases (
    source_conversation_id INTEGER PRIMARY KEY,
    canonical_conversation_id INTEGER NOT NULL REFERENCES conversations(id)
);";

pub const CREATE_MESSAGES: &str = "
CREATE TABLE IF NOT EXISTS messages (
    id INTEGER PRIMARY KEY,
    apple_message_id INTEGER UNIQUE,
    guid TEXT UNIQUE,
    conversation_id INTEGER NOT NULL REFERENCES conversations(id),
    sender_id INTEGER REFERENCES contacts(id),
    is_from_me BOOLEAN NOT NULL,
    body TEXT,
    date_unix INTEGER NOT NULL,
    service TEXT,
    is_reaction BOOLEAN DEFAULT FALSE,
    reaction_type INTEGER,
    associated_message_guid TEXT,
    reaction_emoji TEXT,
    thread_originator_guid TEXT,
    is_edited BOOLEAN DEFAULT FALSE,
    has_attachments BOOLEAN DEFAULT FALSE,
    balloon_bundle_id TEXT
);";

pub const CREATE_ATTACHMENTS: &str = "
CREATE TABLE IF NOT EXISTS attachments (
    id INTEGER PRIMARY KEY,
    message_id INTEGER NOT NULL REFERENCES messages(id),
    apple_attachment_id INTEGER,
    guid TEXT,
    filename TEXT,
    resolved_path TEXT,
    mime_type TEXT,
    uti TEXT,
    transfer_name TEXT,
    total_bytes INTEGER,
    file_exists BOOLEAN DEFAULT FALSE,
    ck_sync_state INTEGER DEFAULT 0,
    ck_record_id TEXT,
    is_sticker BOOLEAN DEFAULT FALSE,
    hide_attachment BOOLEAN DEFAULT FALSE,
    backup_source_path TEXT,
    UNIQUE(message_id, apple_attachment_id)
);";

pub const CREATE_MESSAGES_FTS: &str = "
CREATE VIRTUAL TABLE IF NOT EXISTS messages_fts USING fts5(
    body, content='messages', content_rowid='id', tokenize='trigram'
);";

const CREATE_MESSAGE_INDEXES: &[&str] = &[
    "CREATE INDEX IF NOT EXISTS idx_messages_conversation_date ON messages(conversation_id, date_unix DESC, is_reaction)",
    "CREATE INDEX IF NOT EXISTS idx_messages_conv_sender ON messages(conversation_id, is_from_me, sender_id)",
    "CREATE INDEX IF NOT EXISTS idx_messages_sender ON messages(sender_id)",
    "CREATE INDEX IF NOT EXISTS idx_messages_date ON messages(date_unix)",
    "CREATE INDEX IF NOT EXISTS idx_messages_reaction_target ON messages(conversation_id, associated_message_guid, date_unix, id) WHERE is_reaction = TRUE",
];

const CREATE_OTHER_INDEXES: &[&str] = &[
    "CREATE INDEX IF NOT EXISTS idx_conversations_recent ON conversations(last_message_date DESC, id DESC)",
    "CREATE INDEX IF NOT EXISTS idx_attachments_message ON attachments(message_id)",
    "CREATE INDEX IF NOT EXISTS idx_attachments_mime ON attachments(mime_type)",
    "CREATE INDEX IF NOT EXISTS idx_contacts_handle ON contacts(handle)",
];

pub fn create_all_tables(conn: &Connection) -> rusqlite::Result<()> {
    create_tables_for_full_import(conn)?;
    create_message_indexes(conn)
}

pub fn create_message_indexes(conn: &Connection) -> rusqlite::Result<()> {
    let tx = conn.unchecked_transaction()?;
    // The implicit rowid is ascending. Reverse both keys together for newest-first searches.
    let old_date_index: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_index_xinfo('idx_messages_date')
                       WHERE seqno = 0 AND [desc] = 1)",
        [],
        |row| row.get(0),
    )?;
    if old_date_index {
        tx.execute_batch("DROP INDEX idx_messages_date")?;
    }
    for idx in CREATE_MESSAGE_INDEXES {
        tx.execute_batch(idx)?;
    }
    tx.commit()
}

pub fn fts_needs_rebuild(conn: &Connection) -> rusqlite::Result<bool> {
    // An interrupted bulk load can leave committed rows unindexed. The external-content
    // table itself reads from messages; docsize tracks the rows FTS5 actually indexed.
    conn.query_row(
        "SELECT (SELECT MAX(id) FROM messages) IS NOT (SELECT MAX(id) FROM messages_fts_docsize)",
        [],
        |row| row.get(0),
    )
}

pub fn enable_incremental_fts(conn: &Connection) -> rusqlite::Result<()> {
    // REPLACE fires delete triggers only with recursive_triggers enabled.
    conn.execute_batch(
        "PRAGMA recursive_triggers = ON;
         CREATE TEMP TRIGGER messages_fts_delete AFTER DELETE ON main.messages BEGIN
             INSERT INTO messages_fts(messages_fts, rowid, body) VALUES('delete', old.id, old.body);
         END;
         CREATE TEMP TRIGGER messages_fts_insert AFTER INSERT ON main.messages BEGIN
             INSERT INTO messages_fts(rowid, body) VALUES(new.id, new.body);
         END;",
    )
}

pub fn create_tables_for_full_import(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(CREATE_CONTACTS)?;
    conn.execute_batch(CREATE_CONVERSATIONS)?;
    conn.execute_batch(CREATE_CONVERSATION_PARTICIPANTS)?;
    conn.execute_batch(CREATE_CONVERSATION_ALIASES)?;
    conn.execute_batch(CREATE_MESSAGES)?;
    conn.execute_batch(CREATE_ATTACHMENTS)?;
    conn.execute_batch(CREATE_MESSAGES_FTS)?;
    ensure_column(conn, "messages", "associated_message_guid", "TEXT")?;
    ensure_column(conn, "messages", "reaction_emoji", "TEXT")?;
    for idx in CREATE_OTHER_INDEXES {
        conn.execute_batch(idx)?;
    }
    Ok(())
}

fn ensure_column(
    conn: &Connection,
    table: &str,
    column_name: &str,
    column_type: &str,
) -> rusqlite::Result<()> {
    let pragma = format!("PRAGMA table_info({table})");
    let mut stmt = conn.prepare(&pragma)?;
    let columns = stmt
        .query_map([], |row| row.get::<_, String>(1))?
        .collect::<Result<Vec<_>, _>>()?;

    if columns.iter().any(|col| col == column_name) {
        return Ok(());
    }

    let sql = format!("ALTER TABLE {table} ADD COLUMN {column_name} {column_type}");
    conn.execute(&sql, [])?;
    Ok(())
}

pub fn drop_all_tables(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "DROP TABLE IF EXISTS messages_fts;
         DROP TABLE IF EXISTS attachments;
         DROP TABLE IF EXISTS messages;
         DROP TABLE IF EXISTS conversation_aliases;
         DROP TABLE IF EXISTS conversation_participants;
         DROP TABLE IF EXISTS conversations;
         DROP TABLE IF EXISTS contacts;",
    )?;
    Ok(())
}
