use anyhow::{Context, Error, Result};
use crabstep::{
    deserializer::{
        constants::END, header::validate_header, number::read_unsigned_int, string::read_string,
    },
    TypedStreamDeserializer,
};
use imessage_database::{
    tables::{
        chat::Chat,
        chat_handle::ChatToHandle,
        handle::Handle,
        messages::Message,
        table::{Cacheable, Table},
    },
    util::typedstream::{as_ns_dictionary, as_nsstring, as_signed_integer, as_type_length_pair},
};
use indicatif::{ProgressBar, ProgressStyle};
use rusqlite::{params_from_iter, Connection, OptionalExtension, Statement};
use std::collections::{BTreeSet, HashMap};

use crate::import::attachments::resolve_path;
use crate::import::contacts::{normalize_handle, ContactInfo};

struct MessageRow {
    apple_message_id: i64,
    guid: String,
    conversation_id: i64,
    sender_id: Option<i64>,
    is_from_me: bool,
    body: Option<String>,
    date_unix: i64,
    service: Option<String>,
    is_reaction: bool,
    reaction_type: Option<i64>,
    associated_message_guid: Option<String>,
    reaction_emoji: Option<String>,
    thread_originator_guid: Option<String>,
    is_edited: bool,
    has_attachments: bool,
    balloon_bundle_id: Option<String>,
}

/// Import messages from the source database.
///
/// `since_rowid`: if Some, only import messages with source ROWID > this value (incremental).
/// If None, import all messages (full import).
///
/// Returns the number of messages imported.
pub fn import_messages(
    source_conn: &Connection,
    port_db: &mut Connection,
    contacts_map: HashMap<String, ContactInfo>,
    since_rowid: Option<i64>,
) -> Result<u64> {
    eprintln!("Importing contacts...");
    let handle_id_map =
        import_contacts(source_conn, port_db, &contacts_map).context("importing contacts")?;
    drop(contacts_map);
    eprintln!("Mapped {} contact handles", handle_id_map.len());

    eprintln!("Caching chat participants...");
    let participant_map = ChatToHandle::cache(source_conn).map_err(Error::msg)?;

    eprintln!("Importing conversations...");
    import_conversations(port_db, &participant_map, &handle_id_map, source_conn)
        .context("importing conversations")?;
    eprintln!("Importing group photos...");
    import_group_photos(port_db, source_conn).context("importing group photos")?;
    eprintln!("Importing conversation participants...");
    import_conversation_participants(port_db, &participant_map, &handle_id_map)
        .context("importing conversation participants")?;

    let count_sql = if since_rowid.is_some() {
        "SELECT COUNT(*) FROM message WHERE ROWID > ?1"
    } else {
        "SELECT COUNT(*) FROM message"
    };
    let total: i64 =
        source_conn.query_row(count_sql, params_from_iter(since_rowid), |row| row.get(0))?;
    if total == 0 {
        return Ok(0);
    }

    let conversation_id_map = build_conversation_id_map(port_db)?;
    eprintln!("Importing {total} messages...");
    let progress = ProgressBar::new(total as u64);
    progress.set_style(
        ProgressStyle::with_template("{bar:40.cyan/blue} {pos}/{len} {msg}")
            .unwrap_or_else(|_| ProgressStyle::default_bar()),
    );

    let mut statement = prepare_message_query(source_conn, since_rowid.is_some())?;
    let body_index = statement.column_count() - 1;
    let rows = statement.query_map(params_from_iter(since_rowid), |row| {
        let message = Message::from_row(row)?;
        let body = row.get_ref(body_index)?.as_blob().ok();
        Ok(process_message(
            message,
            body,
            source_conn,
            &handle_id_map,
            &conversation_id_map,
        ))
    })?;

    let batch_size = if since_rowid.is_some() { 5_000 } else { 50_000 };
    let mut batch = Vec::with_capacity(batch_size.min(total as usize));
    let mut count = 0;
    for result in rows {
        progress.inc(1);
        if let Some(row) = result? {
            batch.push(row);
            count += 1;
        }

        if batch.len() == batch_size {
            insert_message_batch(port_db, &batch)?;
            batch.clear();
        }
    }

    if !batch.is_empty() {
        insert_message_batch(port_db, &batch)?;
    }

    progress.finish();
    Ok(count)
}

