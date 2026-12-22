use rusqlite::{Connection, OpenFlags, Statement};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use tracing::warn;

#[derive(Default)]
pub struct ContactInfo {
    pub display_name: String,
    pub photo: Option<Arc<Vec<u8>>>,
}

pub fn resolve_for_handles(source: &Connection) -> HashMap<String, ContactInfo> {
    let handles = match handle_keys(source) {
        Ok(handles) => handles,
        Err(e) => {
            warn!("Could not read iMessage handles, resolving all contacts: {e}");
            return resolve_contacts();
        }
    };
    if handles.is_empty() {
        return HashMap::new();
    }
    resolve_matching(Some(&handles))
}

fn handle_keys(source: &Connection) -> rusqlite::Result<HashSet<String>> {
    let mut stmt = source.prepare("SELECT id FROM handle WHERE id IS NOT NULL")?;
    let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
    let mut handles = HashSet::new();
    for row in rows {
        let handle = row?;
        handles.insert(normalize_handle(&handle));
        handles.insert(handle);
    }
    handles.remove("");
    Ok(handles)
}

pub fn resolve_contacts() -> HashMap<String, ContactInfo> {
    resolve_matching(None)
}

fn resolve_matching(handles: Option<&HashSet<String>>) -> HashMap<String, ContactInfo> {
    let mut contacts = HashMap::new();

    let db_paths = match find_addressbook_dbs() {
        Ok(paths) => paths,
        Err(e) => {
            warn!("Could not search for AddressBook databases: {e}");
            return contacts;
        }
    };

    if db_paths.is_empty() {
        warn!("No AddressBook databases found");
        return contacts;
    }

    let nickname_photos = load_imessage_nickname_photos(handles);
    for db_path in &db_paths {
        if let Err(e) = load_contacts_from_db(db_path, handles, &nickname_photos, &mut contacts) {
            warn!("Could not read AddressBook at {}: {e}", db_path.display());
        }
    }

    if !nickname_photos.is_empty() {
        eprintln!(
            "Loaded {} iMessage profile photos from NickNameCache",
            nickname_photos.len()
        );
        for (handle, photo) in nickname_photos {
            contacts.entry(handle).or_default().photo = Some(Arc::new(photo));
        }
    }

    contacts
}

fn find_addressbook_dbs() -> Result<Vec<PathBuf>, std::io::Error> {
    let home =
        std::env::var("HOME").map_err(|e| std::io::Error::new(std::io::ErrorKind::NotFound, e))?;
    let base = PathBuf::from(&home).join("Library/Application Support/AddressBook");
    let mut paths = Vec::new();

    let direct = base.join("AddressBook-v22.abcddb");
    if direct.exists() {
        paths.push(direct);
    }

    let pattern = base.join("Sources/*/AddressBook-v22.abcddb");
    let pattern_str = pattern.to_string_lossy().to_string();
    match glob::glob(&pattern_str) {
        Ok(entries) => {
            for entry in entries.flatten() {
                paths.push(entry);
            }
        }
        Err(e) => {
            warn!("Glob pattern error for AddressBook sources: {e}");
        }
    }

    Ok(paths)
}

fn matches_handle(key: &str, handles: Option<&HashSet<String>>) -> bool {
    !key.is_empty() && handles.is_none_or(|handles| handles.contains(key))
}

