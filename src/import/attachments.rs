use anyhow::Result;
use indicatif::{ProgressBar, ProgressStyle};
use rusqlite::{params_from_iter, Connection};
use std::path::Path;

struct AttachmentRow {
    apple_attachment_id: i64,
    apple_message_id: i64,
    guid: Option<String>,
    filename: Option<String>,
    resolved_path: Option<String>,
    mime_type: Option<String>,
    uti: Option<String>,
    transfer_name: Option<String>,
    total_bytes: Option<i64>,
    file_exists: bool,
    ck_sync_state: i64,
    ck_record_id: Option<String>,
    is_sticker: bool,
    hide_attachment: bool,
}

/// Import attachments from the source database.
///
/// `since_message_rowid`: if Some, only import attachments for source messages with
/// ROWID > this value (incremental). If None, import all attachments (full import).
///
/// Returns the number of attachments imported.
pub fn import_attachments(
    source_conn: &Connection,
    port_db: &mut Connection,
    since_message_rowid: Option<i64>,
) -> Result<u64> {
    let home = std::env::var("HOME").unwrap_or_default();

    let mut source = String::from(
        "FROM message_attachment_join maj JOIN attachment a ON maj.attachment_id = a.rowid",
    );
    if since_message_rowid.is_some() {
        source.push_str(" WHERE maj.message_id > ?1");
    }
    let total: i64 = source_conn.query_row(
        &format!("SELECT COUNT(*) {source}"),
        params_from_iter(since_message_rowid),
        |row| row.get(0),
    )?;
    if total == 0 {
        return Ok(0);
    }

    let progress = ProgressBar::new(total as u64);
    progress.set_style(
        ProgressStyle::with_template("{bar:40.cyan/blue} {pos}/{len} attachments")
            .unwrap_or_else(|_| ProgressStyle::default_bar()),
    );

    let mut stmt = source_conn.prepare(&format!(
        "SELECT a.rowid, a.guid, a.filename, a.mime_type, a.uti, a.transfer_name, a.total_bytes,
                COALESCE(a.ck_sync_state, 0), a.ck_record_id, a.is_sticker, a.hide_attachment,
                maj.message_id
         {source}"
    ))?;
    let rows = stmt.query_map(params_from_iter(since_message_rowid), |row| {
        let filename: Option<String> = row.get(2)?;
        let (resolved_path, file_exists) = resolve_path(filename.as_deref(), &home);
        Ok(AttachmentRow {
            apple_attachment_id: row.get(0)?,
            apple_message_id: row.get(11)?,
            guid: row.get(1)?,
            filename,
            resolved_path,
            mime_type: row.get(3)?,
            uti: row.get(4)?,
            transfer_name: row.get(5)?,
            total_bytes: row.get(6)?,
            file_exists,
            ck_sync_state: row.get(7)?,
            ck_record_id: row.get(8)?,
            is_sticker: row.get(9)?,
            hide_attachment: row.get(10)?,
        })
    })?;

    const BATCH_SIZE: usize = 5_000;
    let mut batch = Vec::with_capacity(BATCH_SIZE);
    let mut count = 0;
    for row in rows {
        progress.inc(1);
        batch.push(row?);
        if batch.len() == BATCH_SIZE {
            count += insert_attachment_batch(port_db, &batch)?;
            batch.clear();
        }
    }

    if !batch.is_empty() {
        count += insert_attachment_batch(port_db, &batch)?;
    }

    progress.finish();
    Ok(count)
}

pub fn resolve_path(filename: Option<&str>, home: &str) -> (Option<String>, bool) {
    let path_str = match filename {
        Some(f) if !f.is_empty() => f,
        _ => return (None, false),
    };

    let resolved = if path_str.starts_with('~') {
        path_str.replacen('~', home, 1)
    } else {
        path_str.to_string()
    };

    let exists = Path::new(&resolved).exists();
    (Some(resolved), exists)
}

fn insert_attachment_batch(port_db: &mut Connection, batch: &[AttachmentRow]) -> Result<u64> {
    let tx = port_db.transaction()?;
    let mut count = 0;
    {
        let mut stmt = tx
            .prepare_cached(
                "INSERT INTO attachments
                    (message_id, apple_attachment_id, guid, filename, resolved_path, mime_type, uti, transfer_name, total_bytes, file_exists, ck_sync_state, ck_record_id, is_sticker, hide_attachment)
                 SELECT id, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14
                 FROM messages WHERE apple_message_id = ?1
                 ON CONFLICT(message_id, apple_attachment_id) DO UPDATE SET
                     guid = excluded.guid,
                     filename = excluded.filename,
                     resolved_path = excluded.resolved_path,
                     mime_type = excluded.mime_type,
                     uti = excluded.uti,
                     transfer_name = excluded.transfer_name,
                     total_bytes = excluded.total_bytes,
                     file_exists = excluded.file_exists,
                     ck_sync_state = excluded.ck_sync_state,
                     ck_record_id = excluded.ck_record_id,
                     is_sticker = excluded.is_sticker,
                     hide_attachment = excluded.hide_attachment",
            )?;

        for row in batch {
            count += stmt.execute((
                row.apple_message_id,
                row.apple_attachment_id,
                row.guid.as_deref(),
                row.filename.as_deref(),
                row.resolved_path.as_deref(),
                row.mime_type.as_deref(),
                row.uti.as_deref(),
                row.transfer_name.as_deref(),
                row.total_bytes,
                row.file_exists,
                row.ck_sync_state,
                row.ck_record_id.as_deref(),
                row.is_sticker,
                row.hide_attachment,
            ))? as u64;
        }
    }

    tx.commit()?;
    Ok(count)
}
