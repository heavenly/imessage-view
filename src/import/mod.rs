use imessage_database::tables::table::get_connection;
use std::fs;
use std::path::PathBuf;

use crate::db;

pub mod attachments;
pub mod contacts;
pub mod messages;

pub fn run_import(force_full: bool) -> anyhow::Result<()> {
    let home = std::env::var("HOME")?;
    let source_path = PathBuf::from(&home).join("Library/Messages/chat.db");
    eprintln!("Source: {:?}", source_path);

    // One read-only snapshot includes committed WAL rows and keeps attachment joins consistent.
    let mut source = get_connection(&source_path).map_err(|err| anyhow::anyhow!("{err}"))?;
    let snapshot = source.transaction()?;
    snapshot.prepare("SELECT ROWID FROM message")?;

    let data_dir = PathBuf::from("data");
    fs::create_dir_all(&data_dir)?;
    let port_path = data_dir.join("imessage.db");

    let existing = if force_full {
        eprintln!("Full reimport requested via --full flag.");
        None
    } else if !port_path.exists() {
        eprintln!("No existing database found. Running full import.");
        None
    } else {
        let conn = db::create_db(&port_path)?;
        if db::has_current_schema(&conn) {
            Some(conn)
        } else {
            eprintln!(
                "Schema outdated (missing attachment unique constraint). Running full import."
            );
            None
        }
    };

    let (mut port_db, since_rowid, mode) = if let Some(conn) = existing {
        let high_water = db::get_high_water_mark(&conn);
        eprintln!("=== Incremental Import (messages after ROWID {high_water}) ===");
        (conn, Some(high_water), "Incremental")
    } else {
        eprintln!("=== Full Import ===");
        (db::drop_and_recreate(&port_path)?, None, "Full")
    };

    let rebuild_fts = since_rowid.is_none() || db::schema::fts_needs_rebuild(&port_db)?;
    if !rebuild_fts {
        db::schema::enable_incremental_fts(&port_db)?;
    }

    let contacts_map = contacts::resolve_contacts();
    eprintln!("Resolved {} contacts", contacts_map.len());

    let message_count =
        messages::import_messages(&snapshot, &mut port_db, contacts_map, since_rowid)
            .map_err(|_| anyhow::anyhow!("message import failed"))?;
    eprintln!("Imported {message_count} messages");

    let count = attachments::import_attachments(&snapshot, &mut port_db, since_rowid)
        .map_err(|_| anyhow::anyhow!("attachment import failed"))?;
    snapshot.commit()?;
    eprintln!("Imported {count} attachments");

    if since_rowid.is_none() {
        eprintln!("Building message indexes...");
        db::schema::create_message_indexes(&port_db)?;
    }
    if rebuild_fts {
        eprintln!("Building search index...");
        port_db.execute(
            "INSERT INTO messages_fts(messages_fts) VALUES('rebuild')",
            [],
        )?;
    }

    // The merge picks the latest name and photo before it computes final counts.
    if message_count > 0 {
        port_db.execute(
            "UPDATE conversations SET last_message_date = (
                 SELECT MAX(date_unix) FROM messages WHERE conversation_id = conversations.id
             )",
            [],
        )?;
    }
    db::queries::merge_duplicate_conversations(&port_db)?;

    eprintln!("{mode} import completed successfully.");
    Ok(())
}