fn load_imessage_nickname_photos(handles: Option<&HashSet<String>>) -> HashMap<String, Vec<u8>> {
    let mut result: HashMap<String, Vec<u8>> = HashMap::new();

    let home = match std::env::var("HOME") {
        Ok(h) => h,
        Err(_) => return result,
    };

    let cache_dir = PathBuf::from(&home).join("Library/Messages/NickNameCache");
    let db_path = cache_dir.join("nicknameRecordsStore.db");
    if !db_path.exists() {
        return result;
    }

    let conn = match Connection::open_with_flags(&db_path, OpenFlags::SQLITE_OPEN_READ_ONLY) {
        Ok(c) => c,
        Err(e) => {
            warn!("Could not open NickNameCache DB: {e}");
            return result;
        }
    };

    let plist_bytes: Vec<u8> = match conn.query_row(
        "SELECT value FROM kvtable WHERE key = 'activeNicknameRecords'",
        [],
        |r| r.get(0),
    ) {
        Ok(b) => b,
        Err(e) => {
            warn!("Could not read activeNicknameRecords: {e}");
            return result;
        }
    };

    let plist_val: plist::Value = match plist::from_bytes(&plist_bytes) {
        Ok(v) => v,
        Err(e) => {
            warn!("Could not parse NickNameCache plist: {e}");
            return result;
        }
    };

    let objects = match plist_val
        .as_dictionary()
        .and_then(|d| d.get("$objects"))
        .and_then(|v| v.as_array())
    {
        Some(arr) => arr,
        None => return result,
    };

    // Find the NSMutableDictionary containing NS.keys + NS.objects
    for obj in objects {
        let dict = match obj.as_dictionary() {
            Some(d) if d.contains_key("NS.keys") && d.contains_key("NS.objects") => d,
            _ => continue,
        };

        let keys = match dict.get("NS.keys").and_then(|v| v.as_array()) {
            Some(k) => k,
            None => continue,
        };
        let vals = match dict.get("NS.objects").and_then(|v| v.as_array()) {
            Some(v) => v,
            None => continue,
        };

        for (k, v) in keys.iter().zip(vals.iter()) {
            let k_uid = match k.as_uid() {
                Some(u) => u.get() as usize,
                None => continue,
            };
            let v_uid = match v.as_uid() {
                Some(u) => u.get() as usize,
                None => continue,
            };

            let handle = match objects.get(k_uid).and_then(|o| o.as_string()) {
                Some(s) => normalize_handle(s),
                None => continue,
            };
            if !matches_handle(&handle, handles) {
                continue;
            }
            let avatar_id = match objects.get(v_uid).and_then(|o| o.as_string()) {
                Some(s) => s,
                None => continue,
            };

            let avatar_path = cache_dir.join(format!("{avatar_id}-ad"));
            match std::fs::read(&avatar_path) {
                Ok(bytes) if !bytes.is_empty() => {
                    result.insert(handle, bytes);
                }
                _ => {}
            }
        }

        break;
    }

    result
}

fn load_contacts_from_db(
    db_path: &PathBuf,
    handles: Option<&HashSet<String>>,
    nickname_photos: &HashMap<String, Vec<u8>>,
    contacts: &mut HashMap<String, ContactInfo>,
) -> anyhow::Result<()> {
    let conn = Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;

    let external_data_dir = db_path
        .parent()
        .map(|p| p.join(".AddressBook-v22_SUPPORT/_EXTERNAL_DATA"));

    let mut names =
        conn.prepare("SELECT ZFIRSTNAME, ZLASTNAME FROM ZABCDRECORD WHERE Z_PK = ?1")?;
    let mut thumbnails =
        conn.prepare("SELECT ZTHUMBNAILIMAGEDATA FROM ZABCDRECORD WHERE Z_PK = ?1")?;
    let mut images = conn.prepare("SELECT ZIMAGEDATA FROM ZABCDRECORD WHERE Z_PK = ?1")?;
    let mut photos = HashMap::new();

    for (sql, normalize) in [
        (
            "SELECT ZADDRESSNORMALIZED, ZOWNER FROM ZABCDEMAILADDRESS",
            normalize_email as fn(&str) -> String,
        ),
        (
            "SELECT ZFULLNUMBER, ZOWNER FROM ZABCDPHONENUMBER",
            normalize_phone,
        ),
    ] {
        let mut stmt = conn.prepare(sql)?;
        let rows = stmt.query_map([], |row| {
            let value: String = row.get(0)?;
            let owner: i64 = row.get(1)?;
            Ok((normalize(&value), owner))
        })?;
        for (key, owner) in rows.flatten() {
            if !matches_handle(&key, handles) {
                continue;
            }
            let Ok(name) = names.query_row([owner], |row| {
                let first: Option<String> = row.get(0)?;
                let last: Option<String> = row.get(1)?;
                Ok(format_name(first.as_deref(), last.as_deref()))
            }) else {
                continue;
            };
            if name.is_empty() {
                continue;
            }

            let has_nickname = nickname_photos.contains_key(&key);
            let contact = contacts.entry(key).or_default();
            contact.display_name = name;
            if has_nickname {
                continue;
            }

            // Several matching addresses can share the same AddressBook record.
            let photo = photos.entry(owner).or_insert_with(|| {
                load_photo(&mut thumbnails, owner, &external_data_dir)
                    .or_else(|| load_photo(&mut images, owner, &external_data_dir))
                    .map(Arc::new)
            });
            if let Some(photo) = photo {
                contact.photo = Some(Arc::clone(photo));
            }
        }
    }

    Ok(())
}