fn prepare_message_query(source_conn: &Connection, is_incremental: bool) -> Result<Statement<'_>> {
    let statement = Message::get(source_conn).map_err(Error::msg)?;
    let sql = statement
        .expanded_sql()
        .context("could not expand the message query")?;
    let projection = sql
        .trim()
        .trim_end_matches(';')
        .strip_prefix("SELECT")
        .context("expected a SELECT query for messages")?;

    // Keep the decoder's column order, but let SQLite discard the unused reply-count subquery.
    let columns = statement
        .column_names()
        .into_iter()
        .map(|name| match name {
            "num_replies" => "0 AS num_replies".to_string(),
            _ => format!("\"{}\"", name.replace('"', "\"\"")),
        })
        .collect::<Vec<_>>()
        .join(", ");
    let range = if is_incremental {
        "WHERE ROWID > ?1 ORDER BY ROWID"
    } else {
        "ORDER BY date"
    };

    // Older schemas lack some of these fields. Payloads need the library's URL preview detection.
    let column = |name: &str| -> rusqlite::Result<String> {
        Ok(if source_conn.column_exists(None, "message", name)? {
            format!("m.{name}")
        } else {
            "NULL".to_string()
        })
    };
    let query = format!(
        "SELECT {columns}, import_body FROM (
             SELECT CASE WHEN {payload} IS NULL AND COALESCE({retracted}, 0) = 0
                         THEN {body} END AS import_body, {projection}
         ) {range}",
        payload = column("payload_data")?,
        retracted = column("date_retracted")?,
        body = column("attributedBody")?,
    );
    source_conn
        .prepare(&query)
        .context("preparing message query")
}

fn process_message(
    mut message: Message,
    body: Option<&[u8]>,
    source_conn: &Connection,
    handle_id_map: &HashMap<i64, i64>,
    conversation_id_map: &HashMap<i64, i64>,
) -> Option<MessageRow> {
    let chat_id = message.chat_id? as i64;
    let conversation_id = resolve_conversation_id(chat_id, conversation_id_map);

    decode_message_text(&mut message, body, source_conn);
    if let Some(text) = &mut message.text {
        text.retain(|c| c != '\u{FFFC}' && c != '\u{FFFD}');
    }

    let sender_id = message
        .handle_id
        .map(|id| id as i64)
        .and_then(|id| handle_id_map.get(&id).copied());

    let date_unix = message.date / 1_000_000_000 + 978_307_200;
    let is_from_me = message.is_from_me();
    let is_edited = message.is_edited();
    let has_attachments = message.has_attachments();
    let reaction_type = message.associated_message_type.map(i64::from);
    let is_reaction = reaction_type
        .map(|kind| (1000..=3999).contains(&kind))
        .unwrap_or(false);

    Some(MessageRow {
        apple_message_id: message.rowid as i64,
        guid: message.guid,
        conversation_id,
        sender_id,
        is_from_me,
        body: message.text,
        date_unix,
        service: message.service,
        is_reaction,
        reaction_type,
        associated_message_guid: normalize_associated_guid(
            message.associated_message_guid.as_deref(),
        ),
        reaction_emoji: message.associated_message_emoji,
        thread_originator_guid: message.thread_originator_guid,
        is_edited,
        has_attachments,
        balloon_bundle_id: message.balloon_bundle_id,
    })
}

fn decode_message_text(message: &mut Message, body: Option<&[u8]>, source_conn: &Connection) {
    if !message.is_edited() && !message.has_attachments() && message.balloon_bundle_id.is_none() {
        if let Some(text) = body.and_then(attributed_text) {
            message.text = Some(text);
            return;
        }
    }
    let _ = message.generate_text(source_conn);
}

fn attributed_text(body: &[u8]) -> Option<String> {
    let header = validate_header(body).ok()?;
    let root = body
        .get(header.bytes_consumed..)?
        .strip_prefix(b"\x84\x01@\x84\x84\x84")?;
    if let Some(text) = single_part_text(root) {
        return Some(text.to_owned());
    }

    if !matches!(
        read_string(root).ok()?.value,
        "NSAttributedString" | "NSMutableAttributedString"
    ) || body.last() != Some(&END)
    {
        return None;
    }

    // The first NSString holds the entire text, not just the first formatting range.
    // Require a valid range and dictionary before preferring it over the database text.
    let mut decoder = TypedStreamDeserializer::new(body);
    let mut properties = decoder.iter_root().ok()?;
    let mut string = properties.next()?;
    let text = as_nsstring(&mut string)?;
    as_type_length_pair(&mut properties.next()?)?;
    let mut attributes = properties.next()?;
    let dict = as_ns_dictionary(&mut attributes)?;
    let count = usize::try_from(as_signed_integer(&dict.next()?)?).ok()?;
    for _ in 0..count {
        as_nsstring(&mut dict.next()?)?;
        dict.next()?;
    }
    Some(text.to_owned())
}

