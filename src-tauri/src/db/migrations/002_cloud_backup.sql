CREATE TABLE cloud_backup_state (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    connected_email TEXT,
    drive_folder_id TEXT,
    attachments_folder_id TEXT,
    auto_backup_enabled INTEGER NOT NULL DEFAULT 1,
    sync_attachments_enabled INTEGER NOT NULL DEFAULT 0,
    last_backup_at TEXT,
    last_backup_filename TEXT,
    last_backup_size_bytes INTEGER,
    last_error TEXT,
    updated_at TEXT NOT NULL
);

INSERT INTO cloud_backup_state (id, auto_backup_enabled, sync_attachments_enabled, updated_at)
VALUES (1, 1, 0, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'));

CREATE TABLE cloud_synced_attachments (
    sha256 TEXT PRIMARY KEY,
    drive_file_id TEXT NOT NULL,
    size_bytes INTEGER NOT NULL,
    synced_at TEXT NOT NULL
);