fn load_photo(
    stmt: &mut Statement<'_>,
    owner: i64,
    external_data_dir: &Option<PathBuf>,
) -> Option<Vec<u8>> {
    stmt.query_row([owner], |row| {
        Ok(row
            .get_ref(0)?
            .as_blob()
            .ok()
            .and_then(|raw| extract_image_data(raw, external_data_dir)))
    })
    .ok()
    .flatten()
}

fn extract_image_data(raw: &[u8], external_data_dir: &Option<PathBuf>) -> Option<Vec<u8>> {
    if raw.is_empty() {
        return None;
    }
    match raw[0] {
        0x01 if raw.len() > 1 => Some(raw[1..].to_vec()),
        0x02 if raw.len() > 1 => {
            let uuid_str = String::from_utf8_lossy(&raw[1..])
                .trim_matches(|c: char| c.is_whitespace() || c == '\0')
                .to_string();
            if uuid_str.is_empty() {
                return None;
            }
            if let Some(dir) = external_data_dir {
                let path = dir.join(&uuid_str);
                match std::fs::read(&path) {
                    Ok(bytes) if !bytes.is_empty() => Some(bytes),
                    _ => None,
                }
            } else {
                None
            }
        }
        _ => Some(raw.to_vec()),
    }
}

fn format_name(first: Option<&str>, last: Option<&str>) -> String {
    match (first, last) {
        (Some(f), Some(l)) if !f.is_empty() && !l.is_empty() => format!("{f} {l}"),
        (Some(f), _) if !f.is_empty() => f.to_string(),
        (_, Some(l)) if !l.is_empty() => l.to_string(),
        _ => String::new(),
    }
}

pub(super) fn normalize_handle(handle: &str) -> String {
    if handle.contains('@') {
        normalize_email(handle)
    } else {
        normalize_phone(handle)
    }
}

fn normalize_phone(phone: &str) -> String {
    let digits: String = phone.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() == 11 && digits.starts_with('1') {
        digits[1..].to_string()
    } else {
        digits
    }
}

fn normalize_email(email: &str) -> String {
    email.trim().to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_phone_plain() {
        assert_eq!(normalize_phone("5551234567"), "5551234567");
    }

    #[test]
    fn test_normalize_phone_formatted() {
        assert_eq!(normalize_phone("(555) 123-4567"), "5551234567");
    }

    #[test]
    fn test_normalize_phone_plus_one() {
        assert_eq!(normalize_phone("+1 555-123-4567"), "5551234567");
    }

    #[test]
    fn test_normalize_phone_with_one_prefix() {
        assert_eq!(normalize_phone("15551234567"), "5551234567");
    }

    #[test]
    fn test_normalize_email() {
        assert_eq!(normalize_email("  User@Example.COM  "), "user@example.com");
    }

    #[test]
    fn test_format_name_both() {
        assert_eq!(format_name(Some("John"), Some("Doe")), "John Doe");
    }

    #[test]
    fn test_format_name_first_only() {
        assert_eq!(format_name(Some("John"), None), "John");
    }

    #[test]
    fn test_format_name_last_only() {
        assert_eq!(format_name(None, Some("Doe")), "Doe");
    }

    #[test]
    fn test_format_name_empty() {
        assert_eq!(format_name(None, None), "");
    }

    #[test]
    fn test_resolve_contacts_no_panic() {
        let map = resolve_contacts();
        for (_handle, info) in &map {
            let _ = &info.display_name;
            let _ = &info.photo;
        }
    }
}