fn single_part_text(root: &[u8]) -> Option<&str> {
    // Exact NSArchiver layout: one NSString and one range with just message part 0.
    // The string length counts UTF-8 bytes; the range length counts UTF-16 code units.
    const STRING: &[u8] = b"\x12NSAttributedString\x00\x84\x84\x08NSObject\x00\x85\
                            \x92\x84\x84\x84\x08NSString\x01\x94\x84\x01+";
    const RANGE: &[u8] = b"\x86\x84\x02iI\x01";
    const PART_ZERO: &[u8] = b"\x92\x84\x84\x84\x0cNSDictionary\x00\x94\x84\x01i\x01\
                               \x92\x84\x96\x96\x1d__kIMMessagePartAttributeName\x86\
                               \x92\x84\x84\x84\x08NSNumber\x00\x84\x84\x07NSValue\x00\
                               \x94\x84\x01*\x84\x99\x99\x00\x86\x86\x86";

    let string = root.strip_prefix(STRING)?;
    let text = read_string(string).ok()?;
    let range = string.get(text.bytes_consumed..)?.strip_prefix(RANGE)?;
    let length = read_unsigned_int(range).ok()?;
    if range.get(length.bytes_consumed..)? != PART_ZERO
        || length.value != text.value.encode_utf16().count() as u64
    {
        return None;
    }
    Some(text.value)
}

fn build_conversation_id_map(port_db: &Connection) -> Result<HashMap<i64, i64>> {
    let mut stmt = port_db.prepare(
        "SELECT source_conversation_id, canonical_conversation_id FROM conversation_aliases",
    )?;
    let aliases = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(aliases.collect::<rusqlite::Result<_>>()?)
}

fn resolve_conversation_id(
    source_conversation_id: i64,
    conversation_id_map: &HashMap<i64, i64>,
) -> i64 {
    conversation_id_map
        .get(&source_conversation_id)
        .copied()
        .unwrap_or(source_conversation_id)
}

fn normalize_associated_guid(guid: Option<&str>) -> Option<String> {
    let guid = guid?;
    if let Some(stripped) = guid.strip_prefix("p:") {
        return stripped.split('/').nth(1)?.get(..36).map(str::to_owned);
    }
    if let Some(stripped) = guid.strip_prefix("bp:") {
        return stripped.get(0..36).map(ToString::to_string);
    }
    guid.get(0..36).map(ToString::to_string)
}

fn import_contacts(
    source_conn: &Connection,
    port_db: &mut Connection,
    contacts_map: &HashMap<String, ContactInfo>,
) -> Result<HashMap<i64, i64>> {
    let mut handle_id_map: HashMap<i64, i64> = HashMap::new();
    let tx = port_db.transaction()?;
    {
        let mut stmt = tx.prepare_cached(
            "INSERT INTO contacts (id, handle, display_name, service, person_centric_id, photo)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(handle) DO UPDATE SET
                 display_name = excluded.display_name,
                 service = excluded.service,
                 person_centric_id = excluded.person_centric_id,
                 photo = COALESCE(excluded.photo, contacts.photo)
             RETURNING id",
        )?;
        let mut handles = Handle::get(source_conn).map_err(Error::msg)?;
        for result in handles.query_map([], Handle::from_row)? {
            let handle = result?;
            let source_handle_id = handle.rowid as i64;

            let contact_info = lookup_contact_info(&handle.id, contacts_map);
            let display_name = contact_info.map(|ci| ci.display_name.as_str());
            let photo = contact_info.and_then(|ci| ci.photo.as_deref());

            let destination_contact_id = stmt
                .query_row(
                    (
                        source_handle_id,
                        &handle.id,
                        display_name,
                        None::<&str>,
                        handle.person_centric_id.as_deref(),
                        photo,
                    ),
                    |row| row.get(0),
                )
                .with_context(|| format!("writing contact handle {source_handle_id}"))?;
            handle_id_map.insert(source_handle_id, destination_contact_id);
        }
    }

    tx.commit()?;
    Ok(handle_id_map)
}

