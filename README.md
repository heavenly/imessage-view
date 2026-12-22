# iMessage View

Browse and search your macOS Messages history in a React app. The Rust CLI (`imessage-db-port`) reads `~/Library/Messages/chat.db` without modifying it and imports messages, contacts, conversations, and attachment metadata into `data/imessage.db`. Axum serves the app and its JSON API.

## Requirements

- macOS with Xcode Command Line Tools and access to your Messages data. If macOS denies access, grant your terminal **Full Disk Access** in **System Settings → Privacy & Security**.
- Rust and Cargo
- npm and Node.js 20.x (at least 20.19) or 22.12 and later

## Quick start

**Privacy:** The server listens on `0.0.0.0:3000` without authentication. Other devices that can reach this port can read your messages and attachments. Restrict access to the port before starting the server.

Run these commands from the repository root:

```bash
npm --prefix frontend ci
npm --prefix frontend run build
cargo run -- import
cargo run -- serve
```

Open [http://127.0.0.1:3000](http://127.0.0.1:3000). The server requires both `data/imessage.db` and `frontend/dist/index.html`. A Rust build alone does not build the React app.

## Using the app

- Select a conversation in the sidebar. Scroll up to load older messages.
- Search in the sidebar. Combine text with filters such as `from:me`, `in:"Family"`, `has:image`, `after:2025-01-01`, and `before:2025-12-31`. Select a result to jump to the message.
- Open **Conversation info** for insights and attachments from that conversation.
- Use **Export messages** to download a JSON file for everyone or selected participants. Exports omit reactions and attachment-only messages.
- Open **•••** in the sidebar for **All attachments** or **Attachment recovery**.
- Use the sidebar controls to change the theme or open **Find My**. Find My is optional and requires a configured key.

## Refresh the archive

Run `cargo run -- import` again to import new messages. To rebuild the local database from scratch, use `cargo run -- import --full`. This drops and recreates the local tables, including attachment recovery metadata.

## Recover attachments

The recovery view lists missing files. Choose the command you need and replace `/path/to/backup` with your iOS backup directory.

```bash
# Recheck which attachment files exist locally.
cargo run -- repair-attachments

# Look for missing files in an iOS backup and record their locations.
cargo run -- scan-ios-backup --backup-path "/path/to/backup"

# Recheck local files, scan a backup, and copy recovered files.
cargo run -- repair-attachments --backup-path "/path/to/backup" --copy
```

Both backup commands accept `--copy`. Without it, the app records backup paths instead of copying files. With it, the app writes recovered files to their resolved local attachment paths, which can be inside `~/Library/Messages/Attachments/`.

## Development

After the initial build and import, keep `cargo run -- serve` running. In a second terminal, start Vite:

```bash
npm --prefix frontend run dev
```

Open [http://localhost:5173](http://localhost:5173). Vite proxies API, photo, attachment, and export requests to Axum on port 3000. After changing `frontend/src/`, run `npm --prefix frontend run build` to update the files served by Axum.

```bash
npm --prefix frontend run typecheck
cargo test
cargo clippy
cargo fmt -- --check
```