fn import_conversations(
    port_db: &mut Connection,
    participant_map: &HashMap<i32, BTreeSet<i32>>,
    handle_id_map: &HashMap<i64, i64>,
    source_conn: &Connection,
) -> Result<()> {
    let tx = port_db.transaction()?;
    {
        let mut stmt = tx
            .prepare_cached(
                "INSERT INTO conversations
                    (id, apple_chat_id, guid, display_name, is_group, service, last_message_date, message_count, participant_count)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, 0, ?7)
                 ON CONFLICT(guid) DO UPDATE SET
                     display_name = excluded.display_name,
                     service = excluded.service,
                     participant_count = excluded.participant_count",
            )?;

        let mut chats = Chat::get(source_conn).map_err(Error::msg)?;
        for result in chats.query_map([], Chat::from_row)? {
            let chat = result?;
            let chat_id = chat.rowid as i64;
            let participant_count = participant_map
                .get(&chat.rowid)
                .into_iter()
                .flatten()
                .filter(|&&id| handle_id_map.contains_key(&i64::from(id)))
                .count() as i64;
            let is_group = participant_count > 1;

            stmt.execute((
                chat_id,
                chat_id,
                chat.chat_identifier.as_str(),
                chat.display_name.as_deref(),
                is_group,
                chat.service_name.as_deref(),
                participant_count,
            ))
            .with_context(|| format!("writing conversation {chat_id}"))?;
        }
    }

    tx.commit()?;
    Ok(())
}

fn import_conversation_participants(
    port_db: &mut Connection,
    participant_map: &HashMap<i32, BTreeSet<i32>>,
    handle_id_map: &HashMap<i64, i64>,
) -> Result<()> {
    let tx = port_db.transaction()?;
    {
        let mut stmt = tx.prepare_cached(
            "INSERT OR IGNORE INTO conversation_participants (conversation_id, contact_id)
             VALUES (?1, ?2)",
        )?;

        for (chat_id, handles) in participant_map {
            for handle_id in handles {
                if let Some(contact_id) = handle_id_map.get(&i64::from(*handle_id)) {
                    stmt.execute((chat_id, contact_id))?;
                }
            }
        }
    }

    tx.commit()?;
    Ok(())
}

fn import_group_photos(port_db: &mut Connection, source_conn: &Connection) -> Result<()> {
    if !source_conn.column_exists(None, "chat", "properties")? {
        return Ok(());
    }

    let mut stmt = source_conn.prepare(
        "SELECT ROWID, properties FROM chat
         WHERE typeof(properties) = 'blob' AND length(properties) > 0",
    )?;
    let mut rows = stmt.query([])?;
    let mut update_stmt =
        port_db.prepare_cached("UPDATE conversations SET group_photo_path = ?1 WHERE id = ?2")?;
    let home = std::env::var("HOME").unwrap_or_default();

    while let Some(row) = rows.next()? {
        let chat_rowid: i64 = row.get(0)?;
        let props = row.get_ref(1)?.as_blob()?;
        let Some(guid) = extract_group_photo_guid(props) else {
            continue;
        };
        if let Some(path) = resolve_group_photo_path(source_conn, &guid, &home)? {
            update_stmt.execute((path, chat_rowid))?;
        }
    }

    Ok(())
}

fn extract_group_photo_guid(props_blob: &[u8]) -> Option<String> {
    let value: plist::Value = plist::from_bytes(props_blob).ok()?;
    let dict = value.as_dictionary()?;
    let guid = dict.get("groupPhotoGuid")?.as_string()?;
    (!guid.is_empty()).then(|| guid.to_string())
}

fn resolve_group_photo_path(
    source_conn: &Connection,
    guid: &str,
    home: &str,
) -> Result<Option<String>> {
    let prefixed_guid = if guid.starts_with("at_") {
        guid.to_string()
    } else {
        format!("at_0_{guid}")
    };

    let mut stmt = source_conn.prepare_cached("SELECT filename FROM attachment WHERE guid = ?1")?;
    let path = stmt
        .query_row([prefixed_guid], |row| {
            let (path, exists) = resolve_path(row.get_ref(0)?.as_str().ok(), home);
            Ok(path.filter(|_| exists))
        })
        .optional()?;
    Ok(path.flatten())
}

fn insert_message_batch(port_db: &mut Connection, batch: &[MessageRow]) -> Result<()> {
    let tx = port_db
        .transaction()
        .context("start message insert transaction")?;
    {
        let mut stmt = tx
            .prepare_cached(
                "INSERT OR REPLACE INTO messages
                    (apple_message_id, guid, conversation_id, sender_id, is_from_me, body, date_unix, service, is_reaction, reaction_type, associated_message_guid, reaction_emoji, thread_originator_guid, is_edited, has_attachments, balloon_bundle_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
            )
            .context("prepare message batch insert")?;

        for row in batch {
            stmt.execute((
                row.apple_message_id,
                row.guid.as_str(),
                row.conversation_id,
                row.sender_id,
                row.is_from_me,
                row.body.as_deref(),
                row.date_unix,
                row.service.as_deref(),
                row.is_reaction,
                row.reaction_type,
                row.associated_message_guid.as_deref(),
                row.reaction_emoji.as_deref(),
                row.thread_originator_guid.as_deref(),
                row.is_edited,
                row.has_attachments,
                row.balloon_bundle_id.as_deref(),
            ))
            .with_context(|| {
                format!(
                    "inserting message {} (guid {}, conversation {})",
                    row.apple_message_id, row.guid, row.conversation_id,
                )
            })?;
        }
    }

    tx.commit().context("commit message batch insert")?;
    Ok(())
}

fn lookup_contact_info<'a>(
    handle_id: &str,
    contacts_map: &'a HashMap<String, ContactInfo>,
) -> Option<&'a ContactInfo> {
    contacts_map
        .get(handle_id)
        .or_else(|| contacts_map.get(&normalize_handle(handle_id)))
}

#[cfg(test)]
fn get_contact_id_by_handle(conn: &Connection, handle: &str) -> rusqlite::Result<i64> {
    conn.query_row(
        "SELECT id FROM contacts WHERE handle = ?1",
        [handle],
        |row| row.get(0),
    )
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::*;
    use crate::db::schema;

    #[test]
    fn test_build_conversation_id_map_includes_aliases() {
        let conn = Connection::open_in_memory().unwrap();
        schema::create_all_tables(&conn).unwrap();

        conn.execute(
            "INSERT INTO conversations (id, apple_chat_id, guid, is_group) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![1_i64, 1_i64, "chat-1", false],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO conversation_aliases (source_conversation_id, canonical_conversation_id) VALUES (?1, ?2)",
            rusqlite::params![2_i64, 1_i64],
        )
        .unwrap();

        let conversation_id_map = build_conversation_id_map(&conn).unwrap();

        assert_eq!(resolve_conversation_id(1, &conversation_id_map), 1);
        assert_eq!(resolve_conversation_id(2, &conversation_id_map), 1);
        assert_eq!(resolve_conversation_id(99, &conversation_id_map), 99);
    }

    #[test]
    fn test_insert_message_batch_accepts_alias_remapped_conversation_id() {
        let mut conn = Connection::open_in_memory().unwrap();
        schema::create_all_tables(&conn).unwrap();

        conn.execute(
            "INSERT INTO conversations (id, apple_chat_id, guid, is_group) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![1_i64, 1_i64, "chat-1", false],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO conversation_aliases (source_conversation_id, canonical_conversation_id) VALUES (?1, ?2)",
            rusqlite::params![2_i64, 1_i64],
        )
        .unwrap();

        let conversation_id_map = build_conversation_id_map(&conn).unwrap();
        let batch = vec![MessageRow {
            apple_message_id: 42,
            guid: "msg-42".to_string(),
            conversation_id: resolve_conversation_id(2, &conversation_id_map),
            sender_id: None,
            is_from_me: true,
            body: Some("hello".to_string()),
            date_unix: 1_700_000_000,
            service: Some("iMessage".to_string()),
            is_reaction: false,
            reaction_type: None,
            associated_message_guid: None,
            reaction_emoji: None,
            thread_originator_guid: None,
            is_edited: false,
            has_attachments: false,
            balloon_bundle_id: None,
        }];

        insert_message_batch(&mut conn, &batch).unwrap();

        let inserted_conversation_id: i64 = conn
            .query_row(
                "SELECT conversation_id FROM messages WHERE apple_message_id = ?1",
                [42_i64],
                |row| row.get(0),
            )
            .unwrap();

        assert_eq!(inserted_conversation_id, 1);
    }

    #[test]
    fn test_get_contact_id_by_handle_returns_existing_contact_id_after_upsert() {
        let conn = Connection::open_in_memory().unwrap();
        schema::create_all_tables(&conn).unwrap();

        conn.execute(
            "INSERT INTO contacts (id, handle, display_name) VALUES (?1, ?2, ?3)",
            rusqlite::params![1792_i64, "+243848371296", "Existing"],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO contacts (id, handle, display_name, service, person_centric_id, photo)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(handle) DO UPDATE SET
                 display_name = excluded.display_name,
                 service = excluded.service,
                 person_centric_id = excluded.person_centric_id,
                 photo = COALESCE(excluded.photo, contacts.photo)",
            rusqlite::params![
                1862_i64,
                "+243848371296",
                "Updated",
                None::<String>,
                None::<String>,
                None::<Vec<u8>>,
            ],
        )
        .unwrap();

        let contact_id = get_contact_id_by_handle(&conn, "+243848371296").unwrap();

        assert_eq!(contact_id, 1792);
    }
}
