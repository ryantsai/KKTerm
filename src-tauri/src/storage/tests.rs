use super::*;
use rusqlite::params;

#[test]
fn v63_legacy_api_v1_custom_modules_are_deactivated_without_deleting_data() {
    let db_path = temp_db_path("custom-module-api-v1");
    {
        let storage = Storage::open(db_path.clone()).expect("fixture storage opens");
        storage
            .with_connection(|connection| {
                connection
                    .execute(
                        "INSERT INTO custom_modules (
                            id, manifest_json, active_version, source, trust, installed,
                            enabled, rail_visible, sha256
                         ) VALUES (?1, ?2, '1.0.2', 'catalog', 'firstParty', 1, 1, 1, ?3)",
                        params![
                            "com.kkterm.excalidraw",
                            r#"{"id":"com.kkterm.excalidraw","name":"Excalidraw","version":"1.0.2","publisher":"KKTerm","apiVersion":1,"license":{"name":"MIT","file":"licenses/LICENSE"},"permissions":["documentStorage","openExternal","clipboard"],"modules":[{"id":"excalidraw","title":"Excalidraw","entrypoint":"dist/index.html"}]}"#,
                            "a".repeat(64),
                        ],
                    )
                    .map_err(to_storage_error)?;
                connection
                    .execute(
                        "INSERT INTO custom_module_permissions (module_id, permission)
                         VALUES ('com.kkterm.excalidraw', 'documentStorage')",
                        [],
                    )
                    .map_err(to_storage_error)?;
                connection
                    .execute(
                        "INSERT INTO custom_module_documents (
                            module_id, key, content_sha256, byte_size
                         ) VALUES ('com.kkterm.excalidraw', 'scene', ?1, 42)",
                        ["b".repeat(64)],
                    )
                    .map_err(to_storage_error)?;
                connection
                    .pragma_update(None, "user_version", 62)
                    .map_err(to_storage_error)
            })
            .expect("v62 API v1 fixture is prepared");
    }

    let upgraded = Storage::open(db_path.clone()).expect("v62 storage upgrades");
    let schema_version: i64 = upgraded
        .with_connection(|connection| {
            let state: (bool, bool, bool) = connection
                .query_row(
                    "SELECT installed, enabled, rail_visible FROM custom_modules
                     WHERE id = 'com.kkterm.excalidraw'",
                    [],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )
                .map_err(to_storage_error)?;
            assert_eq!(state, (false, false, false));
            let documents: i64 = connection
                .query_row(
                    "SELECT COUNT(*) FROM custom_module_documents
                     WHERE module_id = 'com.kkterm.excalidraw' AND key = 'scene'",
                    [],
                    |row| row.get(0),
                )
                .map_err(to_storage_error)?;
            assert_eq!(documents, 1, "legacy Module documents must be preserved");
            let grants: i64 = connection
                .query_row(
                    "SELECT COUNT(*) FROM custom_module_permissions
                     WHERE module_id = 'com.kkterm.excalidraw'",
                    [],
                    |row| row.get(0),
                )
                .map_err(to_storage_error)?;
            assert_eq!(grants, 1, "legacy grants stay available for reinstall review");
            let version: i32 = connection
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .map_err(to_storage_error)?;
            assert_eq!(version, SCHEMA_USER_VERSION);
            connection
                .pragma_query_value(None, "schema_version", |row| row.get(0))
                .map_err(to_storage_error)
        })
        .expect("legacy API v1 Module is safely deactivated");
    drop(upgraded);

    let reopened = Storage::open(db_path.clone()).expect("current storage reopens");
    reopened
        .with_connection(|connection| {
            let reopened_schema_version: i64 = connection
                .pragma_query_value(None, "schema_version", |row| row.get(0))
                .map_err(to_storage_error)?;
            assert_eq!(reopened_schema_version, schema_version);
            Ok(())
        })
        .expect("current-version reopen leaves the migration write-free");
    drop(reopened);
    let _ = fs::remove_file(db_path);
}

#[test]
fn v62_custom_module_blob_and_secret_tables_upgrade_and_current_reopen_is_write_free() {
    let db_path = temp_db_path("custom-module-data-v62");
    {
        let storage = Storage::open(db_path.clone()).expect("fixture storage opens");
        storage
            .with_connection(|connection| {
                connection
                    .execute_batch(
                        "DROP TABLE custom_module_blobs;
                         DROP TABLE custom_module_secret_refs;
                         PRAGMA user_version = 61;",
                    )
                    .map_err(to_storage_error)
            })
            .expect("v61 fixture shape is prepared");
    }

    let upgraded = Storage::open(db_path.clone()).expect("v61 storage upgrades");
    let schema_version: i64 = upgraded
        .with_connection(|connection| {
            for table in ["custom_module_blobs", "custom_module_secret_refs"] {
                let count: i64 = connection
                    .query_row(
                        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                        [table],
                        |row| row.get(0),
                    )
                    .map_err(to_storage_error)?;
                assert_eq!(count, 1, "{table} should be created by v62");
            }
            let version: i32 = connection
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .map_err(to_storage_error)?;
            assert_eq!(version, SCHEMA_USER_VERSION);
            connection
                .pragma_query_value(None, "schema_version", |row| row.get(0))
                .map_err(to_storage_error)
        })
        .expect("v62 schema is present");
    drop(upgraded);

    let reopened = Storage::open(db_path.clone()).expect("current v62 storage reopens");
    reopened
        .with_connection(|connection| {
            let reopened_schema_version: i64 = connection
                .pragma_query_value(None, "schema_version", |row| row.get(0))
                .map_err(to_storage_error)?;
            assert_eq!(reopened_schema_version, schema_version);
            Ok(())
        })
        .expect("current-version reopen leaves the schema unchanged");
    drop(reopened);
    let _ = fs::remove_file(db_path);
}

#[test]
fn v61_query_indexes_upgrade_and_current_reopen_preserve_schema_fast_path() {
    let db_path = temp_db_path("query-indexes-v61");
    {
        let storage = Storage::open(db_path.clone()).expect("fixture storage opens");
        storage
            .with_connection(|connection| {
                connection
                    .execute_batch(
                        "DROP INDEX idx_connections_workspace_folder_sort;
                         DROP INDEX idx_connections_password_credential;
                         DROP INDEX idx_connection_folders_workspace_parent_sort;
                         DROP INDEX idx_url_credentials_connection;
                         CREATE INDEX idx_url_credentials_connection
                            ON url_credentials(connection_id);
                         DROP INDEX idx_dashboard_widget_instances_source;
                         DROP INDEX idx_itops_run_history_started;
                         PRAGMA user_version = 60;",
                    )
                    .map_err(to_storage_error)
            })
            .expect("v60 fixture indexes are prepared");
    }

    let upgraded = Storage::open(db_path.clone()).expect("v60 storage upgrades");
    let schema_version: i64 = upgraded
        .with_connection(|connection| {
            for (index, columns) in [
                (
                    "idx_connections_workspace_folder_sort",
                    "workspace_id, folder_id, sort_order",
                ),
                (
                    "idx_connections_password_credential",
                    "password_credential_id",
                ),
                (
                    "idx_connection_folders_workspace_parent_sort",
                    "workspace_id, parent_folder_id, sort_order",
                ),
                (
                    "idx_url_credentials_connection",
                    "connection_id, updated_at DESC",
                ),
                ("idx_dashboard_widget_instances_source", "source_id, kind"),
                ("idx_itops_run_history_started", "started_at DESC, id DESC"),
            ] {
                let sql: String = connection
                    .query_row(
                        "SELECT sql FROM sqlite_master WHERE type = 'index' AND name = ?1",
                        params![index],
                        |row| row.get(0),
                    )
                    .map_err(to_storage_error)?;
                assert!(
                    sql.contains(columns),
                    "{index} should cover {columns}: {sql}"
                );
            }
            for (sql, index) in [
                (
                    "SELECT id FROM connections
                     WHERE folder_id IS NULL AND workspace_id = 'default'
                     ORDER BY sort_order, name",
                    "idx_connections_workspace_folder_sort",
                ),
                (
                    "SELECT id FROM connection_folders
                     WHERE parent_folder_id IS NULL AND workspace_id = 'default'
                     ORDER BY sort_order, name",
                    "idx_connection_folders_workspace_parent_sort",
                ),
                (
                    "SELECT id FROM connections WHERE password_credential_id = 'credential'",
                    "idx_connections_password_credential",
                ),
                (
                    "SELECT username FROM url_credentials
                     WHERE connection_id = 'connection'
                     ORDER BY updated_at DESC LIMIT 1",
                    "idx_url_credentials_connection",
                ),
                (
                    "SELECT id FROM dashboard_widget_instances
                     WHERE source_id = 'widget' AND kind = 'script'",
                    "idx_dashboard_widget_instances_source",
                ),
                (
                    "SELECT id FROM itops_run_history
                     ORDER BY started_at DESC, id DESC LIMIT 50",
                    "idx_itops_run_history_started",
                ),
            ] {
                let mut statement = connection
                    .prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
                    .map_err(to_storage_error)?;
                let plan = statement
                    .query_map([], |row| row.get::<_, String>(3))
                    .map_err(to_storage_error)?
                    .collect::<rusqlite::Result<Vec<_>>>()
                    .map_err(to_storage_error)?
                    .join("\n");
                assert!(plan.contains(index), "query should use {index}: {plan}");
            }
            let version: i32 = connection
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .map_err(to_storage_error)?;
            assert_eq!(version, SCHEMA_USER_VERSION);
            connection
                .pragma_query_value(None, "schema_version", |row| row.get(0))
                .map_err(to_storage_error)
        })
        .expect("v61 indexes are present");
    drop(upgraded);

    let reopened = Storage::open(db_path.clone()).expect("current v61 storage reopens");
    reopened
        .with_connection(|connection| {
            let reopened_schema_version: i64 = connection
                .pragma_query_value(None, "schema_version", |row| row.get(0))
                .map_err(to_storage_error)?;
            assert_eq!(reopened_schema_version, schema_version);
            Ok(())
        })
        .expect("current-version reopen leaves the schema unchanged");
    drop(reopened);
    let _ = fs::remove_file(db_path);
}

#[test]
fn v60_custom_module_document_metadata_upgrade_and_current_reopen_preserve_data() {
    let db_path = temp_db_path("custom-module-documents-v60");
    {
        let storage = Storage::open(db_path.clone()).expect("fixture storage opens");
        storage
            .with_connection(|connection| {
                connection
                    .execute_batch(
                        "DROP TABLE custom_module_documents;
                         PRAGMA user_version = 59;",
                    )
                    .map_err(to_storage_error)
            })
            .expect("v59 fixture shape is prepared");
    }

    let upgraded = Storage::open(db_path.clone()).expect("v59 storage upgrades");
    upgraded
        .with_connection(|connection| {
            connection
                .execute(
                    "INSERT INTO custom_modules (
                        id, manifest_json, active_version, source, trust, installed,
                        enabled, rail_visible, sha256
                     ) VALUES ('com.example.documents', '{}', '1.0.0', 'local', 'local', 1, 1, 1, 'abc')",
                    [],
                )
                .map_err(to_storage_error)?;
            connection
                .execute(
                    "INSERT INTO custom_module_documents (
                        module_id, key, content_sha256, byte_size
                     ) VALUES ('com.example.documents', 'scene', 'def', 42)",
                    [],
                )
                .map_err(to_storage_error)?;
            Ok(())
        })
        .expect("Custom Module document metadata is stored");
    drop(upgraded);

    let reopened = Storage::open(db_path.clone()).expect("current v60 storage reopens");
    reopened
        .with_connection(|connection| {
            let metadata: (String, i64) = connection
                .query_row(
                    "SELECT content_sha256, byte_size FROM custom_module_documents
                     WHERE module_id = 'com.example.documents' AND key = 'scene'",
                    [],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .map_err(to_storage_error)?;
            assert_eq!(metadata, ("def".into(), 42));
            let version: i32 = connection
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .map_err(to_storage_error)?;
            assert_eq!(version, SCHEMA_USER_VERSION);
            Ok(())
        })
        .expect("current-version reopen preserves document metadata");
    drop(reopened);
    let _ = fs::remove_file(db_path);
}

#[test]
fn v59_custom_module_tables_upgrade_and_current_reopen_preserve_data() {
    let db_path = temp_db_path("custom-modules-v59");
    {
        let storage = Storage::open(db_path.clone()).expect("fixture storage opens");
        storage
            .with_connection(|connection| {
                connection
                    .execute_batch(
                        "DROP TABLE custom_module_storage;
                         DROP TABLE custom_module_permissions;
                         DROP TABLE custom_module_versions;
                         DROP TABLE custom_modules;
                         PRAGMA user_version = 58;",
                    )
                    .map_err(to_storage_error)
            })
            .expect("v58 fixture shape is prepared");
    }

    let upgraded = Storage::open(db_path.clone()).expect("v58 storage upgrades");
    upgraded
        .with_connection(|connection| {
            connection
                .execute(
                    "INSERT INTO custom_modules (
                        id, manifest_json, active_version, source, trust, installed,
                        enabled, rail_visible, sha256
                     ) VALUES ('com.example.fixture', '{}', '1.0.0', 'local', 'local', 1, 1, 1, 'abc')",
                    [],
                )
                .map_err(to_storage_error)?;
            connection
                .execute(
                    "INSERT INTO custom_module_storage (module_id, key, value_json, byte_size)
                     VALUES ('com.example.fixture', 'note', '\"kept\"', 10)",
                    [],
                )
                .map_err(to_storage_error)?;
            Ok(())
        })
        .expect("Custom Module rows are stored");
    drop(upgraded);

    let reopened = Storage::open(db_path.clone()).expect("current v59 storage reopens");
    reopened
        .with_connection(|connection| {
            let value: String = connection
                .query_row(
                    "SELECT value_json FROM custom_module_storage
                     WHERE module_id = 'com.example.fixture' AND key = 'note'",
                    [],
                    |row| row.get(0),
                )
                .map_err(to_storage_error)?;
            assert_eq!(value, "\"kept\"");
            let version: i32 = connection
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .map_err(to_storage_error)?;
            assert_eq!(version, SCHEMA_USER_VERSION);
            Ok(())
        })
        .expect("current-version reopen preserves Custom Module data");
    drop(reopened);
    let _ = fs::remove_file(db_path);
}

#[test]
fn v58_host_execution_upgrade_and_current_reopen_preserve_policy() {
    let db_path = temp_db_path("itops-host-execution-v58");
    {
        let storage = Storage::open(db_path.clone()).expect("fixture storage opens");
        storage
            .with_connection(|connection| {
                connection
                    .execute_batch(
                        "ALTER TABLE itops_hosts DROP COLUMN execution_json;
                         PRAGMA user_version = 57;",
                    )
                    .map_err(to_storage_error)
            })
            .expect("v57 fixture shape is prepared");
    }

    let upgraded = Storage::open(db_path.clone()).expect("v57 storage upgrades");
    upgraded
        .with_connection(|connection| {
            connection
                .execute(
                    "INSERT INTO itops_sites(id, name, sort_order) VALUES ('site', 'Site', 0)",
                    [],
                )
                .map_err(to_storage_error)?;
            connection
                .execute(
                    "INSERT INTO itops_hosts(id, site_id, hostname, execution_json, sort_order)
                     VALUES ('host', 'site', 'server-01',
                        '{\"transport\":\"winrm\",\"credentialId\":\"cred-1\",\"winrmUseTls\":true,\"winrmPort\":5986,\"winrmAcceptInvalidCerts\":false,\"psexecContext\":\"system\"}', 0)",
                    [],
                )
                .map_err(to_storage_error)?;
            Ok(())
        })
        .expect("execution policy is stored");
    drop(upgraded);

    let reopened = Storage::open(db_path.clone()).expect("current v58 storage reopens");
    reopened
        .with_connection(|connection| {
            let policy: String = connection
                .query_row(
                    "SELECT execution_json FROM itops_hosts WHERE id = 'host'",
                    [],
                    |row| row.get(0),
                )
                .map_err(to_storage_error)?;
            assert!(policy.contains("credentialId"));
            let version: i32 = connection
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .map_err(to_storage_error)?;
            assert_eq!(version, SCHEMA_USER_VERSION);
            Ok(())
        })
        .expect("current-version reopen keeps the Host policy");
    drop(reopened);
    let _ = fs::remove_file(db_path);
}

#[test]
fn v57_system_cleaner_tables_upgrade_and_current_reopen_preserve_records() {
    let db_path = temp_db_path("system-cleaner-v57");
    {
        let storage = Storage::open(db_path.clone()).expect("fixture storage opens");
        storage
            .with_connection(|connection| {
                connection
                    .execute_batch(
                        "DROP TABLE system_cleaner_recipe_bundles;
                         DROP TABLE system_cleaner_history;
                         DROP TABLE system_cleaner_keep_paths;
                         PRAGMA user_version = 56;",
                    )
                    .map_err(to_storage_error)
            })
            .expect("v56 fixture shape is prepared");
    }

    let upgraded = Storage::open(db_path.clone()).expect("v56 storage upgrades");
    upgraded
        .with_connection(|connection| {
            connection
                .execute(
                    "INSERT INTO system_cleaner_keep_paths(path) VALUES (?1)",
                    [r"C:\keep"],
                )
                .map_err(to_storage_error)?;
            connection
                .execute(
                    "INSERT INTO system_cleaner_recipe_bundles (
                        bundle_id, version, source, signer_fingerprint, sha256, payload_json
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        "fixture",
                        1,
                        "test",
                        "abc",
                        "def",
                        r#"{"schemaVersion":1,"bundleId":"fixture","version":1,"source":"test","recipes":[]}"#,
                    ],
                )
                .map_err(to_storage_error)?;
            Ok(())
        })
        .expect("legacy System Cleaner rows are stored");
    upgraded
        .system_cleaner_record_history(&SystemCleanerHistoryRecord {
            id: "run-1".into(),
            started_at: "2026-08-11T00:00:00Z".into(),
            completed_at: "2026-08-11T00:00:01Z".into(),
            origin: "manual".into(),
            status: "completed".into(),
            recipe_versions_json: r#"{"temp":1}"#.into(),
            planned_bytes: 10,
            freed_bytes: 10,
            deleted_items: 1,
            skipped_items: 0,
            details_json: "{}".into(),
        })
        .expect("history row is stored");
    drop(upgraded);

    let reopened = Storage::open(db_path.clone()).expect("current v57 storage reopens");
    assert_eq!(reopened.system_cleaner_history(10).unwrap().len(), 1);
    reopened
        .with_connection(|connection| {
            let keep_rows: i64 = connection
                .query_row(
                    "SELECT COUNT(*) FROM system_cleaner_keep_paths",
                    [],
                    |row| row.get(0),
                )
                .map_err(to_storage_error)?;
            let bundle_rows: i64 = connection
                .query_row(
                    "SELECT COUNT(*) FROM system_cleaner_recipe_bundles",
                    [],
                    |row| row.get(0),
                )
                .map_err(to_storage_error)?;
            assert_eq!(keep_rows, 1);
            assert_eq!(bundle_rows, 1);
            let version: i32 = connection
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .map_err(to_storage_error)?;
            assert_eq!(version, SCHEMA_USER_VERSION);
            Ok(())
        })
        .expect("current-version reopen preserves records without reconciliation");
    drop(reopened);
    let _ = fs::remove_file(db_path);
}

#[test]
fn monitor_removal_marks_legacy_rows_obsolete_without_losing_their_payload() {
    let db_path = temp_db_path("obsolete-monitors");
    let original_config = r#"{"target":{"kind":"ping","host":"10.0.0.1","port":80}}"#;
    let original_actions = r#"[{"kind":"popup","title":"Legacy","body":"Keep me"}]"#;

    {
        let storage = Storage::open(db_path.clone()).expect("legacy storage opens");
        storage
            .with_connection(|connection| {
                connection
                    .execute(
                        "INSERT INTO itops_automations
                         (id, name, sort_order, enabled, config_json, actions_json, site_id)
                         VALUES ('legacy-monitor', 'Legacy monitor', 0, 1, ?, ?, 'default-fleet')",
                        params![original_config, original_actions],
                    )
                    .map_err(to_storage_error)?;
                connection
                    .pragma_update(None, "user_version", 54)
                    .map_err(to_storage_error)?;
                Ok(())
            })
            .expect("legacy Monitor row is stored");
    }

    let upgraded = Storage::open(db_path.clone()).expect("legacy storage upgrades");
    let first_obsolete_at = upgraded
        .with_connection(|connection| {
            assert!(column_exists(
                connection,
                "itops_automations",
                "obsolete_at",
            )?);
            let row: (i64, String, String, Option<String>) = connection
                .query_row(
                    "SELECT enabled, config_json, actions_json, obsolete_at
                     FROM itops_automations WHERE id = 'legacy-monitor'",
                    [],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
                )
                .map_err(to_storage_error)?;
            assert_eq!(row.0, 0, "obsolete definitions must never remain enabled");
            assert_eq!(row.1, original_config);
            assert_eq!(row.2, original_actions);
            assert!(row.3.is_some(), "legacy definition is stamped obsolete");
            Ok(row.3.expect("obsolete timestamp"))
        })
        .expect("upgraded Monitor row is inspected");
    drop(upgraded);

    let reopened = Storage::open(db_path.clone()).expect("current storage reopens");
    reopened
        .with_connection(|connection| {
            let obsolete_at: Option<String> = connection
                .query_row(
                    "SELECT obsolete_at FROM itops_automations
                     WHERE id = 'legacy-monitor'",
                    [],
                    |row| row.get(0),
                )
                .map_err(to_storage_error)?;
            assert_eq!(
                obsolete_at.as_deref(),
                Some(first_obsolete_at.as_str()),
                "current-version startup must not rewrite the obsolete marker",
            );
            Ok(())
        })
        .expect("current-version reopen remains write-free");

    let _ = fs::remove_file(db_path);
}

#[test]
fn screenshot_settings_upgrade_legacy_jpeg_quality_and_default_to_both() {
    let settings: ScreenshotSettings = serde_json::from_str(
        r#"{
            "folderPath": "C:\\\\Screenshots",
            "format": "jpeg",
            "jpegQuality": 74,
            "regionShortcut": "Ctrl+Alt+R",
            "regionShortcutEnabled": true,
            "windowShortcut": "Ctrl+Alt+W",
            "windowShortcutEnabled": true,
            "fullscreenShortcut": "Ctrl+Alt+F",
            "fullscreenShortcutEnabled": true
        }"#,
    )
    .expect("legacy screenshot settings should deserialize");

    assert_eq!(settings.quality(), 74);
    assert_eq!(settings.capture_mode(), "both");
    assert!(!settings.open_in_editor_after_capture());
    assert!(settings.border_enabled());
    assert_eq!(settings.border_width(), 1);
    assert_eq!(settings.border_style(), "solid");
    assert_eq!(settings.border_color(), "#000000");
    assert!(!settings.include_cursor());
    let serialized = serde_json::to_value(settings).expect("serialize screenshot settings");
    assert_eq!(serialized["quality"], 74);
    assert_eq!(serialized["videoFormat"], "mp4");
    assert_eq!(serialized["videoEncoder"], "gpu");
    assert_eq!(serialized["openInEditorAfterCapture"], false);
    assert!(serialized.get("jpegQuality").is_none());
}

#[test]
fn screenshot_settings_video_encoder_persists_and_rejects_invalid_values() {
    let folder = tempfile::tempdir().unwrap();
    let db_path = folder.path().join("settings.sqlite");
    {
        let storage = Storage::open(db_path.clone()).unwrap();
        let mut settings = storage.screenshot_settings().unwrap();
        settings.folder_path = folder.path().to_string_lossy().into_owned();
        assert_eq!(settings.video_encoder(), "gpu");
        settings.video_encoder = "gpu".into();
        assert_eq!(storage.update_screenshot_settings(settings).unwrap().video_encoder(), "gpu");
    }
    let storage = Storage::open(db_path.clone()).unwrap();
    let mut settings = storage.screenshot_settings().unwrap();
    assert_eq!(settings.video_encoder(), "gpu");
    settings.video_encoder = "invalid".into();
    assert!(storage.update_screenshot_settings(settings).is_err());
    let mut settings = storage.screenshot_settings().unwrap();
    assert_eq!(settings.video_encoder(), "gpu");
    settings.video_encoder = "cpu".into();
    assert_eq!(storage.update_screenshot_settings(settings).unwrap().video_encoder(), "cpu");
    drop(storage);
    assert_eq!(Storage::open(db_path).unwrap().screenshot_settings().unwrap().video_encoder(), "cpu");
}

fn find_folder<'a>(
    folders: &'a [ConnectionFolder],
    folder_id: &str,
) -> Option<&'a ConnectionFolder> {
    folders.iter().find_map(|folder| {
        if folder.id == folder_id {
            Some(folder)
        } else {
            find_folder(&folder.folders, folder_id)
        }
    })
}

fn all_connections(tree: &ConnectionTree) -> impl Iterator<Item = &SavedConnection> {
    tree.connections
        .iter()
        .chain(tree.folders.iter().flat_map(folder_connections))
}

fn folder_connections(
    folder: &ConnectionFolder,
) -> Box<dyn Iterator<Item = &SavedConnection> + '_> {
    Box::new(
        folder
            .connections
            .iter()
            .chain(folder.folders.iter().flat_map(folder_connections)),
    )
}

fn create_test_ssh_connection(
    storage: &Storage,
    name: &str,
    host: &str,
    folder_id: Option<String>,
) -> SavedConnection {
    storage
        .create_connection(CreateConnectionRequest {
            name: name.to_string(),
            host: host.to_string(),
            user: "admin".to_string(),
            connection_type: "ssh".to_string(),
            folder_id,
            port: None,
            key_path: None,
            proxy_jump: None,
            ssh_socks_proxy: None,
            ssh_socks_proxy_username: None,
            ssh_socks_proxy_inherit_defaults: None,
            ssh_compression: None,
            ssh_old_protocols: None,
            auth_method: Some("agent".to_string()),
            local_shell: None,
            local_startup_directory: None,
            local_startup_script: None,
            url: None,
            data_partition: None,
            url_user_agent: None,
            url_proxy: None,
            url_proxy_inherit_defaults: None,
            use_tmux_sessions: None,
            use_psmux_sessions: None,
            serial_line: None,
            serial_speed: None,
            rdp_options: None,
            vnc_options: None,
            ftp_options: None,
            cloud_storage_options: None,
            file_view_open_external: false,
            ssh_port_forwardings: None,
            workspace_id: None,
        })
        .expect("SSH connection is created")
}

#[test]
fn v56_syntax_highlight_profile_migration_and_current_reopen_preserve_selection() {
    let db_path = temp_db_path("syntax-highlight-v56");
    let connection_id = {
        let storage = Storage::open(db_path.clone()).expect("current storage opens");
        let created = create_test_ssh_connection(&storage, "Router", "192.0.2.10", None);
        assert!(
            created.terminal_syntax_highlight_profile_id.is_none(),
            "new Connections default to no keyword-highlighting profile",
        );
        created.id
    };
    {
        let connection = rusqlite::Connection::open(&db_path).expect("raw database opens");
        connection
            .execute_batch(
                "ALTER TABLE connections DROP COLUMN terminal_syntax_highlight_profile_id;
                 PRAGMA user_version = 55;",
            )
            .expect("v55 connection shape is restored");
    }

    let upgraded = Storage::open(db_path.clone()).expect("v55 storage upgrades");
    upgraded
        .with_connection(|connection| {
            assert!(column_exists(
                connection,
                "connections",
                "terminal_syntax_highlight_profile_id",
            )?);
            let version: i32 = connection
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .map_err(to_storage_error)?;
            assert_eq!(version, SCHEMA_USER_VERSION);
            Ok(())
        })
        .expect("v56 column is inspected");
    let updated = upgraded
        .update_connection_terminal_syntax_highlight_profile(
            connection_id.clone(),
            Some("builtin:cisco-ios".to_string()),
        )
        .expect("keyword profile selection is saved")
        .expect("connection changed");
    assert_eq!(
        updated.terminal_syntax_highlight_profile_id.as_deref(),
        Some("builtin:cisco-ios")
    );
    drop(upgraded);

    let reopened = Storage::open(db_path.clone()).expect("current v56 storage reopens");
    let saved = reopened
        .get_connection(&connection_id)
        .expect("connection reopens");
    assert_eq!(
        saved.terminal_syntax_highlight_profile_id.as_deref(),
        Some("builtin:cisco-ios")
    );
    assert!(
        reopened
            .update_connection_terminal_syntax_highlight_profile(
                connection_id,
                Some("builtin:cisco-ios".to_string()),
            )
            .expect("unchanged selection is accepted")
            .is_none(),
        "current-version reopen must leave an unchanged selection write-free",
    );
    drop(reopened);
    let _ = fs::remove_file(db_path);
}

fn create_test_ssh_connection_in_workspace(
    storage: &Storage,
    name: &str,
    host: &str,
    workspace_id: String,
) -> SavedConnection {
    storage
        .create_connection(CreateConnectionRequest {
            name: name.to_string(),
            host: host.to_string(),
            user: "admin".to_string(),
            connection_type: "ssh".to_string(),
            folder_id: None,
            port: None,
            key_path: None,
            proxy_jump: None,
            ssh_socks_proxy: None,
            ssh_socks_proxy_username: None,
            ssh_socks_proxy_inherit_defaults: None,
            ssh_compression: None,
            ssh_old_protocols: None,
            auth_method: Some("agent".to_string()),
            local_shell: None,
            local_startup_directory: None,
            local_startup_script: None,
            url: None,
            data_partition: None,
            url_user_agent: None,
            url_proxy: None,
            url_proxy_inherit_defaults: None,
            use_tmux_sessions: None,
            use_psmux_sessions: None,
            serial_line: None,
            serial_speed: None,
            rdp_options: None,
            vnc_options: None,
            ftp_options: None,
            cloud_storage_options: None,
            file_view_open_external: false,
            ssh_port_forwardings: None,
            workspace_id: Some(workspace_id),
        })
        .expect("SSH connection is created in workspace")
}

fn root_connection_sort_orders(storage: &Storage, workspace_id: &str) -> Vec<(String, i64)> {
    let connection = storage.lock().expect("storage locks");
    let mut statement = connection
        .prepare(
            "SELECT name, sort_order
                 FROM connections
                 WHERE folder_id IS NULL AND workspace_id = ?1
                 ORDER BY sort_order, name",
        )
        .expect("sort order statement prepares");
    statement
        .query_map(params![workspace_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
        })
        .expect("sort order query runs")
        .collect::<Result<Vec<_>, _>>()
        .expect("sort order rows load")
}

fn create_test_local_connection(storage: &Storage, name: &str, shell: &str) -> SavedConnection {
    storage
        .create_connection(CreateConnectionRequest {
            name: name.to_string(),
            host: "localhost".to_string(),
            user: "local".to_string(),
            connection_type: "local".to_string(),
            folder_id: None,
            port: None,
            key_path: None,
            proxy_jump: None,
            ssh_socks_proxy: None,
            ssh_socks_proxy_username: None,
            ssh_socks_proxy_inherit_defaults: None,
            ssh_compression: None,
            ssh_old_protocols: None,
            auth_method: Some("keyFile".to_string()),
            local_shell: Some(shell.to_string()),
            local_startup_directory: None,
            local_startup_script: None,
            url: None,
            data_partition: None,
            url_user_agent: None,
            url_proxy: None,
            url_proxy_inherit_defaults: None,
            use_tmux_sessions: None,
            use_psmux_sessions: None,
            serial_line: None,
            serial_speed: None,
            rdp_options: None,
            vnc_options: None,
            ftp_options: None,
            cloud_storage_options: None,
            file_view_open_external: false,
            ssh_port_forwardings: None,
            workspace_id: None,
        })
        .expect("local connection is created")
}

#[test]
fn local_connection_accepts_custom_shell_command_line() {
    let storage = Storage::open(temp_db_path("custom-local-shell")).expect("storage opens");

    let connection = create_test_local_connection(
        &storage,
        "Git Bash",
        r#""C:\Program Files\Git\git-bash.exe" --cd=~"#,
    );

    assert_eq!(
        connection.local_shell.as_deref(),
        Some(r#""C:\Program Files\Git\git-bash.exe" --cd=~"#),
    );
}

fn backup_filename_has_serial(filename: &str) -> bool {
    let stem = filename.strip_suffix(".zip").unwrap_or(filename);
    stem.rsplit_once('-')
        .map(|(_, serial)| serial.len() == 3 && serial.chars().all(|ch| ch.is_ascii_digit()))
        .unwrap_or(false)
}

#[test]
fn schema_initializes_an_empty_connection_tree() {
    let storage = Storage::open(temp_db_path("empty")).expect("storage opens");

    let tree = storage
        .list_connection_tree()
        .expect("connection tree loads");

    assert!(tree.connections.is_empty());
    assert!(tree.folders.is_empty());
}

#[test]
fn schema_initialization_is_idempotent_without_initial_data() {
    let db_path = temp_db_path("idempotent");
    let storage = Storage::open(db_path.clone()).expect("first open succeeds");
    drop(storage);

    let reopened_storage = Storage::open(db_path).expect("second open succeeds");
    let tree = reopened_storage
        .list_connection_tree()
        .expect("connection tree loads");
    let connection_count = all_connections(&tree).count();

    assert_eq!(connection_count, 0);
    assert!(tree.folders.is_empty());
}

#[test]
fn v51_ipam_site_columns_are_added_and_current_reopen_keeps_them_optional() {
    let db_path = temp_db_path("v51-ipam-optional-site");
    {
        let connection = rusqlite::Connection::open(&db_path).expect("v51 database opens");
        connection
            .execute_batch(
                r#"
                CREATE TABLE itops_ip_prefixes (
                    id TEXT PRIMARY KEY,
                    cidr TEXT NOT NULL,
                    vrf TEXT NOT NULL DEFAULT '',
                    role TEXT NOT NULL DEFAULT '',
                    status TEXT NOT NULL DEFAULT 'active',
                    description TEXT NOT NULL DEFAULT '',
                    UNIQUE(vrf, cidr)
                );
                CREATE TABLE itops_ip_address_records (
                    id TEXT PRIMARY KEY,
                    address TEXT NOT NULL,
                    vrf TEXT NOT NULL DEFAULT '',
                    status TEXT NOT NULL DEFAULT 'active',
                    dns_name TEXT NOT NULL DEFAULT '',
                    description TEXT NOT NULL DEFAULT '',
                    host_id TEXT,
                    connection_id TEXT,
                    rack_item_id TEXT,
                    UNIQUE(vrf, address)
                );
                INSERT INTO itops_ip_prefixes
                    (id, cidr, vrf, role, status, description)
                VALUES ('prefix-1', '10.0.0.0/24', '', '', 'active', '');
                INSERT INTO itops_ip_address_records
                    (id, address, vrf, status, dns_name, description)
                VALUES ('address-1', '10.0.0.10', '', 'active', '', '');
                PRAGMA user_version = 51;
                "#,
            )
            .expect("legacy v51 IPAM schema is created");
    }

    let storage = Storage::open(db_path.clone()).expect("v51 IPAM schema migrates");
    storage
        .with_connection(|connection| {
            assert!(column_exists(connection, "itops_ip_prefixes", "site_id")?);
            assert!(column_exists(
                connection,
                "itops_ip_address_records",
                "site_id"
            )?);
            connection
                .execute(
                    "INSERT INTO itops_ip_address_records
                        (id, address, vrf, status, dns_name, description, site_id)
                     VALUES ('address-2', '10.0.0.11', '', 'active', '', '', NULL)",
                    [],
                )
                .map_err(to_storage_error)?;
            Ok(())
        })
        .expect("site-less IPAM address imports after migration");
    drop(storage);

    let reopened = Storage::open(db_path).expect("current storage reopens");
    reopened
        .with_connection(|connection| {
            let version: i32 = connection
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .map_err(to_storage_error)?;
            let site_id: Option<String> = connection
                .query_row(
                    "SELECT site_id FROM itops_ip_address_records WHERE id = 'address-2'",
                    [],
                    |row| row.get(0),
                )
                .map_err(to_storage_error)?;
            assert_eq!(version, SCHEMA_USER_VERSION);
            assert!(site_id.is_none());
            Ok(())
        })
        .expect("current-version reopen is write-free and keeps NULL Site");
}

#[test]
fn v52_ipam_device_identity_columns_upgrade_and_survive_current_reopen() {
    let db_path = temp_db_path("v52-ipam-device-identity");
    {
        let connection = rusqlite::Connection::open(&db_path).expect("v52 database opens");
        connection
            .execute_batch(
                r#"
                CREATE TABLE itops_ip_address_records (
                    id TEXT PRIMARY KEY,
                    address TEXT NOT NULL,
                    vrf TEXT NOT NULL DEFAULT '',
                    status TEXT NOT NULL DEFAULT 'active',
                    dns_name TEXT NOT NULL DEFAULT '',
                    description TEXT NOT NULL DEFAULT '',
                    site_id TEXT,
                    host_id TEXT,
                    connection_id TEXT,
                    rack_item_id TEXT,
                    UNIQUE(vrf, address)
                );
                INSERT INTO itops_ip_address_records
                    (id, address, vrf, status, dns_name, description)
                VALUES ('address-1', '10.0.0.10', '', 'active', 'host.example', '');
                PRAGMA user_version = 52;
                "#,
            )
            .expect("legacy v52 IPAM schema is created");
    }

    let storage = Storage::open(db_path.clone()).expect("v52 IPAM schema migrates");
    storage
        .with_connection(|connection| {
            assert!(column_exists(
                connection,
                "itops_ip_address_records",
                "device_type"
            )?);
            assert!(column_exists(
                connection,
                "itops_ip_address_records",
                "device_model"
            )?);
            let defaults: (String, String) = connection
                .query_row(
                    "SELECT device_type, device_model
                     FROM itops_ip_address_records WHERE id = 'address-1'",
                    [],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .map_err(to_storage_error)?;
            assert_eq!(defaults, (String::new(), String::new()));
            connection
                .execute(
                    "UPDATE itops_ip_address_records
                     SET device_type = 'switch', device_model = 'Catalyst C9300'
                     WHERE id = 'address-1'",
                    [],
                )
                .map_err(to_storage_error)?;
            Ok(())
        })
        .expect("device identity fields are writable after migration");
    drop(storage);

    let reopened = Storage::open(db_path).expect("current storage reopens");
    reopened
        .with_connection(|connection| {
            let version: i32 = connection
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .map_err(to_storage_error)?;
            let identity: (String, String) = connection
                .query_row(
                    "SELECT device_type, device_model
                     FROM itops_ip_address_records WHERE id = 'address-1'",
                    [],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .map_err(to_storage_error)?;
            assert_eq!(version, SCHEMA_USER_VERSION);
            assert_eq!(
                identity,
                ("switch".to_string(), "Catalyst C9300".to_string())
            );
            Ok(())
        })
        .expect("current-version reopen preserves device identity");
}

#[test]
fn current_schema_fast_path_skips_legacy_data_migrations() {
    let db_path = temp_db_path("current-schema-fast-path");
    drop(Storage::open(db_path.clone()).expect("initial storage opens"));

    {
        let connection = rusqlite::Connection::open(&db_path).expect("raw database opens");
        connection
            .execute(
                "INSERT INTO itops_sites
                    (id, name, sort_order, member_ids_json, filter_json, transport)
                 VALUES ('default-fleet', 'Default Fleet', 0, '[]', NULL, 'auto')",
                [],
            )
            .expect("legacy-shaped data is inserted");
    }

    drop(Storage::open(db_path.clone()).expect("current storage reopens"));
    let connection = rusqlite::Connection::open(db_path).expect("raw database reopens");
    let name: String = connection
        .query_row(
            "SELECT name FROM itops_sites WHERE id = 'default-fleet'",
            [],
            |row| row.get(0),
        )
        .expect("site remains readable");
    assert_eq!(name, "Default Fleet");
}

#[test]
fn v50_saved_credential_migration_drops_host_and_current_reopen_keeps_shape() {
    let db_path = temp_db_path("saved-credential-v50");
    {
        let storage = Storage::open(db_path.clone()).expect("current storage opens");
        storage
            .create_standalone_connection_password_credential(
                "Corp admin".to_string(),
                "admin".to_string(),
            )
            .expect("credential is created");
    }
    {
        let connection = rusqlite::Connection::open(&db_path).expect("raw database opens");
        connection
            .execute_batch(
                "ALTER TABLE connection_password_credentials
                     ADD COLUMN host TEXT NOT NULL DEFAULT '';
                 UPDATE connection_password_credentials SET host = 'legacy.internal';
                 CREATE INDEX idx_connection_password_credentials_type_host
                     ON connection_password_credentials(connection_type, host);
                 PRAGMA user_version = 49;",
            )
            .expect("v49 credential shape is restored");
    }

    let upgraded = Storage::open(db_path.clone()).expect("v49 storage upgrades");
    let credentials = upgraded
        .list_connection_password_credentials()
        .expect("credential survives migration");
    assert_eq!(credentials.len(), 1);
    assert_eq!(credentials[0].label, "Corp admin");
    assert_eq!(credentials[0].username, "admin");
    upgraded
        .with_connection(|connection| {
            assert!(!column_exists(
                connection,
                "connection_password_credentials",
                "host",
            )?);
            let version: i32 = connection
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .map_err(to_storage_error)?;
            assert_eq!(version, SCHEMA_USER_VERSION);
            Ok(())
        })
        .expect("upgraded schema is inspected");
    drop(upgraded);

    let reopened = Storage::open(db_path).expect("current v50 storage reopens");
    reopened
        .with_connection(|connection| {
            assert!(!column_exists(
                connection,
                "connection_password_credentials",
                "host",
            )?);
            Ok(())
        })
        .expect("current schema remains host-free");
}

/// v54 adds the durable VLAN table and the soft `vlan_id` on IP Prefixes.
/// `CREATE TABLE IF NOT EXISTS` cannot add a column to a prefix table that
/// already exists, so the upgrade path has to backfill it explicitly — the
/// exact failure v52 had to repair for `site_id`.
#[test]
fn v54_vlan_migration_adds_the_table_and_prefix_column_and_keeps_documented_prefixes() {
    let db_path = temp_db_path("vlan-v54");
    {
        Storage::open(db_path.clone()).expect("current storage opens");
    }
    {
        let connection = rusqlite::Connection::open(&db_path).expect("raw database opens");
        connection
            .execute_batch(
                "DROP TABLE IF EXISTS itops_vlans;
                 ALTER TABLE itops_ip_prefixes DROP COLUMN vlan_id;
                 INSERT INTO itops_ip_prefixes (id, cidr, vrf)
                     VALUES ('p-legacy', '10.20.30.0/24', '');
                 PRAGMA user_version = 53;",
            )
            .expect("v53 IPAM shape is restored");
    }

    let upgraded = Storage::open(db_path.clone()).expect("v53 storage upgrades");
    upgraded
        .with_connection(|connection| {
            assert!(table_exists(connection, "itops_vlans")?);
            assert!(column_exists(connection, "itops_ip_prefixes", "vlan_id")?);
            // The prefix documented before VLANs existed keeps documenting the
            // same addressing, now with an empty VLAN reference.
            let vlan_id: Option<String> = connection
                .query_row(
                    "SELECT vlan_id FROM itops_ip_prefixes WHERE id = 'p-legacy'",
                    [],
                    |row| row.get(0),
                )
                .map_err(to_storage_error)?;
            assert!(vlan_id.is_none());
            let version: i32 = connection
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .map_err(to_storage_error)?;
            assert_eq!(version, SCHEMA_USER_VERSION);
            Ok(())
        })
        .expect("upgraded schema is inspected");
    drop(upgraded);

    // Reopening at the current version takes the write-free fast path and must
    // leave the new table and column exactly as the upgrade left them.
    let reopened = Storage::open(db_path).expect("current v54 storage reopens");
    reopened
        .with_connection(|connection| {
            assert!(table_exists(connection, "itops_vlans")?);
            assert!(column_exists(connection, "itops_ip_prefixes", "vlan_id")?);
            connection
                .execute(
                    "INSERT INTO itops_vlans (id, vid, name) VALUES ('v1', 30, 'Voice')",
                    [],
                )
                .map_err(to_storage_error)?;
            connection
                .execute(
                    "UPDATE itops_ip_prefixes SET vlan_id = 'v1' WHERE id = 'p-legacy'",
                    [],
                )
                .map_err(to_storage_error)?;
            Ok(())
        })
        .expect("current schema accepts VLAN rows and references");
}

#[test]
fn create_connection_can_persist_root_ssh_connection() {
    let storage = Storage::open(temp_db_path("create")).expect("storage opens");

    let created = storage
        .create_connection(CreateConnectionRequest {
            name: "Lab Host".to_string(),
            host: "lab.internal".to_string(),
            user: "admin".to_string(),
            connection_type: "ssh".to_string(),
            folder_id: None,
            port: Some(2222),
            key_path: Some("C:\\Users\\example\\.ssh\\id_ed25519".to_string()),
            proxy_jump: Some("jump.internal".to_string()),
            ssh_socks_proxy: None,
            ssh_socks_proxy_username: None,
            ssh_socks_proxy_inherit_defaults: None,
            ssh_compression: None,
            ssh_old_protocols: None,
            auth_method: Some("keyFile".to_string()),
            local_shell: None,
            local_startup_directory: None,
            local_startup_script: None,
            url: None,
            data_partition: None,
            url_user_agent: None,
            url_proxy: None,
            url_proxy_inherit_defaults: None,
            use_tmux_sessions: None,
            use_psmux_sessions: None,
            serial_line: None,
            serial_speed: None,
            rdp_options: None,
            vnc_options: None,
            ftp_options: None,
            cloud_storage_options: None,
            file_view_open_external: false,
            ssh_port_forwardings: None,
            workspace_id: None,
        })
        .expect("connection is created");

    assert_eq!(created.name, "Lab Host");
    assert_eq!(created.port, Some(2222));
    assert_eq!(created.proxy_jump.as_deref(), Some("jump.internal"));

    let tree = storage
        .list_connection_tree()
        .expect("connection tree loads");
    let root_connection = tree
        .connections
        .iter()
        .find(|connection| connection.host == "lab.internal")
        .expect("root connection exists");

    assert_eq!(root_connection.name, "Lab Host");
    assert_eq!(root_connection.tags, Vec::<String>::new());
}

#[test]
fn ssh_compression_override_round_trips_and_validates() {
    let storage = Storage::open(temp_db_path("ssh-compression")).expect("storage opens");

    // Default (no override) persists as NULL so the connection inherits the
    // global SSH compression default at launch.
    let inheriting = create_test_ssh_connection(&storage, "Inherits", "inherit.internal", None);
    assert_eq!(inheriting.ssh_compression, None);

    // An explicit override is stored verbatim and survives a reload.
    let overridden = storage
        .create_connection(CreateConnectionRequest {
            name: "No Compression".to_string(),
            host: "raw.internal".to_string(),
            user: "admin".to_string(),
            connection_type: "ssh".to_string(),
            folder_id: None,
            port: None,
            key_path: None,
            proxy_jump: None,
            ssh_socks_proxy: None,
            ssh_socks_proxy_username: None,
            ssh_socks_proxy_inherit_defaults: None,
            ssh_compression: Some("off".to_string()),
            ssh_old_protocols: None,
            auth_method: Some("agent".to_string()),
            local_shell: None,
            local_startup_directory: None,
            local_startup_script: None,
            url: None,
            data_partition: None,
            url_user_agent: None,
            url_proxy: None,
            url_proxy_inherit_defaults: None,
            use_tmux_sessions: None,
            use_psmux_sessions: None,
            serial_line: None,
            serial_speed: None,
            rdp_options: None,
            vnc_options: None,
            ftp_options: None,
            cloud_storage_options: None,
            file_view_open_external: false,
            ssh_port_forwardings: None,
            workspace_id: None,
        })
        .expect("connection is created");
    assert_eq!(overridden.ssh_compression.as_deref(), Some("off"));

    let reloaded = storage
        .list_connection_tree()
        .expect("connection tree loads");
    let reloaded = reloaded
        .connections
        .iter()
        .find(|connection| connection.host == "raw.internal")
        .expect("override connection exists");
    assert_eq!(reloaded.ssh_compression.as_deref(), Some("off"));

    // Only 'off' and 'fast' are accepted.
    let invalid = storage.create_connection(CreateConnectionRequest {
        name: "Bad".to_string(),
        host: "bad.internal".to_string(),
        user: "admin".to_string(),
        connection_type: "ssh".to_string(),
        folder_id: None,
        port: None,
        key_path: None,
        proxy_jump: None,
        ssh_socks_proxy: None,
        ssh_socks_proxy_username: None,
        ssh_socks_proxy_inherit_defaults: None,
        ssh_compression: Some("turbo".to_string()),
        ssh_old_protocols: None,
        auth_method: Some("agent".to_string()),
        local_shell: None,
        local_startup_directory: None,
        local_startup_script: None,
        url: None,
        data_partition: None,
        url_user_agent: None,
        url_proxy: None,
        url_proxy_inherit_defaults: None,
        use_tmux_sessions: None,
        use_psmux_sessions: None,
        serial_line: None,
        serial_speed: None,
        rdp_options: None,
        vnc_options: None,
        ftp_options: None,
        cloud_storage_options: None,
        file_view_open_external: false,
        ssh_port_forwardings: None,
        workspace_id: None,
    });
    assert!(
        invalid.is_err(),
        "invalid compression value must be rejected"
    );
}

#[test]
fn ssh_socks_proxy_username_round_trips_without_storing_passwords_in_sqlite() {
    let storage =
        Storage::open(temp_db_path("ssh-socks-proxy-credentials")).expect("storage opens");

    let created = storage
        .create_connection(CreateConnectionRequest {
            name: "Proxy Lab".to_string(),
            host: "lab.internal".to_string(),
            user: "admin".to_string(),
            connection_type: "ssh".to_string(),
            folder_id: None,
            port: Some(22),
            key_path: None,
            proxy_jump: None,
            ssh_socks_proxy: Some("  127.0.0.1:1080  ".to_string()),
            ssh_socks_proxy_username: Some("  proxy-user  ".to_string()),
            ssh_socks_proxy_inherit_defaults: Some(false),
            ssh_compression: None,
            ssh_old_protocols: None,
            auth_method: Some("agent".to_string()),
            local_shell: None,
            local_startup_directory: None,
            local_startup_script: None,
            url: None,
            data_partition: None,
            url_user_agent: None,
            url_proxy: None,
            url_proxy_inherit_defaults: None,
            use_tmux_sessions: None,
            use_psmux_sessions: None,
            serial_line: None,
            serial_speed: None,
            rdp_options: None,
            vnc_options: None,
            ftp_options: None,
            cloud_storage_options: None,
            file_view_open_external: false,
            ssh_port_forwardings: None,
            workspace_id: None,
        })
        .expect("connection is created");

    assert_eq!(created.ssh_socks_proxy.as_deref(), Some("127.0.0.1:1080"));
    assert_eq!(
        created.ssh_socks_proxy_username.as_deref(),
        Some("proxy-user")
    );

    let reloaded = storage
        .list_connection_tree()
        .expect("connection tree loads")
        .connections
        .into_iter()
        .find(|connection| connection.id == created.id)
        .expect("connection reloads");
    assert_eq!(reloaded.ssh_socks_proxy.as_deref(), Some("127.0.0.1:1080"));
    assert_eq!(
        reloaded.ssh_socks_proxy_username.as_deref(),
        Some("proxy-user")
    );

    let sqlite_bytes = fs::read(&storage.db_path).expect("database is readable");
    let sqlite_text = String::from_utf8_lossy(&sqlite_bytes);
    assert!(!sqlite_text.contains("proxy-login-password"));
}

#[test]
fn local_connection_persists_startup_directory_and_script() {
    let storage = Storage::open(temp_db_path("local-startup-options")).expect("storage opens");

    let created = storage
        .create_connection(CreateConnectionRequest {
            name: "Project Shell".to_string(),
            host: "localhost".to_string(),
            user: "local".to_string(),
            connection_type: "local".to_string(),
            folder_id: None,
            port: None,
            key_path: None,
            proxy_jump: None,
            ssh_socks_proxy: None,
            ssh_socks_proxy_username: None,
            ssh_socks_proxy_inherit_defaults: None,
            ssh_compression: None,
            ssh_old_protocols: None,
            auth_method: None,
            local_shell: Some("powershell.exe".to_string()),
            local_startup_directory: Some("  C:\\Work\\KKTerm  ".to_string()),
            local_startup_script: Some("  npm run check  ".to_string()),
            url: None,
            data_partition: None,
            url_user_agent: None,
            url_proxy: None,
            url_proxy_inherit_defaults: None,
            use_tmux_sessions: None,
            use_psmux_sessions: None,
            serial_line: None,
            serial_speed: None,
            rdp_options: None,
            vnc_options: None,
            ftp_options: None,
            cloud_storage_options: None,
            file_view_open_external: false,
            ssh_port_forwardings: None,
            workspace_id: None,
        })
        .expect("local connection is created");

    assert_eq!(
        created.local_startup_directory.as_deref(),
        Some("C:\\Work\\KKTerm")
    );
    assert_eq!(
        created.local_startup_script.as_deref(),
        Some("npm run check")
    );

    let tree = storage
        .list_connection_tree()
        .expect("connection tree loads");
    let reloaded = tree
        .connections
        .iter()
        .find(|connection| connection.id == created.id)
        .expect("local connection reloads");
    assert_eq!(
        reloaded.local_startup_directory.as_deref(),
        Some("C:\\Work\\KKTerm")
    );
    assert_eq!(
        reloaded.local_startup_script.as_deref(),
        Some("npm run check")
    );
}

#[test]
fn ssh_connection_persists_startup_script() {
    let storage = Storage::open(temp_db_path("ssh-startup-script")).expect("storage opens");

    let created = storage
        .create_connection(CreateConnectionRequest {
            name: "Project SSH".to_string(),
            host: "server.internal".to_string(),
            user: "admin".to_string(),
            connection_type: "ssh".to_string(),
            folder_id: None,
            port: None,
            key_path: None,
            proxy_jump: None,
            ssh_socks_proxy: None,
            ssh_socks_proxy_username: None,
            ssh_socks_proxy_inherit_defaults: None,
            ssh_compression: None,
            ssh_old_protocols: None,
            auth_method: None,
            local_shell: None,
            local_startup_directory: None,
            local_startup_script: Some("  cd /srv/app\nsource .venv/bin/activate  ".to_string()),
            url: None,
            data_partition: None,
            url_user_agent: None,
            url_proxy: None,
            url_proxy_inherit_defaults: None,
            use_tmux_sessions: None,
            use_psmux_sessions: None,
            serial_line: None,
            serial_speed: None,
            rdp_options: None,
            vnc_options: None,
            ftp_options: None,
            cloud_storage_options: None,
            file_view_open_external: false,
            ssh_port_forwardings: None,
            workspace_id: None,
        })
        .expect("SSH connection is created");

    assert_eq!(
        created.local_startup_script.as_deref(),
        Some("cd /srv/app\nsource .venv/bin/activate")
    );

    let tree = storage
        .list_connection_tree()
        .expect("connection tree loads");
    let reloaded = tree
        .connections
        .iter()
        .find(|connection| connection.id == created.id)
        .expect("SSH connection reloads");
    assert_eq!(
        reloaded.local_startup_script.as_deref(),
        Some("cd /srv/app\nsource .venv/bin/activate")
    );
}

#[test]
fn local_connection_persists_psmux_preference() {
    let storage = Storage::open(temp_db_path("local-psmux-preference")).expect("storage opens");

    let created = storage
        .create_connection(CreateConnectionRequest {
            name: "psmux Shell".to_string(),
            host: "localhost".to_string(),
            user: "local".to_string(),
            connection_type: "local".to_string(),
            folder_id: None,
            port: None,
            key_path: None,
            proxy_jump: None,
            ssh_socks_proxy: None,
            ssh_socks_proxy_username: None,
            ssh_socks_proxy_inherit_defaults: None,
            ssh_compression: None,
            ssh_old_protocols: None,
            auth_method: None,
            local_shell: Some("pwsh.exe".to_string()),
            local_startup_directory: None,
            local_startup_script: None,
            url: None,
            data_partition: None,
            url_user_agent: None,
            url_proxy: None,
            url_proxy_inherit_defaults: None,
            use_tmux_sessions: None,
            use_psmux_sessions: Some(true),
            serial_line: None,
            serial_speed: None,
            rdp_options: None,
            vnc_options: None,
            ftp_options: None,
            cloud_storage_options: None,
            file_view_open_external: false,
            ssh_port_forwardings: None,
            workspace_id: None,
        })
        .expect("local psmux connection is created");
    assert!(created.use_psmux_sessions);

    let reloaded = storage
        .list_connection_tree()
        .expect("connection tree loads")
        .connections
        .into_iter()
        .find(|connection| connection.id == created.id)
        .expect("local psmux connection reloads");
    assert!(reloaded.use_psmux_sessions);

    // psmux is local-only: an SSH Connection ignores the flag even when set.
    let ssh = storage
        .create_connection(CreateConnectionRequest {
            name: "Remote".to_string(),
            host: "remote.internal".to_string(),
            user: "admin".to_string(),
            connection_type: "ssh".to_string(),
            folder_id: None,
            port: None,
            key_path: None,
            proxy_jump: None,
            ssh_socks_proxy: None,
            ssh_socks_proxy_username: None,
            ssh_socks_proxy_inherit_defaults: None,
            ssh_compression: None,
            ssh_old_protocols: None,
            auth_method: Some("agent".to_string()),
            local_shell: None,
            local_startup_directory: None,
            local_startup_script: None,
            url: None,
            data_partition: None,
            url_user_agent: None,
            url_proxy: None,
            url_proxy_inherit_defaults: None,
            use_tmux_sessions: None,
            use_psmux_sessions: Some(true),
            serial_line: None,
            serial_speed: None,
            rdp_options: None,
            vnc_options: None,
            ftp_options: None,
            cloud_storage_options: None,
            file_view_open_external: false,
            ssh_port_forwardings: None,
            workspace_id: None,
        })
        .expect("ssh connection is created");
    assert!(!ssh.use_psmux_sessions);
}

#[test]
fn local_files_connection_can_be_created_with_starting_directory() {
    let storage = Storage::open(temp_db_path("local-files-connection")).expect("storage opens");

    let created = storage
        .create_connection(CreateConnectionRequest {
            name: "Project Files".to_string(),
            host: String::new(),
            user: String::new(),
            connection_type: "localFiles".to_string(),
            folder_id: None,
            port: None,
            key_path: None,
            proxy_jump: None,
            ssh_socks_proxy: None,
            ssh_socks_proxy_username: None,
            ssh_socks_proxy_inherit_defaults: None,
            ssh_compression: None,
            ssh_old_protocols: None,
            auth_method: None,
            local_shell: None,
            local_startup_directory: Some("  C:\\Users\\user\\.claude  ".to_string()),
            local_startup_script: None,
            url: None,
            data_partition: None,
            url_user_agent: None,
            url_proxy: None,
            url_proxy_inherit_defaults: None,
            use_tmux_sessions: None,
            use_psmux_sessions: None,
            serial_line: None,
            serial_speed: None,
            rdp_options: None,
            vnc_options: None,
            ftp_options: None,
            cloud_storage_options: None,
            file_view_open_external: false,
            ssh_port_forwardings: None,
            workspace_id: None,
        })
        .expect("local File Explorer connection is created");

    assert_eq!(created.connection_type, "localFiles");
    assert_eq!(created.host, "localhost");
    assert_eq!(created.user, "");
    assert_eq!(
        created.local_startup_directory.as_deref(),
        Some("C:\\Users\\user\\.claude")
    );
}

#[test]
fn file_view_connection_persists_file_path_and_no_host() {
    let storage = Storage::open(temp_db_path("file-view-connection")).expect("storage opens");

    let created = storage
        .create_connection(CreateConnectionRequest {
            name: "syslog".to_string(),
            host: String::new(),
            user: String::new(),
            connection_type: "fileView".to_string(),
            folder_id: None,
            port: None,
            key_path: None,
            proxy_jump: None,
            ssh_socks_proxy: None,
            ssh_socks_proxy_username: None,
            ssh_socks_proxy_inherit_defaults: None,
            ssh_compression: None,
            ssh_old_protocols: None,
            auth_method: None,
            local_shell: None,
            // The Document reuses the local-path slot to store the target
            // file path.
            local_startup_directory: Some("  /var/log/syslog  ".to_string()),
            local_startup_script: None,
            url: None,
            data_partition: None,
            url_user_agent: None,
            url_proxy: None,
            url_proxy_inherit_defaults: None,
            use_tmux_sessions: None,
            use_psmux_sessions: None,
            serial_line: None,
            serial_speed: None,
            rdp_options: None,
            vnc_options: None,
            ftp_options: None,
            cloud_storage_options: None,
            file_view_open_external: true,
            ssh_port_forwardings: None,
            workspace_id: None,
        })
        .expect("Document connection is created");

    assert_eq!(created.connection_type, "fileView");
    assert_eq!(created.host, "localhost");
    assert_eq!(created.user, "");
    assert_eq!(
        created.local_startup_directory.as_deref(),
        Some("/var/log/syslog")
    );
    assert!(created.file_view_open_external);

    // The new kind must round-trip through the connection tree listing,
    // which exercises the CHECK constraint and row deserialization.
    let listed = storage
        .list_connection_tree()
        .expect("connection tree lists");
    assert!(
        listed
            .connections
            .iter()
            .any(|connection| connection.id == created.id
                && connection.connection_type == "fileView"
                && connection.file_view_open_external),
        "Document connection should appear in the tree"
    );
}

#[test]
fn create_connection_can_persist_remote_desktop_connections() {
    let storage = Storage::open(temp_db_path("remote-desktop-create")).expect("storage opens");

    let rdp = storage
        .create_connection(CreateConnectionRequest {
            name: "Jump Box".to_string(),
            host: "jumpbox.internal".to_string(),
            user: "DOMAIN\\admin".to_string(),
            connection_type: "rdp".to_string(),
            folder_id: None,
            port: Some(3389),
            key_path: Some("C:\\ignored\\id_ed25519".to_string()),
            proxy_jump: Some("ignored.internal".to_string()),
            ssh_socks_proxy: None,
            ssh_socks_proxy_username: None,
            ssh_socks_proxy_inherit_defaults: None,
            ssh_compression: None,
            ssh_old_protocols: None,
            auth_method: Some("password".to_string()),
            local_shell: None,
            local_startup_directory: None,
            local_startup_script: None,
            url: None,
            data_partition: None,
            url_user_agent: None,
            url_proxy: None,
            url_proxy_inherit_defaults: None,
            use_tmux_sessions: Some(true),
            use_psmux_sessions: None,
            serial_line: None,
            serial_speed: None,
            rdp_options: None,
            vnc_options: None,
            ftp_options: None,
            cloud_storage_options: None,
            file_view_open_external: false,
            ssh_port_forwardings: None,
            workspace_id: None,
        })
        .expect("RDP connection is created");

    assert_eq!(rdp.connection_type, "rdp");
    assert_eq!(rdp.host, "jumpbox.internal");
    assert_eq!(rdp.user, "DOMAIN\\admin");
    assert_eq!(rdp.port, Some(3389));
    assert!(rdp.key_path.is_none());
    assert!(rdp.proxy_jump.is_none());
    assert!(!rdp.use_tmux_sessions);

    let vnc = storage
        .create_connection(CreateConnectionRequest {
            name: "Console VNC".to_string(),
            host: "console.internal".to_string(),
            user: "   ".to_string(),
            connection_type: "vnc".to_string(),
            folder_id: None,
            port: Some(5900),
            key_path: None,
            proxy_jump: None,
            ssh_socks_proxy: None,
            ssh_socks_proxy_username: None,
            ssh_socks_proxy_inherit_defaults: None,
            ssh_compression: None,
            ssh_old_protocols: None,
            auth_method: None,
            local_shell: None,
            local_startup_directory: None,
            local_startup_script: None,
            url: None,
            data_partition: None,
            url_user_agent: None,
            url_proxy: None,
            url_proxy_inherit_defaults: None,
            use_tmux_sessions: None,
            use_psmux_sessions: None,
            serial_line: None,
            serial_speed: None,
            rdp_options: None,
            vnc_options: None,
            ftp_options: None,
            cloud_storage_options: None,
            file_view_open_external: false,
            ssh_port_forwardings: None,
            workspace_id: None,
        })
        .expect("VNC connection is created");

    assert_eq!(vnc.connection_type, "vnc");
    assert_eq!(vnc.user, "");
    assert_eq!(vnc.port, Some(5900));
}

#[test]
fn create_connection_can_persist_telnet_and_serial_connections() {
    let storage = Storage::open(temp_db_path("telnet-serial-create")).expect("storage opens");

    let telnet = storage
        .create_connection(CreateConnectionRequest {
            name: "Legacy Router".to_string(),
            host: "router.internal".to_string(),
            user: "admin".to_string(),
            connection_type: "telnet".to_string(),
            folder_id: None,
            port: Some(23),
            key_path: Some("C:\\ignored\\id_ed25519".to_string()),
            proxy_jump: Some("ignored.internal".to_string()),
            ssh_socks_proxy: None,
            ssh_socks_proxy_username: None,
            ssh_socks_proxy_inherit_defaults: None,
            ssh_compression: None,
            ssh_old_protocols: None,
            auth_method: Some("agent".to_string()),
            local_shell: None,
            local_startup_directory: None,
            local_startup_script: None,
            url: None,
            data_partition: None,
            url_user_agent: None,
            url_proxy: None,
            url_proxy_inherit_defaults: None,
            use_tmux_sessions: Some(true),
            use_psmux_sessions: None,
            serial_line: None,
            serial_speed: None,
            rdp_options: None,
            vnc_options: None,
            ftp_options: None,
            cloud_storage_options: None,
            file_view_open_external: false,
            ssh_port_forwardings: None,
            workspace_id: None,
        })
        .expect("Telnet connection is created");

    assert_eq!(telnet.connection_type, "telnet");
    assert_eq!(telnet.auth_method, "password");
    assert!(telnet.key_path.is_none());
    assert!(telnet.proxy_jump.is_none());
    assert!(!telnet.use_tmux_sessions);

    let serial = storage
        .create_connection(CreateConnectionRequest {
            name: "Console Cable".to_string(),
            host: String::new(),
            user: "ignored".to_string(),
            connection_type: "serial".to_string(),
            folder_id: None,
            port: Some(22),
            key_path: None,
            proxy_jump: None,
            ssh_socks_proxy: None,
            ssh_socks_proxy_username: None,
            ssh_socks_proxy_inherit_defaults: None,
            ssh_compression: None,
            ssh_old_protocols: None,
            auth_method: None,
            local_shell: None,
            local_startup_directory: None,
            local_startup_script: None,
            url: None,
            data_partition: None,
            url_user_agent: None,
            url_proxy: None,
            url_proxy_inherit_defaults: None,
            use_tmux_sessions: None,
            use_psmux_sessions: None,
            serial_line: Some("COM7".to_string()),
            serial_speed: Some(115200),
            rdp_options: None,
            vnc_options: None,
            ftp_options: None,
            cloud_storage_options: None,
            file_view_open_external: false,
            ssh_port_forwardings: None,
            workspace_id: None,
        })
        .expect("Serial connection is created");

    assert_eq!(serial.connection_type, "serial");
    assert_eq!(serial.host, "COM7");
    assert_eq!(serial.user, "");
    assert_eq!(serial.port, None);
    assert_eq!(serial.serial_line.as_deref(), Some("COM7"));
    assert_eq!(serial.serial_speed, Some(115200));
}

#[test]
fn url_credentials_round_trip_without_storing_passwords_in_sqlite() {
    let storage = Storage::open(temp_db_path("url-credentials")).expect("storage opens");
    let created = storage
        .create_connection(CreateConnectionRequest {
            name: "Router UI".to_string(),
            host: String::new(),
            user: String::new(),
            connection_type: "url".to_string(),
            folder_id: None,
            port: None,
            key_path: None,
            proxy_jump: None,
            ssh_socks_proxy: None,
            ssh_socks_proxy_username: None,
            ssh_socks_proxy_inherit_defaults: None,
            ssh_compression: None,
            ssh_old_protocols: None,
            auth_method: None,
            local_shell: None,
            local_startup_directory: None,
            local_startup_script: None,
            url: Some("router.internal".to_string()),
            data_partition: Some("ops".to_string()),
            url_user_agent: Some(" CustomUA ".to_string()),
            url_proxy: Some(" socks5://127.0.0.1:1080 ".to_string()),
            url_proxy_inherit_defaults: Some(false),
            use_tmux_sessions: None,
            use_psmux_sessions: None,
            serial_line: None,
            serial_speed: None,
            rdp_options: None,
            vnc_options: None,
            ftp_options: None,
            cloud_storage_options: None,
            file_view_open_external: false,
            ssh_port_forwardings: None,
            workspace_id: None,
        })
        .expect("URL connection is created");

    assert_eq!(created.url.as_deref(), Some("https://router.internal/"));
    assert_eq!(
        created.url_proxy.as_deref(),
        Some("socks5://127.0.0.1:1080")
    );
    assert!(!created.url_proxy_inherit_defaults);
    assert!(!created.has_url_credential);

    let updated = storage
        .upsert_url_credential(UpsertUrlCredentialRequest {
            connection_id: created.id.clone(),
            username: "admin".to_string(),
            page_url: None,
            username_selector: None,
            password_selector: None,
            field_values: None,
        })
        .expect("URL credential metadata is stored");
    assert!(updated.has_url_credential);
    assert_eq!(updated.url_credential_username.as_deref(), Some("admin"));

    let tree = storage
        .list_connection_tree()
        .expect("connection tree loads");
    let reloaded = tree
        .connections
        .iter()
        .find(|connection| connection.id == created.id)
        .expect("URL connection exists");
    assert!(reloaded.has_url_credential);
    assert_eq!(reloaded.url_credential_username.as_deref(), Some("admin"));
    assert_eq!(
        reloaded.url_proxy.as_deref(),
        Some("socks5://127.0.0.1:1080")
    );
    assert!(!reloaded.url_proxy_inherit_defaults);

    let duplicated = storage
        .duplicate_connection(DuplicateConnectionRequest {
            id: created.id,
            name: Some("Router UI copy".to_string()),
        })
        .expect("URL connection is duplicated");
    assert_eq!(
        duplicated.url_proxy.as_deref(),
        Some("socks5://127.0.0.1:1080")
    );
    assert!(!duplicated.url_proxy_inherit_defaults);
}

#[test]
fn connection_icon_data_url_updates_for_any_connection_type() {
    let storage = Storage::open(temp_db_path("connection-icon-data-url")).expect("storage opens");
    let created = create_test_ssh_connection(&storage, "Bastion", "bastion.internal", None);
    let icon_data_url = " data:image/png;base64,customicon ".to_string();

    let updated = storage
        .update_connection_icon_data_url(created.id.clone(), Some(icon_data_url))
        .expect("connection icon is updated")
        .expect("changed icon returns the updated connection");

    assert_eq!(
        updated.icon_data_url.as_deref(),
        Some("data:image/png;base64,customicon")
    );

    let tree = storage
        .list_connection_tree()
        .expect("connection tree loads");
    let reloaded = tree
        .connections
        .iter()
        .find(|connection| connection.id == created.id)
        .expect("connection exists");
    assert_eq!(
        reloaded.icon_data_url.as_deref(),
        Some("data:image/png;base64,customicon")
    );

    let cleared = storage
        .update_connection_icon_data_url(created.id.clone(), None)
        .expect("connection icon is cleared")
        .expect("cleared icon returns the updated connection");
    assert!(cleared.icon_data_url.is_none());
}

#[test]
fn connection_brand_icon_ref_updates_for_any_connection_type() {
    let storage = Storage::open(temp_db_path("connection-brand-icon-ref")).expect("storage opens");
    let created = create_test_ssh_connection(&storage, "Claude", "claude.internal", None);

    let updated = storage
        .update_connection_icon_data_url(created.id.clone(), Some("brand:claude-code".to_string()))
        .expect("brand icon ref is updated")
        .expect("changed icon returns the updated connection");

    assert_eq!(updated.icon_data_url.as_deref(), Some("brand:claude-code"));
}

#[test]
fn connection_reicon_ref_updates_for_any_connection_type() {
    let storage = Storage::open(temp_db_path("connection-reicon-ref")).expect("storage opens");
    let created = create_test_ssh_connection(&storage, "Bastion", "bastion.internal", None);

    let updated = storage
        .update_connection_icon_data_url(created.id.clone(), Some("reicon:Server".to_string()))
        .expect("reicon ref is updated")
        .expect("changed icon returns the updated connection");

    assert_eq!(updated.icon_data_url.as_deref(), Some("reicon:Server"));
}

#[test]
fn connection_icon_color_updates_for_any_connection_type() {
    let storage = Storage::open(temp_db_path("connection-icon-color")).expect("storage opens");
    let created = create_test_ssh_connection(&storage, "Bastion", "bastion.internal", None);

    let updated = storage
        .update_connection_icon_color(created.id.clone(), Some(" #ff375f ".to_string()))
        .expect("connection icon foreground is updated")
        .expect("changed foreground returns the updated connection");

    assert_eq!(updated.icon_color.as_deref(), Some("#ff375f"));

    let tree = storage
        .list_connection_tree()
        .expect("connection tree loads");
    let reloaded = tree
        .connections
        .iter()
        .find(|connection| connection.id == created.id)
        .expect("connection exists");
    assert_eq!(reloaded.icon_color.as_deref(), Some("#ff375f"));

    let cleared = storage
        .update_connection_icon_color(created.id.clone(), None)
        .expect("connection icon foreground is cleared")
        .expect("cleared foreground returns the updated connection");
    assert!(cleared.icon_color.is_none());
}

#[test]
fn connection_icon_background_color_updates_for_any_connection_type() {
    let storage = Storage::open(temp_db_path("connection-icon-background")).expect("storage opens");
    let created = create_test_ssh_connection(&storage, "Bastion", "bastion.internal", None);

    let updated = storage
        .update_connection_icon_background_color(created.id.clone(), Some(" #2563eb ".to_string()))
        .expect("connection icon background is updated")
        .expect("changed background returns the updated connection");

    assert_eq!(updated.icon_background_color.as_deref(), Some("#2563eb"));

    let tree = storage
        .list_connection_tree()
        .expect("connection tree loads");
    let reloaded = tree
        .connections
        .iter()
        .find(|connection| connection.id == created.id)
        .expect("connection exists");
    assert_eq!(reloaded.icon_background_color.as_deref(), Some("#2563eb"));

    let cleared = storage
        .update_connection_icon_background_color(created.id.clone(), None)
        .expect("connection icon background is cleared")
        .expect("cleared background returns the updated connection");
    assert!(cleared.icon_background_color.is_none());
}

#[test]
fn connection_terminal_appearance_updates_and_persists() {
    let storage =
        Storage::open(temp_db_path("connection-terminal-appearance")).expect("storage opens");
    let created = create_test_ssh_connection(&storage, "Bastion", "bastion.internal", None);
    assert_eq!(created.terminal_opacity, Some(DEFAULT_TERMINAL_OPACITY));
    assert!(created.terminal_background.is_none());

    let background = crate::dashboard_storage::DashboardBackground::Preset {
        preset: "midnight".to_string(),
    };
    let updated = storage
        .update_connection_terminal_appearance(
            created.id.clone(),
            Some(82),
            Some(background.clone()),
        )
        .expect("terminal appearance is updated")
        .expect("changed appearance returns the updated connection");

    assert_eq!(updated.terminal_opacity, Some(82));
    assert_eq!(updated.terminal_background, Some(background.clone()));

    let tree = storage
        .list_connection_tree()
        .expect("connection tree loads");
    let reloaded = tree
        .connections
        .iter()
        .find(|connection| connection.id == created.id)
        .expect("connection exists");
    assert_eq!(reloaded.terminal_opacity, Some(82));
    assert_eq!(reloaded.terminal_background, Some(background));

    let cleared = storage
        .update_connection_terminal_appearance(
            created.id.clone(),
            Some(DEFAULT_TERMINAL_OPACITY),
            None,
        )
        .expect("terminal appearance is cleared")
        .expect("cleared appearance returns the updated connection");
    assert_eq!(cleared.terminal_opacity, Some(DEFAULT_TERMINAL_OPACITY));
    assert!(cleared.terminal_background.is_none());
}

#[test]
fn connection_tab_title_updates_without_renaming_connection() {
    let storage = Storage::open(temp_db_path("connection-tab-title")).expect("storage opens");
    let created = create_test_ssh_connection(&storage, "pb60", "pb60.internal", None);

    let updated = storage
        .update_connection_tab_title(created.id.clone(), Some(" My Terminal ".to_string()))
        .expect("tab title updates")
        .expect("changed connection is returned");

    assert_eq!(updated.name, "pb60");
    assert_eq!(updated.tab_title.as_deref(), Some("My Terminal"));

    let reloaded = storage
        .list_connection_tree()
        .expect("connection tree reloads")
        .connections
        .into_iter()
        .find(|connection| connection.id == created.id)
        .expect("connection remains listed");

    assert_eq!(reloaded.name, "pb60");
    assert_eq!(reloaded.tab_title.as_deref(), Some("My Terminal"));
}

#[test]
fn stored_credential_candidates_include_connection_url_and_widget_metadata() {
    let storage =
        Storage::open(temp_db_path("stored-credential-candidates")).expect("storage opens");

    let ssh = storage
        .create_connection(CreateConnectionRequest {
            name: "Password Host".to_string(),
            host: "password.internal".to_string(),
            user: "admin".to_string(),
            connection_type: "ssh".to_string(),
            folder_id: None,
            port: None,
            key_path: None,
            proxy_jump: None,
            ssh_socks_proxy: None,
            ssh_socks_proxy_username: None,
            ssh_socks_proxy_inherit_defaults: None,
            ssh_compression: None,
            ssh_old_protocols: None,
            auth_method: Some("password".to_string()),
            local_shell: None,
            local_startup_directory: None,
            local_startup_script: None,
            url: None,
            data_partition: None,
            url_user_agent: None,
            url_proxy: None,
            url_proxy_inherit_defaults: None,
            use_tmux_sessions: None,
            use_psmux_sessions: None,
            serial_line: None,
            serial_speed: None,
            rdp_options: None,
            vnc_options: None,
            ftp_options: None,
            cloud_storage_options: None,
            file_view_open_external: false,
            ssh_port_forwardings: None,
            workspace_id: None,
        })
        .expect("SSH connection is created");
    let url = storage
        .create_connection(CreateConnectionRequest {
            name: "Portal".to_string(),
            host: String::new(),
            user: String::new(),
            connection_type: "url".to_string(),
            folder_id: None,
            port: None,
            key_path: None,
            proxy_jump: None,
            ssh_socks_proxy: None,
            ssh_socks_proxy_username: None,
            ssh_socks_proxy_inherit_defaults: None,
            ssh_compression: None,
            ssh_old_protocols: None,
            auth_method: None,
            local_shell: None,
            local_startup_directory: None,
            local_startup_script: None,
            url: Some("https://portal.example".to_string()),
            data_partition: None,
            url_user_agent: None,
            url_proxy: None,
            url_proxy_inherit_defaults: None,
            use_tmux_sessions: None,
            use_psmux_sessions: None,
            serial_line: None,
            serial_speed: None,
            rdp_options: None,
            vnc_options: None,
            ftp_options: None,
            cloud_storage_options: None,
            file_view_open_external: false,
            ssh_port_forwardings: None,
            workspace_id: None,
        })
        .expect("URL connection is created");
    storage
        .upsert_url_credential(UpsertUrlCredentialRequest {
            connection_id: url.id.clone(),
            username: "web-user".to_string(),
            page_url: None,
            username_selector: None,
            password_selector: None,
            field_values: None,
        })
        .expect("URL credential metadata is stored");

    storage.with_connection(|connection| {
            connection.execute(
                "INSERT INTO dashboard_views (id, title, sort_order, grid_density)
                 VALUES ('view-1', 'Default', 0, 'default')",
                [],
            ).map_err(to_storage_error)?;
            connection.execute(
                "INSERT INTO dashboard_custom_widgets
                    (id, title, summary, category, body_json, settings_schema_json, created_by)
                 VALUES
                    ('cw-1', 'API Widget', '', 'custom',
                     '{\"source\":\"console.log(1)\",\"permissions\":{\"network\":false}}',
                     '{\"fields\":[{\"type\":\"secret\",\"key\":\"apiKey\",\"label\":\"API key\"}]}',
                     'agent')",
                [],
            ).map_err(to_storage_error)?;
            connection.execute(
                "INSERT INTO dashboard_widget_instances
                    (id, view_id, kind, source_id, preset, accent_name, icon_name, custom_title,
                     glass, action_direction, settings_values_json, body_opacity,
                     grid_x, grid_y, grid_w, grid_h, sort_order)
                 VALUES
                    ('inst-1', 'view-1', 'script', 'cw-1', 'panel', 'blue', 'Key', NULL,
                     0, NULL,
                     '{\"apiKey\":{\"type\":\"secretRef\",\"ownerId\":\"dashboard-widget-secret:inst-1:apiKey\",\"hasSecret\":true}}',
                     NULL, 0, 0, 4, 3, 0)",
                [],
            ).map_err(to_storage_error)?;
            Ok(())
        }).expect("dashboard widget metadata is inserted");

    let candidates = storage
        .list_stored_credential_candidates()
        .expect("credential candidates load");

    assert!(candidates.iter().any(|candidate| {
        candidate.kind == "connectionPassword" && candidate.owner_id == ssh.id
    }));
    assert!(
        candidates
            .iter()
            .any(|candidate| { candidate.kind == "urlPassword" && candidate.owner_id == url.id })
    );
    assert!(candidates.iter().any(|candidate| {
        candidate.kind == "widgetSecret"
            && candidate.owner_id == "dashboard-widget-secret:inst-1:apiKey"
    }));
}

#[test]
fn connection_password_credentials_use_origin_type_and_connection_name_labels() {
    let storage =
        Storage::open(temp_db_path("connection-password-credentials")).expect("storage opens");
    let first = create_test_ssh_connection(&storage, "Bastion One", "bastion.internal", None);
    let second = create_test_ssh_connection(&storage, "Bastion Two", "bastion.internal", None);

    let first_credential = storage
        .create_connection_password_credential_metadata(first.id.clone(), None)
        .expect("first credential metadata is created");
    let second_credential = storage
        .create_connection_password_credential_metadata(second.id.clone(), None)
        .expect("second credential metadata is created");

    assert_eq!(first_credential.connection_type, "ssh");
    assert_eq!(first_credential.username, "admin");
    assert_eq!(first_credential.label, "Bastion One");
    assert_eq!(second_credential.label, "Bastion Two");
}

#[test]
fn assigning_connection_password_credential_allows_cross_protocol_reuse() {
    let storage = Storage::open(temp_db_path("connection-password-credential-assign"))
        .expect("storage opens");
    let ssh = create_test_ssh_connection(&storage, "SSH", "ssh.internal", None);
    let rdp = storage
        .create_connection(CreateConnectionRequest {
            name: "RDP".to_string(),
            host: "rdp.internal".to_string(),
            user: "rdp-only-user".to_string(),
            connection_type: "rdp".to_string(),
            folder_id: None,
            port: None,
            key_path: None,
            proxy_jump: None,
            ssh_socks_proxy: None,
            ssh_socks_proxy_username: None,
            ssh_socks_proxy_inherit_defaults: None,
            ssh_compression: None,
            ssh_old_protocols: None,
            auth_method: None,
            local_shell: None,
            local_startup_directory: None,
            local_startup_script: None,
            url: None,
            data_partition: None,
            url_user_agent: None,
            url_proxy: None,
            url_proxy_inherit_defaults: None,
            use_tmux_sessions: None,
            use_psmux_sessions: None,
            serial_line: None,
            serial_speed: None,
            rdp_options: None,
            vnc_options: None,
            ftp_options: None,
            cloud_storage_options: None,
            file_view_open_external: false,
            ssh_port_forwardings: None,
            workspace_id: None,
        })
        .expect("RDP connection is created");
    let credential = storage
        .create_connection_password_credential_metadata(ssh.id.clone(), None)
        .expect("SSH credential metadata is created");

    let assigned = storage
        .assign_connection_password_credential(ssh.id.clone(), credential.id.clone())
        .expect("matching credential can be assigned");
    assert_eq!(
        assigned.password_credential_id.as_deref(),
        Some(credential.id.as_str())
    );
    let assigned = storage
        .assign_connection_password_credential(rdp.id, credential.id.clone())
        .expect("the same username and password can be reused for RDP");
    assert_eq!(
        assigned.password_credential_id.as_deref(),
        Some(credential.id.as_str())
    );
    assert_eq!(assigned.user, "admin");
}

#[test]
fn connection_password_credential_metadata_uses_custom_label_when_given() {
    let storage =
        Storage::open(temp_db_path("connection-password-credential-label")).expect("storage opens");
    let connection = create_test_ssh_connection(&storage, "Bastion", "bastion.internal", None);

    let credential = storage
        .create_connection_password_credential_metadata(
            connection.id.clone(),
            Some("  Corp admin  ".to_string()),
        )
        .expect("credential metadata is created");
    assert_eq!(credential.label, "Corp admin");

    let error = match storage
        .create_connection_password_credential_metadata(connection.id, Some("   ".to_string()))
    {
        Ok(_) => panic!("blank custom label is rejected"),
        Err(error) => error,
    };
    assert_eq!(error, "credential label is required");
}

#[test]
fn update_connection_password_credential_updates_editable_metadata() {
    let storage = Storage::open(temp_db_path("connection-password-credential-update"))
        .expect("storage opens");
    let connection = create_test_ssh_connection(&storage, "Bastion", "bastion.internal", None);
    let credential = storage
        .create_connection_password_credential_metadata(connection.id.clone(), None)
        .expect("credential metadata is created");
    storage
        .assign_connection_password_credential(connection.id.clone(), credential.id.clone())
        .expect("connection links to the credential");

    let updated = storage
        .update_connection_password_credential(
            credential.id.clone(),
            Some(" Corp admins ".to_string()),
            Some(" root ".to_string()),
        )
        .expect("credential updates");
    assert_eq!(updated.label, "Corp admins");
    assert_eq!(updated.username, "root");
    assert!(updated.updated_at >= credential.updated_at);
    assert_eq!(
        storage
            .get_connection(&connection.id)
            .expect("linked connection loads")
            .user,
        "root"
    );

    let untouched = storage
        .update_connection_password_credential(credential.id.clone(), None, None)
        .expect("empty update keeps existing values");
    assert_eq!(untouched.label, "Corp admins");
    assert_eq!(untouched.username, "root");

    let error = match storage.update_connection_password_credential(
        credential.id.clone(),
        Some("  ".to_string()),
        None,
    ) {
        Ok(_) => panic!("blank label is rejected"),
        Err(error) => error,
    };
    assert_eq!(error, "credential label is required");

    let error =
        match storage.update_connection_password_credential("missing".to_string(), None, None) {
            Ok(_) => panic!("unknown credential is rejected"),
            Err(error) => error,
        };
    assert_eq!(error, "password credential was not found");
}

#[test]
fn connection_password_credential_usage_counts_and_lists_linked_connections() {
    let storage =
        Storage::open(temp_db_path("connection-password-credential-usage")).expect("storage opens");
    let first = create_test_ssh_connection(&storage, "Alpha", "alpha.internal", None);
    let second = create_test_ssh_connection(&storage, "Beta", "beta.internal", None);
    let credential = storage
        .create_connection_password_credential_metadata(first.id.clone(), None)
        .expect("credential metadata is created");
    storage
        .assign_connection_password_credential(first.id.clone(), credential.id.clone())
        .expect("first connection links");
    storage
        .assign_connection_password_credential(second.id.clone(), credential.id.clone())
        .expect("second connection links");

    let listed = storage
        .list_connection_password_credentials()
        .expect("credentials list");
    let summary = listed
        .iter()
        .find(|entry| entry.id == credential.id)
        .expect("credential is listed");
    assert_eq!(summary.usage_count, 2);

    let usage = storage
        .list_connection_password_credential_usage(credential.id.clone())
        .expect("usage list");
    let names: Vec<&str> = usage.iter().map(|entry| entry.name.as_str()).collect();
    assert_eq!(names, vec!["Alpha", "Beta"]);
    assert_eq!(usage[0].connection_type, "ssh");

    storage
        .unassign_connection_password_credential(first.id.clone())
        .expect("unassign clears the link");
    let usage = storage
        .list_connection_password_credential_usage(credential.id.clone())
        .expect("usage list after unassign");
    assert_eq!(usage.len(), 1);
    let remaining = storage.get_connection(&first.id).expect("connection loads");
    assert_eq!(remaining.password_credential_id, None);
}

#[test]
fn standalone_connection_password_credential_needs_only_label_and_username() {
    let storage = Storage::open(temp_db_path("connection-password-credential-standalone"))
        .expect("storage opens");

    let credential = storage
        .create_standalone_connection_password_credential(
            " Corp shared ".to_string(),
            " admin ".to_string(),
        )
        .expect("standalone credential is created");
    assert_eq!(credential.label, "Corp shared");
    assert_eq!(credential.username, "admin");
    assert_eq!(credential.created_from_connection_id, None);
    assert_eq!(credential.usage_count, 0);

    let error = match storage
        .create_standalone_connection_password_credential("  ".to_string(), "admin".to_string())
    {
        Ok(_) => panic!("blank label is rejected"),
        Err(error) => error,
    };
    assert_eq!(error, "credential label is required");
}

#[test]
fn merge_connection_password_credentials_relinks_and_removes_sources() {
    let storage =
        Storage::open(temp_db_path("connection-password-credential-merge")).expect("storage opens");
    let first = create_test_ssh_connection(&storage, "One", "one.internal", None);
    let second = create_test_ssh_connection(&storage, "Two", "two.internal", None);
    let third = create_test_ssh_connection(&storage, "Three", "three.internal", None);
    let target = storage
        .create_standalone_connection_password_credential(
            "Corp admin".to_string(),
            "admin".to_string(),
        )
        .expect("target credential is created");
    let source_a = storage
        .create_connection_password_credential_metadata(first.id.clone(), None)
        .expect("source A is created");
    let source_b = storage
        .create_connection_password_credential_metadata(second.id.clone(), None)
        .expect("source B is created");
    storage
        .assign_connection_password_credential(first.id.clone(), source_a.id.clone())
        .expect("first links");
    storage
        .assign_connection_password_credential(second.id.clone(), source_b.id.clone())
        .expect("second links");

    let relinked = storage
        .merge_connection_password_credentials(
            target.id.clone(),
            vec![source_a.id.clone(), source_b.id.clone()],
        )
        .expect("merge succeeds");
    assert_eq!(relinked, 2);
    for connection_id in [first.id.clone(), second.id.clone()] {
        let connection = storage
            .get_connection(&connection_id)
            .expect("connection loads");
        assert_eq!(
            connection.password_credential_id.as_deref(),
            Some(target.id.as_str())
        );
    }
    let listed = storage
        .list_connection_password_credentials()
        .expect("credentials list");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, target.id);
    assert_eq!(listed[0].usage_count, 2);

    let error = match storage
        .merge_connection_password_credentials(target.id.clone(), vec![target.id.clone()])
    {
        Ok(_) => panic!("self-merge is rejected"),
        Err(error) => error,
    };
    assert_eq!(error, "a credential cannot be merged into itself");

    let rdp_credential = storage
        .create_standalone_connection_password_credential(
            "RDP admin".to_string(),
            "admin".to_string(),
        )
        .expect("rdp credential is created");
    storage
        .with_connection(|database| {
            database
                .execute(
                    "UPDATE connection_password_credentials SET connection_type = 'rdp' WHERE id = ?1",
                    params![&rdp_credential.id],
                )
                .map(|_| ())
                .map_err(to_storage_error)
        })
        .expect("legacy origin metadata is changed to RDP");
    let relinked = storage
        .merge_connection_password_credentials(target.id.clone(), vec![rdp_credential.id.clone()])
        .expect("credentials created from different protocols can be merged");
    assert_eq!(relinked, 0);

    let third_credential = storage
        .create_connection_password_credential_metadata(third.id.clone(), None)
        .expect("third credential is created");
    let relinked = storage
        .merge_connection_password_credentials(target.id.clone(), vec![third_credential.id])
        .expect("merge with unused source succeeds");
    assert_eq!(relinked, 0);
}

#[test]
fn merge_connection_password_credentials_rolls_back_relinks_when_delete_fails() {
    let storage = Storage::open(temp_db_path(
        "connection-password-credential-merge-rollback",
    ))
    .expect("storage opens");
    let connection = create_test_ssh_connection(&storage, "One", "one.internal", None);
    let target = storage
        .create_standalone_connection_password_credential("Target".to_string(), "admin".to_string())
        .expect("target credential is created");
    let source = storage
        .create_connection_password_credential_metadata(connection.id.clone(), None)
        .expect("source credential is created");
    storage
        .assign_connection_password_credential(connection.id.clone(), source.id.clone())
        .expect("connection links to source");
    storage
        .with_connection(|database| {
            database
                .execute_batch(
                    "CREATE TRIGGER reject_credential_delete
                     BEFORE DELETE ON connection_password_credentials
                     BEGIN
                         SELECT RAISE(ABORT, 'credential delete rejected');
                     END;",
                )
                .map_err(to_storage_error)
        })
        .expect("failure trigger is installed");

    let error = storage
        .merge_connection_password_credentials(target.id.clone(), vec![source.id.clone()])
        .expect_err("delete failure aborts merge");
    assert!(error.contains("credential delete rejected"));
    let unchanged = storage
        .get_connection(&connection.id)
        .expect("connection still loads");
    assert_eq!(
        unchanged.password_credential_id.as_deref(),
        Some(source.id.as_str())
    );
    let credential_ids = storage
        .list_connection_password_credentials()
        .expect("credentials still load")
        .into_iter()
        .map(|credential| credential.id)
        .collect::<Vec<_>>();
    assert!(credential_ids.contains(&target.id));
    assert!(credential_ids.contains(&source.id));
}

#[test]
fn find_reusable_connection_password_credentials_matches_username_across_hosts() {
    let storage =
        Storage::open(temp_db_path("connection-password-credential-reuse")).expect("storage opens");
    let bastion = create_test_ssh_connection(&storage, "Bastion", "bastion.internal", None);
    let other = create_test_ssh_connection(&storage, "Other", "other.internal", None);
    let _different_user = storage
        .create_standalone_connection_password_credential(
            "Someone else".to_string(),
            "root".to_string(),
        )
        .expect("other-user credential is created");
    let same_user_other_host = storage
        .create_standalone_connection_password_credential(
            "Admin elsewhere".to_string(),
            "admin".to_string(),
        )
        .expect("same-user credential is created");
    let same_user_from_connection = storage
        .create_connection_password_credential_metadata(bastion.id.clone(), None)
        .expect("connection credential is created");

    let reusable = storage
        .find_reusable_connection_password_credentials(other.id.clone())
        .expect("reusable lookup");
    let ids: Vec<&str> = reusable.iter().map(|entry| entry.id.as_str()).collect();
    assert_eq!(ids.len(), 2);
    assert!(ids.contains(&same_user_other_host.id.as_str()));
    assert!(ids.contains(&same_user_from_connection.id.as_str()));

    let reusable = storage
        .find_reusable_connection_password_credentials(bastion.id.clone())
        .expect("reusable lookup ignores host");
    let ids: Vec<&str> = reusable.iter().map(|entry| entry.id.as_str()).collect();
    assert_eq!(ids.len(), 2);
    assert!(ids.contains(&same_user_other_host.id.as_str()));
    assert!(ids.contains(&same_user_from_connection.id.as_str()));
}

#[test]
fn url_credentials_reject_non_url_connections() {
    let storage = Storage::open(temp_db_path("url-credential-type")).expect("storage opens");
    let connection = create_test_ssh_connection(&storage, "Bastion", "bastion.internal", None);

    let error = match storage.upsert_url_credential(UpsertUrlCredentialRequest {
        connection_id: connection.id,
        username: "admin".to_string(),
        page_url: None,
        username_selector: None,
        password_selector: None,
        field_values: None,
    }) {
        Ok(_) => panic!("SSH connections cannot store URL credentials"),
        Err(error) => error,
    };
    assert_eq!(
        error,
        "URL credentials can only be stored for URL connections"
    );
}

#[test]
fn url_credentials_keep_multiple_page_steps_and_ignore_ephemeral_url_parts() {
    let storage = Storage::open(temp_db_path("url-credential-pages")).expect("storage opens");
    let created = storage
        .create_connection(CreateConnectionRequest {
            name: "Portal".to_string(),
            host: String::new(),
            user: String::new(),
            connection_type: "url".to_string(),
            folder_id: None,
            port: None,
            key_path: None,
            proxy_jump: None,
            ssh_socks_proxy: None,
            ssh_socks_proxy_username: None,
            ssh_socks_proxy_inherit_defaults: None,
            ssh_compression: None,
            ssh_old_protocols: None,
            auth_method: None,
            local_shell: None,
            local_startup_directory: None,
            local_startup_script: None,
            url: Some("https://portal.example".to_string()),
            data_partition: None,
            url_user_agent: None,
            url_proxy: None,
            url_proxy_inherit_defaults: None,
            use_tmux_sessions: None,
            use_psmux_sessions: None,
            serial_line: None,
            serial_speed: None,
            rdp_options: None,
            vnc_options: None,
            ftp_options: None,
            cloud_storage_options: None,
            file_view_open_external: false,
            ssh_port_forwardings: None,
            workspace_id: None,
        })
        .expect("URL connection is created");

    storage
        .upsert_url_credential(UpsertUrlCredentialRequest {
            connection_id: created.id.clone(),
            username: "alice".to_string(),
            page_url: Some("https://portal.example/login?state=one#fragment".to_string()),
            username_selector: Some("input[name=\"user\"]".to_string()),
            password_selector: None,
            field_values: Some("[{\"selector\":\"input[name=\\\"user\\\"]\",\"kind\":\"value\",\"value\":\"alice\"}]".to_string()),
        })
        .expect("username step is stored");
    storage
        .upsert_url_credential(UpsertUrlCredentialRequest {
            connection_id: created.id.clone(),
            username: "password-step".to_string(),
            page_url: Some("https://portal.example/password?nonce=two".to_string()),
            username_selector: None,
            password_selector: Some("input[type=\"password\"]".to_string()),
            field_values: None,
        })
        .expect("password step is stored");
    storage
        .upsert_url_credential(UpsertUrlCredentialRequest {
            connection_id: created.id.clone(),
            username: "alice-updated".to_string(),
            page_url: Some("https://portal.example/login?state=three".to_string()),
            username_selector: Some("input[name=\"username\"]".to_string()),
            password_selector: None,
            field_values: None,
        })
        .expect("same page key updates the username step");

    let credentials = storage.list_url_credentials().expect("credentials list");
    let portal_credentials: Vec<_> = credentials
        .iter()
        .filter(|credential| credential.connection_id == created.id)
        .collect();
    assert_eq!(portal_credentials.len(), 2);

    let username_step = storage
        .url_credential_fill(&created.id, Some("https://portal.example/login?state=four"))
        .expect("username step lookup succeeds")
        .expect("username step exists");
    let password_step = storage
        .url_credential_fill(
            &created.id,
            Some("https://portal.example/password?nonce=five#ignored"),
        )
        .expect("password step lookup succeeds")
        .expect("password step exists");

    assert_eq!(username_step.username, "alice-updated");
    assert_eq!(
        username_step.username_selector.as_deref(),
        Some("input[name=\"username\"]")
    );
    assert_eq!(password_step.username, "password-step");
    assert_ne!(username_step.secret_owner_id, password_step.secret_owner_id);
    assert!(username_step.secret_owner_id.len() <= 128);
    assert!(
        storage
            .url_credential_fill(&created.id, Some("https://portal.example/unknown"))
            .expect("unknown lookup succeeds")
            .is_none()
    );
}

#[test]
fn rename_connection_updates_durable_connection_name() {
    let storage = Storage::open(temp_db_path("rename")).expect("storage opens");
    let staging = storage
        .create_connection_folder(CreateConnectionFolderRequest {
            name: "Staging".to_string(),
            parent_folder_id: None,
            workspace_id: None,
            icon_data_url: None,
        })
        .expect("staging folder is created");
    let connection = create_test_ssh_connection(
        &storage,
        "API Stage",
        "api-stage.internal",
        Some(staging.id.clone()),
    );

    let renamed = storage
        .rename_connection(RenameConnectionRequest {
            id: connection.id.clone(),
            name: "API Stage Blue".to_string(),
        })
        .expect("connection is renamed");

    assert_eq!(renamed.id, connection.id);
    assert_eq!(renamed.name, "API Stage Blue");

    let tree = storage
        .list_connection_tree()
        .expect("connection tree loads");
    let staging = find_folder(&tree.folders, &staging.id).expect("staging folder exists");

    assert_eq!(staging.connections[0].name, "API Stage Blue");
}

#[test]
fn update_connection_edits_fields_and_moves_folder() {
    let storage = Storage::open(temp_db_path("update")).expect("storage opens");
    let staging = storage
        .create_connection_folder(CreateConnectionFolderRequest {
            name: "Staging".to_string(),
            parent_folder_id: None,
            workspace_id: None,
            icon_data_url: None,
        })
        .expect("staging folder is created");
    let production = storage
        .create_connection_folder(CreateConnectionFolderRequest {
            name: "Production".to_string(),
            parent_folder_id: None,
            workspace_id: None,
            icon_data_url: None,
        })
        .expect("production folder is created");
    let connection = create_test_ssh_connection(
        &storage,
        "API Stage",
        "api-stage.internal",
        Some(staging.id.clone()),
    );

    let updated = storage
        .update_connection(UpdateConnectionRequest {
            id: connection.id.clone(),
            name: "API Production".to_string(),
            host: "api-prod.internal".to_string(),
            user: "deploy".to_string(),
            connection_type: "ssh".to_string(),
            folder_id: Some(production.id.clone()),
            port: Some(2222),
            key_path: Some("C:\\Users\\example\\.ssh\\prod".to_string()),
            proxy_jump: Some("jump.internal".to_string()),
            ssh_socks_proxy: None,
            ssh_socks_proxy_username: None,
            ssh_socks_proxy_inherit_defaults: None,
            ssh_compression: None,
            ssh_old_protocols: None,
            auth_method: Some("keyFile".to_string()),
            local_shell: None,
            local_startup_directory: None,
            local_startup_script: None,
            url: None,
            data_partition: None,
            url_user_agent: None,
            url_proxy: None,
            url_proxy_inherit_defaults: None,
            use_tmux_sessions: Some(false),
            use_psmux_sessions: None,
            serial_line: None,
            serial_speed: None,
            rdp_options: None,
            vnc_options: None,
            ftp_options: None,
            cloud_storage_options: None,
            file_view_open_external: false,
            ssh_port_forwardings: None,
        })
        .expect("connection is updated");

    assert_eq!(updated.id, connection.id);
    assert_eq!(updated.name, "API Production");
    assert_eq!(updated.host, "api-prod.internal");
    assert_eq!(updated.user, "deploy");
    assert_eq!(updated.port, Some(2222));
    assert_eq!(
        updated.key_path.as_deref(),
        Some("C:\\Users\\example\\.ssh\\prod")
    );
    assert_eq!(updated.proxy_jump.as_deref(), Some("jump.internal"));
    assert_eq!(updated.auth_method, "keyFile");
    assert!(!updated.use_tmux_sessions);
    assert!(updated.tmux_connection_id.is_none());

    let tree = storage
        .list_connection_tree()
        .expect("connection tree loads");
    let staging = find_folder(&tree.folders, &staging.id).expect("staging folder exists");
    let production = find_folder(&tree.folders, &production.id).expect("production folder exists");

    assert!(staging.connections.is_empty());
    assert_eq!(production.connections[0].id, connection.id);
    assert_eq!(production.connections[0].name, "API Production");
}

#[test]
fn update_connection_preserves_existing_tmux_preference_when_omitted() {
    let storage = Storage::open(temp_db_path("update_preserve_tmux")).expect("storage opens");
    let connection = create_test_ssh_connection(&storage, "API Stage", "api-stage.internal", None);
    let disabled = storage
        .update_connection(UpdateConnectionRequest {
            id: connection.id.clone(),
            name: connection.name.clone(),
            host: connection.host.clone(),
            user: connection.user.clone(),
            connection_type: "ssh".to_string(),
            folder_id: None,
            port: connection.port,
            key_path: connection.key_path.clone(),
            proxy_jump: connection.proxy_jump.clone(),
            ssh_socks_proxy: connection.ssh_socks_proxy.clone(),
            ssh_socks_proxy_username: connection.ssh_socks_proxy_username.clone(),
            ssh_socks_proxy_inherit_defaults: Some(connection.ssh_socks_proxy_inherit_defaults),
            ssh_compression: None,
            ssh_old_protocols: None,
            auth_method: Some(connection.auth_method.clone()),
            local_shell: None,
            local_startup_directory: None,
            local_startup_script: None,
            url: None,
            data_partition: None,
            url_user_agent: None,
            url_proxy: None,
            url_proxy_inherit_defaults: None,
            use_tmux_sessions: Some(false),
            use_psmux_sessions: None,
            serial_line: None,
            serial_speed: None,
            rdp_options: None,
            vnc_options: None,
            ftp_options: None,
            cloud_storage_options: None,
            file_view_open_external: false,
            ssh_port_forwardings: None,
        })
        .expect("tmux preference is disabled");

    let updated = storage
        .update_connection(UpdateConnectionRequest {
            id: disabled.id.clone(),
            name: "API Stage Renamed".to_string(),
            host: disabled.host.clone(),
            user: disabled.user.clone(),
            connection_type: "ssh".to_string(),
            folder_id: None,
            port: disabled.port,
            key_path: disabled.key_path.clone(),
            proxy_jump: disabled.proxy_jump.clone(),
            ssh_socks_proxy: disabled.ssh_socks_proxy.clone(),
            ssh_socks_proxy_username: disabled.ssh_socks_proxy_username.clone(),
            ssh_socks_proxy_inherit_defaults: Some(disabled.ssh_socks_proxy_inherit_defaults),
            ssh_compression: None,
            ssh_old_protocols: None,
            auth_method: Some(disabled.auth_method.clone()),
            local_shell: None,
            local_startup_directory: None,
            local_startup_script: None,
            url: None,
            data_partition: None,
            url_user_agent: None,
            url_proxy: None,
            url_proxy_inherit_defaults: None,
            use_tmux_sessions: None,
            use_psmux_sessions: None,
            serial_line: None,
            serial_speed: None,
            rdp_options: None,
            vnc_options: None,
            ftp_options: None,
            cloud_storage_options: None,
            file_view_open_external: false,
            ssh_port_forwardings: None,
        })
        .expect("connection is updated without tmux preference");

    assert_eq!(updated.name, "API Stage Renamed");
    assert!(!updated.use_tmux_sessions);
    assert!(updated.tmux_connection_id.is_none());
}

#[test]
fn delete_connection_removes_connection_and_tags() {
    let storage = Storage::open(temp_db_path("delete")).expect("storage opens");
    let production = storage
        .create_connection_folder(CreateConnectionFolderRequest {
            name: "Production".to_string(),
            parent_folder_id: None,
            workspace_id: None,
            icon_data_url: None,
        })
        .expect("production folder is created");
    let connection = create_test_ssh_connection(
        &storage,
        "Bastion East",
        "bastion-east.internal",
        Some(production.id.clone()),
    );

    storage
        .delete_connection(connection.id)
        .expect("connection is deleted");

    let tree = storage
        .list_connection_tree()
        .expect("connection tree loads");
    let production = find_folder(&tree.folders, &production.id).expect("production folder exists");

    assert!(production.connections.is_empty());
}

#[test]
fn duplicate_connection_copies_non_secret_connection_data() {
    let storage = Storage::open(temp_db_path("duplicate")).expect("storage opens");
    let production = storage
        .create_connection_folder(CreateConnectionFolderRequest {
            name: "Production".to_string(),
            parent_folder_id: None,
            workspace_id: None,
            icon_data_url: None,
        })
        .expect("production folder is created");
    let connection = create_test_ssh_connection(
        &storage,
        "Bastion East",
        "bastion-east.internal",
        Some(production.id.clone()),
    );

    let duplicated = storage
        .duplicate_connection(DuplicateConnectionRequest {
            id: connection.id.clone(),
            name: Some("Bastion East Copy".to_string()),
        })
        .expect("connection is duplicated");

    assert_ne!(duplicated.id, connection.id);
    assert_eq!(duplicated.name, "Bastion East Copy");
    assert_eq!(duplicated.host, "bastion-east.internal");
    assert_eq!(duplicated.user, "admin");
    assert_eq!(duplicated.tags, Vec::<String>::new());
    assert_eq!(duplicated.status, "idle");

    let tree = storage
        .list_connection_tree()
        .expect("connection tree loads");
    let production = find_folder(&tree.folders, &production.id).expect("production folder exists");

    assert_eq!(production.connections.len(), 2);
    assert_eq!(production.connections[1].id, duplicated.id);
}

#[test]
fn ssh_port_forwardings_persist_update_and_duplicate() {
    let storage = Storage::open(temp_db_path("ssh-forwardings")).expect("storage opens");
    let connection = create_test_ssh_connection(&storage, "Bastion", "bastion.internal", None);
    let forwardings = vec![
        SshPortForwarding {
            id: "forward-local-web".to_string(),
            mode: "L".to_string(),
            enabled: true,
            bind: "127.0.0.1".to_string(),
            listen_port: 8080,
            dest_host: Some("localhost".to_string()),
            dest_port: Some(3000),
        },
        SshPortForwarding {
            id: "forward-socks".to_string(),
            mode: "D".to_string(),
            enabled: false,
            bind: "127.0.0.1".to_string(),
            listen_port: 1080,
            dest_host: Some("ignored.example".to_string()),
            dest_port: Some(9999),
        },
    ];

    let updated = storage
        .update_connection_ssh_port_forwardings(connection.id.clone(), Some(forwardings.clone()))
        .expect("forwardings update succeeds")
        .expect("connection changes");
    let stored = updated
        .ssh_port_forwardings
        .as_ref()
        .expect("forwardings are persisted");
    assert_eq!(stored.len(), 2);
    assert!(stored[0] == forwardings[0]);
    assert_eq!(stored[1].mode, "D");
    assert!(stored[1].dest_host.is_none());
    assert!(stored[1].dest_port.is_none());

    let duplicated = storage
        .duplicate_connection(DuplicateConnectionRequest {
            id: connection.id.clone(),
            name: Some("Bastion Copy".to_string()),
        })
        .expect("connection is duplicated");
    assert!(duplicated.ssh_port_forwardings == updated.ssh_port_forwardings);

    let cleared = storage
        .update_connection_ssh_port_forwardings(connection.id.clone(), None)
        .expect("forwardings clear succeeds")
        .expect("connection changes");
    assert!(cleared.ssh_port_forwardings.is_none());
}

#[test]
fn create_rename_and_delete_connection_folder() {
    let storage = Storage::open(temp_db_path("folder-crud")).expect("storage opens");

    let created = storage
        .create_connection_folder(CreateConnectionFolderRequest {
            name: "Customer A".to_string(),
            parent_folder_id: None,
            workspace_id: None,
            icon_data_url: Some("material:folder-server".to_string()),
        })
        .expect("folder is created");
    assert_eq!(created.name, "Customer A");
    assert_eq!(
        created.icon_data_url.as_deref(),
        Some("material:folder-server")
    );
    assert!(created.connections.is_empty());

    let renamed = storage
        .rename_connection_folder(RenameConnectionFolderRequest {
            id: created.id.clone(),
            name: "Customer A Production".to_string(),
            icon_data_url: None,
        })
        .expect("folder is renamed");
    assert_eq!(renamed.name, "Customer A Production");
    assert_eq!(
        renamed.icon_data_url.as_deref(),
        Some("material:folder-server")
    );

    let icon_changed = storage
        .rename_connection_folder(RenameConnectionFolderRequest {
            id: created.id.clone(),
            name: "Customer A Production".to_string(),
            icon_data_url: Some(Some("material:folder-open".to_string())),
        })
        .expect("folder icon is changed");
    assert_eq!(
        icon_changed.icon_data_url.as_deref(),
        Some("material:folder-open")
    );

    let reicon_changed = storage
        .update_connection_folder_icon_data_url(
            created.id.clone(),
            Some("reicon:Server".to_string()),
        )
        .expect("folder reicon ref is changed");
    assert_eq!(
        reicon_changed.icon_data_url.as_deref(),
        Some("reicon:Server")
    );

    storage
        .delete_connection_folder(created.id.clone())
        .expect("folder is deleted");

    let tree = storage
        .list_connection_tree()
        .expect("connection tree loads");
    assert!(find_folder(&tree.folders, &created.id).is_none());
}

#[test]
fn folders_can_contain_subfolders() {
    let storage = Storage::open(temp_db_path("folder-nesting")).expect("storage opens");
    let parent = storage
        .create_connection_folder(CreateConnectionFolderRequest {
            name: "Customer A".to_string(),
            parent_folder_id: None,
            workspace_id: None,
            icon_data_url: None,
        })
        .expect("parent folder is created");
    let child = storage
        .create_connection_folder(CreateConnectionFolderRequest {
            name: "Production".to_string(),
            parent_folder_id: Some(parent.id.clone()),
            workspace_id: None,
            icon_data_url: None,
        })
        .expect("child folder is created");
    storage
        .update_connection_folder_icon_data_url(child.id.clone(), Some("reicon:Server".to_string()))
        .expect("child folder reicon ref is updated");

    let tree = storage
        .list_connection_tree()
        .expect("connection tree loads");
    let parent = find_folder(&tree.folders, &parent.id).expect("parent folder exists");

    assert_eq!(parent.folders[0].id, child.id);
    assert_eq!(parent.folders[0].name, "Production");
    assert_eq!(
        parent.folders[0].icon_data_url.as_deref(),
        Some("reicon:Server")
    );
}

#[test]
fn deleting_folder_removes_connections_in_that_folder() {
    let storage = Storage::open(temp_db_path("folder-delete-cascade")).expect("storage opens");
    let folder = storage
        .create_connection_folder(CreateConnectionFolderRequest {
            name: "Ephemeral".to_string(),
            parent_folder_id: None,
            workspace_id: None,
            icon_data_url: None,
        })
        .expect("folder is created");

    storage
        .create_connection(CreateConnectionRequest {
            name: "Throwaway SSH".to_string(),
            host: "throwaway.internal".to_string(),
            user: "admin".to_string(),
            connection_type: "ssh".to_string(),
            folder_id: Some(folder.id.clone()),
            port: None,
            key_path: None,
            proxy_jump: None,
            ssh_socks_proxy: None,
            ssh_socks_proxy_username: None,
            ssh_socks_proxy_inherit_defaults: None,
            ssh_compression: None,
            ssh_old_protocols: None,
            auth_method: Some("agent".to_string()),
            local_shell: None,
            local_startup_directory: None,
            local_startup_script: None,
            url: None,
            data_partition: None,
            url_user_agent: None,
            url_proxy: None,
            url_proxy_inherit_defaults: None,
            use_tmux_sessions: None,
            use_psmux_sessions: None,
            serial_line: None,
            serial_speed: None,
            rdp_options: None,
            vnc_options: None,
            ftp_options: None,
            cloud_storage_options: None,
            file_view_open_external: false,
            ssh_port_forwardings: None,
            workspace_id: None,
        })
        .expect("connection is created in folder");

    storage
        .delete_connection_folder(folder.id)
        .expect("folder is deleted");

    let tree = storage
        .list_connection_tree()
        .expect("connection tree loads");
    assert!(!all_connections(&tree).any(|connection| connection.host == "throwaway.internal"));
}

#[test]
fn move_connection_folder_updates_durable_root_folder_order() {
    let storage = Storage::open(temp_db_path("folder-move")).expect("storage opens");
    let production = storage
        .create_connection_folder(CreateConnectionFolderRequest {
            name: "Production".to_string(),
            parent_folder_id: None,
            workspace_id: None,
            icon_data_url: None,
        })
        .expect("production folder is created");
    let staging = storage
        .create_connection_folder(CreateConnectionFolderRequest {
            name: "Staging".to_string(),
            parent_folder_id: None,
            workspace_id: None,
            icon_data_url: None,
        })
        .expect("staging folder is created");

    let tree = storage
        .move_connection_folder(MoveConnectionFolderRequest {
            id: staging.id.clone(),
            parent_folder_id: None,
            target_index: 0,
        })
        .expect("folder is moved");

    assert_eq!(tree.folders[0].id, staging.id);
    assert_eq!(tree.folders[1].id, production.id);

    let reloaded = storage
        .list_connection_tree()
        .expect("connection tree reloads");
    assert_eq!(reloaded.folders[0].id, staging.id);
}

#[test]
fn move_connection_reorders_within_target_folder() {
    let storage = Storage::open(temp_db_path("connection-move")).expect("storage opens");
    let production = storage
        .create_connection_folder(CreateConnectionFolderRequest {
            name: "Production".to_string(),
            parent_folder_id: None,
            workspace_id: None,
            icon_data_url: None,
        })
        .expect("production folder is created");
    let staging = storage
        .create_connection_folder(CreateConnectionFolderRequest {
            name: "Staging".to_string(),
            parent_folder_id: None,
            workspace_id: None,
            icon_data_url: None,
        })
        .expect("staging folder is created");
    create_test_ssh_connection(
        &storage,
        "Bastion East",
        "bastion-east.internal",
        Some(production.id.clone()),
    );
    let api_stage = create_test_ssh_connection(
        &storage,
        "API Stage",
        "api-stage.internal",
        Some(staging.id.clone()),
    );

    let tree = storage
        .move_connection(MoveConnectionRequest {
            id: api_stage.id.clone(),
            folder_id: Some(production.id.clone()),
            target_index: 1,
        })
        .expect("connection is moved");

    let production = find_folder(&tree.folders, &production.id).expect("production folder exists");
    assert_eq!(production.connections[1].id, api_stage.id);
    assert_eq!(production.connections.len(), 2);

    let staging = find_folder(&tree.folders, &staging.id).expect("staging folder exists");
    assert!(staging.connections.is_empty());
}

#[test]
fn move_connection_before_later_connection_in_root() {
    let storage =
        Storage::open(temp_db_path("connection-move-same-folder")).expect("storage opens");
    let powershell = create_test_local_connection(&storage, "PowerShell", "powershell.exe");
    let wsl = create_test_local_connection(&storage, "WSL", "wsl.exe");

    let tree = storage
        .move_connection(MoveConnectionRequest {
            id: wsl.id.clone(),
            folder_id: None,
            target_index: 0,
        })
        .expect("connection order is normalized");

    assert_eq!(tree.connections[0].id, wsl.id);
    assert_eq!(tree.connections[1].id, powershell.id);
}

#[test]
fn general_settings_round_trip_through_settings_table() {
    let storage = Storage::open(temp_db_path("general-settings")).expect("storage opens");

    let defaults = storage
        .general_settings()
        .expect("default general settings load");
    assert!(defaults.auto_backup_enabled);
    assert!(defaults.auto_update_checks_enabled);
    assert!(defaults.show_connected_connections_in_rail);
    assert!(defaults.show_workspace_on_rail);
    assert!(defaults.show_dashboard_on_rail);
    assert!(!defaults.show_all_connections_in_tree);
    assert!(!defaults.hide_top_tab_buttons);
    assert!(defaults.submit_ai_attachments_directly);
    assert!(!defaults.separate_split_terminal_backgrounds);
    assert!(defaults.show_installer_on_rail);
    assert!(defaults.show_it_ops);
    assert!(defaults.show_screenshots_on_rail);
    assert!(defaults.show_system_cleaner_on_rail);
    assert!(defaults.show_dont_sleep_on_rail);
    assert_eq!(
        defaults.activity_rail_order,
        [
            "workspace",
            "dashboard",
            "installer",
            "screenshots",
            "systemCleaner",
            "itops",
            "dontSleep"
        ]
    );
    assert_eq!(defaults.installer_check_interval_seconds, 86_400);
    assert_eq!(defaults.network_map_animations, "onHover");
    assert!(defaults.pinned_connection_ids.is_empty());
    assert!(defaults.startup_connection_ids.is_empty());
    assert!(defaults.allow_clipboard_read);
    assert!(!defaults.auto_start_with_windows);
    assert!(!defaults.minimize_to_tray);
    assert!(!defaults.dont_sleep_enabled);
    assert!(defaults.dont_sleep_foreground_only);
    assert!(defaults.use_directx_screen_capture);
    assert!(defaults.status_bar_enabled);
    assert!(defaults.status_bar_monitor_enabled);
    assert_eq!(defaults.status_bar_monitor_interval_seconds, 5);
    assert!(!defaults.advanced_debugging_enabled);
    assert!(!defaults.rdp_webview_stability);
    assert!(defaults.auto_backup_folder.is_none());
    assert!(defaults.last_backup_at.is_none());

    let updated = storage
        .update_general_settings(GeneralSettings {
            auto_backup_enabled: false,
            auto_backup_folder: None,
            auto_update_checks_enabled: false,
            show_connected_connections_in_rail: true,
            show_workspace_on_rail: false,
            show_dashboard_on_rail: false,
            show_all_connections_in_tree: true,
            hide_top_tab_buttons: true,
            double_click_opens_connection: true,
            submit_ai_attachments_directly: false,
            separate_split_terminal_backgrounds: true,
            show_installer_on_rail: false,
            show_it_ops: false,
            show_screenshots_on_rail: false,
            show_system_cleaner_on_rail: false,
            show_dont_sleep_on_rail: false,
            activity_rail_order: vec![
                "dontSleep".to_string(),
                "workspace".to_string(),
                "dashboard".to_string(),
                "installer".to_string(),
                "screenshots".to_string(),
                "itops".to_string(),
            ],
            installer_check_interval_seconds: 604_800,
            installer_default_provider: "chocolatey".to_string(),
            network_map_animations: "always".to_string(),
            pinned_connection_ids: vec![
                " connection-a ".to_string(),
                "connection-a".to_string(),
                "".to_string(),
                "connection-b".to_string(),
            ],
            startup_connection_ids: vec![
                "connection-wsl".to_string(),
                " connection-wsl ".to_string(),
                "".to_string(),
            ],
            allow_clipboard_read: false,
            auto_start_with_windows: true,
            minimize_to_tray: true,
            dont_sleep_enabled: true,
            dont_sleep_foreground_only: false,
            use_directx_screen_capture: false,
            status_bar_enabled: false,
            status_bar_monitor_enabled: false,
            status_bar_monitor_interval_seconds: 30,
            advanced_debugging_enabled: true,
            rdp_webview_stability: true,
            workspace_shortcuts: std::collections::BTreeMap::new(),
            proxy_mode: "system".to_string(),
            proxy_url: None,
            last_backup_at: None,
        })
        .expect("general settings update");
    assert!(!updated.auto_backup_enabled);
    assert!(!updated.auto_update_checks_enabled);
    assert!(updated.show_connected_connections_in_rail);
    assert!(!updated.show_workspace_on_rail);
    assert!(!updated.show_dashboard_on_rail);
    assert!(updated.show_all_connections_in_tree);
    assert!(updated.hide_top_tab_buttons);
    assert!(updated.double_click_opens_connection);
    assert!(!updated.submit_ai_attachments_directly);
    assert!(updated.separate_split_terminal_backgrounds);
    assert!(!updated.show_installer_on_rail);
    assert!(!updated.show_it_ops);
    assert!(!updated.show_dont_sleep_on_rail);
    assert_eq!(updated.activity_rail_order[0], "dontSleep");
    assert_eq!(updated.installer_check_interval_seconds, 604_800);
    assert_eq!(updated.installer_default_provider, "chocolatey");
    assert_eq!(updated.network_map_animations, "always");
    assert_eq!(
        updated.pinned_connection_ids,
        vec!["connection-a".to_string(), "connection-b".to_string()]
    );
    assert_eq!(
        updated.startup_connection_ids,
        vec!["connection-wsl".to_string()]
    );
    assert!(!updated.allow_clipboard_read);
    assert!(updated.auto_start_with_windows);
    assert!(updated.minimize_to_tray);
    assert!(updated.dont_sleep_enabled);
    assert!(!updated.dont_sleep_foreground_only);
    assert!(!updated.use_directx_screen_capture);
    assert!(!updated.status_bar_enabled);
    assert!(!updated.status_bar_monitor_enabled);
    assert_eq!(updated.status_bar_monitor_interval_seconds, 30);
    assert!(updated.advanced_debugging_enabled);
    assert!(updated.rdp_webview_stability);

    let reloaded = storage.general_settings().expect("general settings reload");
    assert!(!reloaded.auto_backup_enabled);
    assert!(!reloaded.auto_update_checks_enabled);
    assert!(reloaded.show_connected_connections_in_rail);
    assert!(reloaded.show_all_connections_in_tree);
    assert_eq!(
        reloaded.pinned_connection_ids,
        vec!["connection-a".to_string(), "connection-b".to_string()]
    );
    assert_eq!(
        reloaded.startup_connection_ids,
        vec!["connection-wsl".to_string()]
    );
    assert!(!reloaded.allow_clipboard_read);
    assert!(reloaded.auto_start_with_windows);
    assert!(reloaded.minimize_to_tray);
    assert!(reloaded.dont_sleep_enabled);
    assert!(!reloaded.dont_sleep_foreground_only);
    assert!(!reloaded.use_directx_screen_capture);
    assert!(!reloaded.status_bar_enabled);
    assert!(!reloaded.status_bar_monitor_enabled);
    assert_eq!(reloaded.status_bar_monitor_interval_seconds, 30);
    assert_eq!(reloaded.network_map_animations, "always");
    assert!(reloaded.advanced_debugging_enabled);
    assert!(reloaded.rdp_webview_stability);
    assert!(reloaded.last_backup_at.is_none());
}

#[test]
fn it_ops_visibility_revealed_for_upgrading_installs() {
    let db_path = temp_db_path("itops-reveal-migration");
    // Simulate a pre-release install: persist the former dev-era hidden value,
    // then roll the schema version back to before the reveal migration.
    {
        let storage = Storage::open(db_path.clone()).expect("storage opens");
        let mut settings = storage.general_settings().expect("load defaults");
        settings.show_it_ops = false;
        storage
            .update_general_settings(settings)
            .expect("persist hidden IT Ops");
    }
    {
        let connection = rusqlite::Connection::open(&db_path).expect("raw open");
        connection
            .execute_batch("PRAGMA user_version = 46;")
            .expect("downgrade schema version");
    }

    // Reopening runs initialize_schema, whose v47 migration flips the flag on.
    let storage = Storage::open(db_path).expect("storage reopens");
    let migrated = storage.general_settings().expect("load migrated settings");
    assert!(migrated.show_it_ops);
}

#[test]
fn credential_settings_round_trip_and_platform_defaults() {
    let storage = Storage::open(temp_db_path("credential-settings")).expect("storage opens");

    let defaults = storage
        .credential_settings()
        .expect("default credential settings load");
    if cfg!(target_os = "linux") {
        assert_eq!(defaults.secret_store, "file");
    } else {
        assert_eq!(defaults.secret_store, "os");
    }

    let file_settings = storage
        .update_credential_settings(CredentialSettings {
            secret_store: " file ".to_string(),
        })
        .expect("credential settings update");
    assert_eq!(file_settings.secret_store, "file");

    let invalid_settings = storage
        .update_credential_settings(CredentialSettings {
            secret_store: "external".to_string(),
        })
        .expect("invalid credential settings normalize");
    assert_eq!(invalid_settings.secret_store, default_secret_store());

    let reloaded = storage
        .credential_settings()
        .expect("credential settings reload");
    assert_eq!(reloaded.secret_store, default_secret_store());
}

#[test]
fn app_launcher_settings_round_trip_and_validation() {
    let storage = Storage::open(temp_db_path("app-launcher-settings")).expect("storage opens");

    let defaults = storage
        .app_launcher_settings()
        .expect("default app launcher settings load");
    assert!(defaults.entries.is_empty());

    let updated = storage
        .update_app_launcher_settings(AppLauncherSettings {
            entries: vec![
                AppLauncherEntry {
                    id: " app-a ".to_string(),
                    name: " Windows Terminal ".to_string(),
                    path: " C:\\Program Files\\WindowsApps\\wt.exe ".to_string(),
                    arguments: Some(" -p PowerShell ".to_string()),
                    working_directory: Some(" C:\\Users ".to_string()),
                    icon_data_url: Some(" data:image/png;base64,abc ".to_string()),
                    rail_pinned: true,
                    created_at: "2026-05-11T00:00:00Z".to_string(),
                    updated_at: "2026-05-11T00:00:00Z".to_string(),
                },
                AppLauncherEntry {
                    id: "app-a".to_string(),
                    name: "Duplicate".to_string(),
                    path: "C:\\Duplicate.exe".to_string(),
                    arguments: None,
                    working_directory: None,
                    icon_data_url: None,
                    rail_pinned: false,
                    created_at: "2026-05-11T00:00:00Z".to_string(),
                    updated_at: "2026-05-11T00:00:00Z".to_string(),
                },
                AppLauncherEntry {
                    id: "app-b".to_string(),
                    name: "  ".to_string(),
                    path: " C:\\Tools\\tool.exe ".to_string(),
                    arguments: Some("".to_string()),
                    working_directory: Some("".to_string()),
                    icon_data_url: Some("".to_string()),
                    rail_pinned: false,
                    created_at: "2026-05-11T00:00:00Z".to_string(),
                    updated_at: "2026-05-11T00:00:00Z".to_string(),
                },
                AppLauncherEntry {
                    id: "".to_string(),
                    name: "Missing id".to_string(),
                    path: "C:\\Missing.exe".to_string(),
                    arguments: None,
                    working_directory: None,
                    icon_data_url: None,
                    rail_pinned: false,
                    created_at: "2026-05-11T00:00:00Z".to_string(),
                    updated_at: "2026-05-11T00:00:00Z".to_string(),
                },
            ],
            view_mode: "details".to_string(),
            list_sort: AppLauncherSortState {
                field: "type".to_string(),
                direction: "desc".to_string(),
            },
            details_sort: AppLauncherSortState {
                field: "modified".to_string(),
                direction: "desc".to_string(),
            },
        })
        .expect("app launcher settings update");

    assert_eq!(updated.entries.len(), 2);
    assert_eq!(updated.entries[0].id, "app-a");
    assert_eq!(updated.entries[0].name, "Windows Terminal");
    assert_eq!(
        updated.entries[0].path,
        "C:\\Program Files\\WindowsApps\\wt.exe"
    );
    assert_eq!(
        updated.entries[0].arguments.as_deref(),
        Some("-p PowerShell")
    );
    assert_eq!(
        updated.entries[0].working_directory.as_deref(),
        Some("C:\\Users")
    );
    assert_eq!(
        updated.entries[0].icon_data_url.as_deref(),
        Some("data:image/png;base64,abc")
    );
    assert!(updated.entries[0].rail_pinned);
    assert_eq!(updated.entries[1].name, "tool");
    assert_eq!(updated.entries[1].path, "C:\\Tools\\tool.exe");
    assert!(updated.entries[1].arguments.is_none());
    assert!(updated.entries[1].working_directory.is_none());
    assert!(updated.entries[1].icon_data_url.is_none());
    assert_eq!(updated.view_mode, "details");
    assert_eq!(updated.list_sort.field, "type");
    assert_eq!(updated.list_sort.direction, "desc");
    assert_eq!(updated.details_sort.field, "modified");
    assert_eq!(updated.details_sort.direction, "desc");

    let reloaded = storage
        .app_launcher_settings()
        .expect("app launcher settings reload");
    assert_eq!(reloaded.entries.len(), 2);
    assert_eq!(reloaded.entries[0].id, "app-a");
    assert_eq!(reloaded.entries[1].id, "app-b");
}

#[test]
fn dashboard_settings_round_trip_through_settings_table() {
    let storage = Storage::open(temp_db_path("dashboard-settings")).expect("storage opens");

    let defaults = storage
        .dashboard_settings()
        .expect("default dashboard settings load");
    assert!(defaults.confirm_remove);
    assert_eq!(defaults.default_landing_view, "lastActive");
    assert_eq!(defaults.max_active_script_widgets, 8);
    assert!(defaults.allow_widget_network_tools);
    assert!(!defaults.use_random_dynamic_background);
    assert_eq!(defaults.widget_layout_enforcement, "strict");

    let updated = storage
        .update_dashboard_settings(DashboardSettings {
            confirm_remove: false,
            default_landing_view: " view-default ".to_string(),
            max_active_script_widgets: 20,
            allow_widget_network_tools: false,
            use_random_dynamic_background: true,
            widget_layout_enforcement: "low".to_string(),
        })
        .expect("dashboard settings update");
    assert!(!updated.confirm_remove);
    assert_eq!(updated.default_landing_view, "view-default");
    assert_eq!(updated.max_active_script_widgets, 20);
    assert!(updated.allow_widget_network_tools);
    assert!(updated.use_random_dynamic_background);
    assert_eq!(updated.widget_layout_enforcement, "low");

    let reloaded = storage
        .dashboard_settings()
        .expect("dashboard settings reload");
    assert!(!reloaded.confirm_remove);
    assert_eq!(reloaded.default_landing_view, "view-default");
    assert_eq!(reloaded.max_active_script_widgets, 20);
    assert!(reloaded.allow_widget_network_tools);
    assert!(reloaded.use_random_dynamic_background);
    assert_eq!(reloaded.widget_layout_enforcement, "low");

    // Unknown enforcement levels normalize back to the strict default.
    let normalized = storage
        .update_dashboard_settings(DashboardSettings {
            confirm_remove: true,
            default_landing_view: "lastActive".to_string(),
            max_active_script_widgets: 8,
            allow_widget_network_tools: true,
            use_random_dynamic_background: false,
            widget_layout_enforcement: "bogus".to_string(),
        })
        .expect("dashboard settings update normalizes enforcement");
    assert_eq!(normalized.widget_layout_enforcement, "strict");

    // Out-of-range values are rejected at the storage boundary.
    let too_low = storage.update_dashboard_settings(DashboardSettings {
        confirm_remove: true,
        default_landing_view: "lastActive".to_string(),
        max_active_script_widgets: 0,
        allow_widget_network_tools: true,
        use_random_dynamic_background: false,
        widget_layout_enforcement: "strict".to_string(),
    });
    assert!(too_low.is_err(), "0 must be rejected");
    let too_high = storage.update_dashboard_settings(DashboardSettings {
        confirm_remove: true,
        default_landing_view: "lastActive".to_string(),
        max_active_script_widgets: 101,
        allow_widget_network_tools: true,
        use_random_dynamic_background: false,
        widget_layout_enforcement: "strict".to_string(),
    });
    assert!(too_high.is_err(), "101 must be rejected");
}

#[test]
fn database_backup_import_restores_app_launcher_settings() {
    let db_path = temp_db_path("database-export-import-app-launcher");
    let storage = Storage::open(db_path).expect("storage opens");
    storage
        .update_app_launcher_settings(AppLauncherSettings {
            entries: vec![AppLauncherEntry {
                id: "launcher-entry".to_string(),
                name: "Portable Tool".to_string(),
                path: "Z:\\missing\\tool.exe".to_string(),
                arguments: None,
                working_directory: None,
                icon_data_url: None,
                rail_pinned: true,
                created_at: "2026-05-11T00:00:00Z".to_string(),
                updated_at: "2026-05-11T00:00:00Z".to_string(),
            }],
            view_mode: "list".to_string(),
            list_sort: AppLauncherSortState {
                field: "name".to_string(),
                direction: "desc".to_string(),
            },
            details_sort: default_app_launcher_details_sort(),
        })
        .expect("app launcher settings update");

    let backup = storage.backup_database().expect("database backup succeeds");
    storage
        .update_app_launcher_settings(AppLauncherSettings {
            entries: Vec::new(),
            view_mode: "icons".to_string(),
            list_sort: default_app_launcher_list_sort(),
            details_sort: default_app_launcher_details_sort(),
        })
        .expect("app launcher settings changes after export");

    let imported = storage
        .import_database_zip(PathBuf::from(&backup.path))
        .expect("database imports");

    assert_eq!(imported.app_launcher_settings.entries.len(), 1);
    assert_eq!(
        imported.app_launcher_settings.entries[0].id,
        "launcher-entry"
    );
    assert_eq!(
        imported.app_launcher_settings.entries[0].path,
        "Z:\\missing\\tool.exe"
    );
    assert!(imported.app_launcher_settings.entries[0].rail_pinned);
}

#[test]
fn database_backup_import_restores_settings_and_connections() {
    let db_path = temp_db_path("database-export-import");
    let storage = Storage::open(db_path).expect("storage opens");
    storage
        .update_general_settings(GeneralSettings {
            auto_backup_enabled: false,
            auto_backup_folder: None,
            auto_update_checks_enabled: true,
            show_connected_connections_in_rail: true,
            show_workspace_on_rail: false,
            show_dashboard_on_rail: false,
            show_all_connections_in_tree: true,
            hide_top_tab_buttons: true,
            double_click_opens_connection: true,
            submit_ai_attachments_directly: true,
            separate_split_terminal_backgrounds: true,
            show_installer_on_rail: false,
            show_it_ops: false,
            show_screenshots_on_rail: false,
            show_system_cleaner_on_rail: false,
            show_dont_sleep_on_rail: false,
            activity_rail_order: vec![
                "dontSleep".to_string(),
                "workspace".to_string(),
                "dashboard".to_string(),
                "installer".to_string(),
                "screenshots".to_string(),
                "itops".to_string(),
            ],
            installer_check_interval_seconds: 86_400,
            installer_default_provider: "chocolatey".to_string(),
            network_map_animations: "always".to_string(),
            pinned_connection_ids: vec!["connection-pinned".to_string()],
            startup_connection_ids: Vec::new(),
            allow_clipboard_read: true,
            auto_start_with_windows: true,
            minimize_to_tray: true,
            dont_sleep_enabled: true,
            dont_sleep_foreground_only: false,
            use_directx_screen_capture: false,
            status_bar_enabled: false,
            status_bar_monitor_enabled: false,
            status_bar_monitor_interval_seconds: 15,
            advanced_debugging_enabled: true,
            rdp_webview_stability: false,
            workspace_shortcuts: std::collections::BTreeMap::new(),
            proxy_mode: "manual".to_string(),
            proxy_url: Some("socks5://127.0.0.1:1080".to_string()),
            last_backup_at: None,
        })
        .expect("general settings update");
    let connection = create_test_ssh_connection(&storage, "Prod SSH", "prod.internal", None);

    let backup = storage.backup_database().expect("database backup succeeds");
    storage
        .update_general_settings(GeneralSettings {
            auto_backup_enabled: true,
            auto_backup_folder: None,
            auto_update_checks_enabled: true,
            show_connected_connections_in_rail: false,
            show_workspace_on_rail: true,
            show_dashboard_on_rail: true,
            show_all_connections_in_tree: false,
            hide_top_tab_buttons: false,
            double_click_opens_connection: false,
            submit_ai_attachments_directly: false,
            separate_split_terminal_backgrounds: false,
            show_installer_on_rail: true,
            show_it_ops: false,
            show_screenshots_on_rail: true,
            show_system_cleaner_on_rail: true,
            show_dont_sleep_on_rail: true,
            activity_rail_order: default_activity_rail_order(),
            installer_check_interval_seconds: 86_400,
            installer_default_provider: "winget".to_string(),
            network_map_animations: "onHover".to_string(),
            pinned_connection_ids: Vec::new(),
            startup_connection_ids: Vec::new(),
            allow_clipboard_read: false,
            auto_start_with_windows: false,
            minimize_to_tray: false,
            dont_sleep_enabled: false,
            dont_sleep_foreground_only: true,
            use_directx_screen_capture: true,
            status_bar_enabled: true,
            status_bar_monitor_enabled: true,
            status_bar_monitor_interval_seconds: 5,
            advanced_debugging_enabled: false,
            rdp_webview_stability: false,
            workspace_shortcuts: std::collections::BTreeMap::new(),
            proxy_mode: "system".to_string(),
            proxy_url: None,
            last_backup_at: None,
        })
        .expect("general settings changes after export");
    storage
        .delete_connection(connection.id.clone())
        .expect("connection can be removed before import");

    let imported = storage
        .import_database_zip(PathBuf::from(&backup.path))
        .expect("database imports");

    assert!(!imported.general_settings.auto_backup_enabled);
    assert_eq!(imported.general_settings.proxy_mode(), "manual");
    assert_eq!(
        imported.general_settings.proxy_url(),
        Some("socks5://127.0.0.1:1080")
    );
    assert!(imported.general_settings.show_connected_connections_in_rail);
    assert!(!imported.general_settings.show_workspace_on_rail);
    assert!(!imported.general_settings.show_dashboard_on_rail);
    assert!(imported.general_settings.show_all_connections_in_tree);
    assert!(imported.general_settings.hide_top_tab_buttons);
    assert!(imported.general_settings.double_click_opens_connection);
    assert!(imported.general_settings.submit_ai_attachments_directly);
    assert!(
        imported
            .general_settings
            .separate_split_terminal_backgrounds
    );
    assert!(!imported.general_settings.show_installer_on_rail);
    assert!(!imported.general_settings.show_it_ops);
    assert!(!imported.general_settings.show_dont_sleep_on_rail);
    assert_eq!(
        imported.general_settings.installer_default_provider,
        "chocolatey"
    );
    assert_eq!(
        imported.general_settings.activity_rail_order[0],
        "dontSleep"
    );
    assert_eq!(
        imported.general_settings.pinned_connection_ids,
        vec!["connection-pinned".to_string()]
    );
    assert!(imported.general_settings.minimize_to_tray);
    assert!(imported.general_settings.dont_sleep_enabled);
    assert!(!imported.general_settings.dont_sleep_foreground_only);
    assert!(!imported.general_settings.use_directx_screen_capture);
    assert!(!imported.general_settings.status_bar_enabled);
    assert!(!imported.general_settings.status_bar_monitor_enabled);
    assert_eq!(
        imported
            .general_settings
            .status_bar_monitor_interval_seconds,
        15
    );
    assert!(imported.general_settings.advanced_debugging_enabled);
    assert_eq!(
        imported.general_settings.last_backup_at.as_deref(),
        Some(imported.backup.created_at.as_str())
    );
    assert_eq!(imported.connection_tree.connections.len(), 1);
    assert_eq!(imported.connection_tree.connections[0].id, connection.id);
    assert!(Path::new(&imported.backup.path).exists());
    assert!(imported.backup.filename.ends_with(".zip"));
}

#[test]
fn database_backup_zip_is_serialized_and_importable() {
    let db_path = temp_db_path("database-backup-importable");
    let storage = Storage::open(db_path).expect("storage opens");
    let connection = create_test_ssh_connection(&storage, "Prod SSH", "prod.internal", None);

    let first_backup = storage.backup_database().expect("database backup succeeds");
    let second_backup = storage
        .backup_database()
        .expect("second database backup succeeds");

    assert_ne!(first_backup.filename, second_backup.filename);
    assert!(backup_filename_has_serial(&first_backup.filename));
    assert!(backup_filename_has_serial(&second_backup.filename));
    assert!(Path::new(&first_backup.path).exists());
    assert!(Path::new(&second_backup.path).exists());
    let settings = storage
        .general_settings()
        .expect("general settings reloads after backup");
    assert_eq!(
        settings.last_backup_at.as_deref(),
        Some(second_backup.created_at.as_str())
    );

    storage
        .delete_connection(connection.id.clone())
        .expect("connection can be removed before import");

    let imported = storage
        .import_database_zip(PathBuf::from(&first_backup.path))
        .expect("backup imports");

    assert_eq!(imported.connection_tree.connections.len(), 1);
    assert_eq!(imported.connection_tree.connections[0].id, connection.id);
}

#[test]
fn database_backup_uses_configured_destination() {
    let db_path = temp_db_path("database-backup-custom-destination");
    let destination = db_path
        .parent()
        .expect("database path has a parent")
        .join("selected-backups");
    fs::create_dir_all(&destination).expect("custom backup destination is created");
    let storage = Storage::open(db_path).expect("storage opens");
    let mut settings = storage.general_settings().expect("general settings load");
    settings.auto_backup_folder = Some(format!("  {}  ", destination.display()));
    let saved = storage
        .update_general_settings(settings)
        .expect("custom backup destination is saved");

    assert_eq!(
        saved.auto_backup_folder.as_deref(),
        Some(destination.to_string_lossy().as_ref())
    );

    let backup = storage.backup_database().expect("database backup succeeds");
    assert_eq!(
        Path::new(&backup.path).parent(),
        Some(destination.as_path())
    );
}

#[test]
fn automatic_backup_retention_recognizes_only_managed_backup_names() {
    assert!(is_managed_backup_path(Path::new(
        "kkterm-20260831-010203-001.zip"
    )));
    assert!(is_managed_backup_path(Path::new(
        "kkterm-1756600000-999.zip"
    )));
    assert!(!is_managed_backup_path(Path::new("unrelated-20260831.zip")));
    assert!(!is_managed_backup_path(Path::new(
        "kkterm-not-a-timestamp-001.zip"
    )));
    assert!(!is_managed_backup_path(Path::new(
        "kkterm-20260831-010203-01.zip"
    )));
}

#[test]
fn automatic_backup_retention_leaves_unrelated_zips_in_custom_destination() {
    let db_path = temp_db_path("automatic-backup-custom-retention");
    let destination = db_path
        .parent()
        .expect("database path has a parent")
        .join("selected-backups");
    fs::create_dir_all(&destination).expect("custom backup destination is created");
    let managed = destination.join("kkterm-20200101-000000-001.zip");
    let unrelated = destination.join("unrelated.zip");
    fs::write(&managed, b"old managed backup").expect("managed fixture is written");
    fs::write(&unrelated, b"unrelated archive").expect("unrelated fixture is written");
    let old_modified = SystemTime::now()
        .checked_sub(Duration::from_secs(8 * 24 * 60 * 60))
        .expect("old modification time is representable");
    let old_times = fs::FileTimes::new().set_modified(old_modified);
    File::options()
        .write(true)
        .open(&managed)
        .expect("managed fixture opens")
        .set_times(old_times)
        .expect("managed fixture timestamp is set");
    File::options()
        .write(true)
        .open(&unrelated)
        .expect("unrelated fixture opens")
        .set_times(old_times)
        .expect("unrelated fixture timestamp is set");

    let storage = Storage::open(db_path).expect("storage opens");
    let mut settings = storage.general_settings().expect("general settings load");
    settings.auto_backup_folder = Some(destination.to_string_lossy().into_owned());
    storage
        .update_general_settings(settings)
        .expect("custom backup destination is saved");
    let backup = storage
        .backup_if_enabled_for_startup()
        .expect("automatic backup succeeds")
        .expect("automatic backup is due");

    assert_eq!(
        Path::new(&backup.path).parent(),
        Some(destination.as_path())
    );
    assert!(!managed.exists(), "managed backup should be expired");
    assert!(unrelated.exists(), "unrelated ZIP must not be removed");
}

#[test]
fn full_settings_backup_round_trips_flat_json_histories() {
    let db_path = temp_db_path("database-backup-flat-json");
    let data_root = db_path.parent().unwrap().to_path_buf();
    let storage = Storage::open(db_path).expect("storage opens");
    storage
        .upsert_assistant_chat_thread(AssistantChatThreadRecord {
            id: "new-file-thread".into(),
            title: "File thread".into(),
            context_label: "Workspace".into(),
            messages_json: r#"[{"role":"user","content":"kept"}]"#.into(),
            created_at: "2026-08-14T00:00:00Z".into(),
            updated_at: "2026-08-14T00:00:01Z".into(),
        })
        .expect("new Assistant thread is stored in a file");
    storage
        .system_cleaner_record_history(&SystemCleanerHistoryRecord {
            id: "cleaner-file-run".into(),
            started_at: "2026-08-14T00:00:00Z".into(),
            completed_at: "2026-08-14T00:00:02Z".into(),
            origin: "manual".into(),
            status: "partial".into(),
            recipe_versions_json: "{}".into(),
            planned_bytes: 10,
            freed_bytes: 5,
            deleted_items: 1,
            skipped_items: 1,
            details_json: r#"{"skipped":[{"path":"kept","reason":"locked"}]}"#.into(),
        })
        .expect("Cleaner run is stored in a file");

    let backup = storage.backup_database().expect("database backup succeeds");
    {
        let file = File::open(&backup.path).expect("backup opens");
        let mut archive = ZipArchive::new(file).expect("backup is a zip");
        let names = (0..archive.len())
            .map(|index| archive.by_index(index).unwrap().name().unwrap().to_string())
            .collect::<Vec<_>>();
        assert!(names.iter().any(|name| name == "assistant-chat-threads/index.json"));
        assert!(names.iter().any(|name| {
            name.starts_with("assistant-chat-threads/") && name != "assistant-chat-threads/index.json"
        }));
        assert!(names.iter().any(|name| name.starts_with("system-cleaner-history/")));
    }

    fs::remove_dir_all(data_root.join("assistant-chat-threads")).unwrap();
    fs::remove_dir_all(data_root.join("system-cleaner-history")).unwrap();
    storage
        .import_database_zip(PathBuf::from(&backup.path))
        .expect("full settings backup imports");
    assert_eq!(storage.list_assistant_chat_threads().unwrap().len(), 1);
    assert_eq!(storage.system_cleaner_history(10).unwrap().len(), 1);
}

#[test]
fn full_settings_backup_excludes_custom_modules_and_import_preserves_installed_modules() {
    let db_path = temp_db_path("database-backup-custom-modules");
    let data_root = db_path.parent().unwrap().to_path_buf();
    let module_root = data_root.join("custom-modules");
    let fixtures = [
        ("packages/com.example.module/1.0.0/dist/index.html", b"package".as_slice()),
        ("documents/com.example.module/document.json", b"document".as_slice()),
        ("blobs/com.example.module/blob.bin", b"blob".as_slice()),
        ("webview-data/com.example.module/profile.dat", b"browser".as_slice()),
    ];
    for (relative, contents) in fixtures {
        let path = module_root.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }
    let storage = Storage::open(db_path).expect("storage opens");
    let module_secret_key = crate::secrets::custom_module_sqlite_storage_key("module-secret-owner");
    storage
        .with_connection(|connection| {
            connection
                .execute_batch(
                    "INSERT INTO custom_modules (
                        id, manifest_json, active_version, source, trust, installed,
                        enabled, rail_visible, sha256
                     ) VALUES (
                        'com.example.module', '{}', '1.0.0', 'local', 'local', 1, 1, 1, 'abc'
                     );
                     INSERT INTO custom_module_versions (
                        module_id, version, relative_path, sha256
                     ) VALUES (
                        'com.example.module', '1.0.0', 'com.example.module/1.0.0', 'abc'
                     );
                     INSERT INTO custom_module_storage (module_id, key, value_json, byte_size)
                     VALUES ('com.example.module', 'note', '\"before backup\"', 13);
                     INSERT INTO custom_module_secret_refs (module_id, key, owner_id)
                     VALUES ('com.example.module', 'token', 'module-secret-owner');",
                )
                .map_err(to_storage_error)?;
            connection
                .execute(
                    "INSERT INTO encrypted_secret_store_entries (
                        secret_key, version, kdf, cipher, salt, nonce, ciphertext
                     ) VALUES (?1, 1, 'argon2id', 'aes-256-gcm', 'salt', 'nonce', 'ciphertext')",
                    [&module_secret_key],
                )
                .map_err(to_storage_error)?;
            Ok(())
        })
        .expect("Custom Module fixture metadata is stored");
    let backup = storage.backup_database().expect("database backup succeeds");

    {
        let file = File::open(&backup.path).expect("backup opens");
        let mut archive = ZipArchive::new(file).expect("backup is a zip");
        let manifest: serde_json::Value = {
            let mut entry = archive.by_name("manifest.json").expect("manifest exists");
            let mut json = String::new();
            entry.read_to_string(&mut json).unwrap();
            serde_json::from_str(&json).unwrap()
        };
        assert_eq!(manifest["version"], 5);
        assert_eq!(manifest["customModules"]["included"], false);
        assert!(manifest["sha256"]["kkterm.sqlite3"].is_string());
        assert_eq!(manifest["sha256"].as_object().unwrap().len(), 1);
        assert_eq!(archive.len(), 2, "only the database and manifest are archived");

        let snapshot_path = temp_db_path("database-backup-custom-modules-snapshot");
        {
            let mut database = archive.by_name("kkterm.sqlite3").expect("database exists");
            let mut snapshot = File::create(&snapshot_path).expect("snapshot file is created");
            std::io::copy(&mut database, &mut snapshot).expect("snapshot is extracted");
        }
        let snapshot = SqliteConnection::open(&snapshot_path).expect("snapshot opens");
        for table in CUSTOM_MODULE_TABLES {
            let count: i64 = snapshot
                .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| row.get(0))
                .unwrap();
            assert_eq!(count, 0, "{table} must be empty in the backup snapshot");
        }
        let secret_count: i64 = snapshot
            .query_row(
                "SELECT COUNT(*) FROM encrypted_secret_store_entries WHERE secret_key = ?1",
                [&module_secret_key],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(secret_count, 0, "Module secrets must be excluded");
        let freelist_count: i64 = snapshot
            .pragma_query_value(None, "freelist_count", |row| row.get(0))
            .unwrap();
        assert_eq!(freelist_count, 0, "scrubbed Module pages must be reclaimed");
        drop(snapshot);
        fs::remove_file(snapshot_path).unwrap();
    }

    fs::write(
        module_root.join("documents/com.example.module/document.json"),
        b"changed",
    )
    .unwrap();
    fs::remove_file(module_root.join("blobs/com.example.module/blob.bin")).unwrap();
    storage
        .with_connection(|connection| {
            connection
                .execute(
                    "UPDATE custom_module_storage SET value_json = '\"current machine\"'
                     WHERE module_id = 'com.example.module' AND key = 'note'",
                    [],
                )
                .map_err(to_storage_error)?;
            Ok(())
        })
        .expect("current Module metadata is changed after backup");
    storage
        .import_database_zip(PathBuf::from(&backup.path))
        .expect("full settings backup imports");

    assert_eq!(
        fs::read(module_root.join("documents/com.example.module/document.json")).unwrap(),
        b"changed"
    );
    assert!(!module_root.join("blobs/com.example.module/blob.bin").exists());
    assert_eq!(
        fs::read(module_root.join("packages/com.example.module/1.0.0/dist/index.html")).unwrap(),
        b"package"
    );
    storage
        .with_connection(|connection| {
            let value: String = connection
                .query_row(
                    "SELECT value_json FROM custom_module_storage
                     WHERE module_id = 'com.example.module' AND key = 'note'",
                    [],
                    |row| row.get(0),
                )
                .map_err(to_storage_error)?;
            assert_eq!(value, "\"current machine\"");
            let secret_count: i64 = connection
                .query_row(
                    "SELECT COUNT(*) FROM encrypted_secret_store_entries WHERE secret_key = ?1",
                    [&module_secret_key],
                    |row| row.get(0),
                )
                .map_err(to_storage_error)?;
            assert_eq!(secret_count, 1, "current Module secret remains installed");
            Ok(())
        })
        .expect("current Custom Module metadata is preserved");
}

#[test]
fn automatic_backup_due_respects_the_24_hour_interval() {
    let now = OffsetDateTime::parse("2026-08-14T12:00:00Z", &Rfc3339).unwrap();
    assert!(automatic_backup_is_due(None, now));
    assert!(automatic_backup_is_due(Some("not-a-timestamp"), now));
    assert!(!automatic_backup_is_due(
        Some("2026-08-13T12:00:01Z"),
        now
    ));
    assert!(automatic_backup_is_due(
        Some("2026-08-13T12:00:00Z"),
        now
    ));
    assert!(automatic_backup_is_due(
        Some("2026-08-12T12:00:00Z"),
        now
    ));
    assert!(!automatic_backup_is_due(
        Some("2026-08-15T12:00:00Z"),
        now
    ));
}

#[test]
fn terminal_settings_round_trip_through_settings_table() {
    let storage = Storage::open(temp_db_path("terminal-settings")).expect("storage opens");

    let defaults = storage
        .terminal_settings()
        .expect("default terminal settings load");
    assert_eq!(defaults.font_size, 12);
    assert_eq!(defaults.scrollback_lines, 5_000);
    assert_eq!(defaults.default_transparency, 50);
    assert!(!defaults.use_random_dynamic_background);
    assert!(defaults.confirm_multiline_paste);
    assert!(!defaults.right_click_paste);
    assert!(defaults.offer_saved_passwords);
    assert!(!defaults.auto_record_sessions);
    assert!(!defaults.follow_terminal_title);

    let updated = storage
        .update_terminal_settings(TerminalSettings {
            font_family: "Cascadia Mono".to_string(),
            font_size: 14,
            line_height: 1.35,
            cursor_style: "bar".to_string(),
            scrollback_lines: 5_000,
            default_transparency: 35,
            use_random_dynamic_background: true,
            copy_on_select: true,
            allow_osc52_clipboard: true,
            confirm_multiline_paste: false,
            right_click_paste: true,
            offer_saved_passwords: false,
            auto_record_sessions: true,
            default_shell: "pwsh.exe".to_string(),
            custom_shells: vec![TerminalCustomShell {
                id: "git-bash".to_string(),
                name: " Git Bash ".to_string(),
                command_line: r#" "C:\Program Files\Git\bin\bash.exe" --login -i "#.to_string(),
            }],
            color_scheme: "dracula".to_string(),
            enable_inline_images: true,
            allow_terminal_notifications: true,
            follow_terminal_title: true,
            hyperlink_rules: vec![TerminalHyperlinkRule {
                id: "rule-1".to_string(),
                pattern: r"[A-Z]+-\d+".to_string(),
                url_template: "https://tracker.example.com/browse/$0".to_string(),
            }],
            syntax_highlight_profiles: vec![TerminalSyntaxHighlightProfile {
                id: "router-logs".to_string(),
                name: " Router Logs ".to_string(),
                case_sensitive: false,
                rules: vec![TerminalSyntaxHighlightRule {
                    id: "errors".to_string(),
                    name: " Errors ".to_string(),
                    pattern: "ERROR|FAIL".to_string(),
                    enabled: true,
                    style: TerminalSyntaxHighlightStyle {
                        font_family: None,
                        foreground: Some("#ff0000".to_string()),
                        background: None,
                        bold: true,
                        italic: false,
                    },
                }],
            }],
        })
        .expect("terminal settings update");

    assert_eq!(updated.cursor_style, "bar");
    assert_eq!(updated.default_transparency, 35);
    assert!(updated.use_random_dynamic_background);
    assert!(updated.copy_on_select);
    assert!(updated.right_click_paste);
    assert!(!updated.offer_saved_passwords);
    assert!(updated.auto_record_sessions);
    assert!(updated.follow_terminal_title);
    assert_eq!(updated.color_scheme, "dracula");
    assert_eq!(updated.hyperlink_rules.len(), 1);
    assert_eq!(updated.syntax_highlight_profiles.len(), 1);
    assert_eq!(
        updated.syntax_highlight_profiles[0].rules[0]
            .style
            .foreground
            .as_deref(),
        Some("#FF0000")
    );
    assert_eq!(
        updated.hyperlink_rules[0].url_template,
        "https://tracker.example.com/browse/$0"
    );

    let reloaded = storage
        .terminal_settings()
        .expect("terminal settings reload");
    assert_eq!(reloaded.font_family, "Cascadia Mono");
    assert_eq!(reloaded.default_shell, "pwsh.exe");
    assert!(!reloaded.offer_saved_passwords);
    assert_eq!(reloaded.custom_shells.len(), 1);
    assert_eq!(reloaded.custom_shells[0].name, "Git Bash");
    assert_eq!(
        reloaded.custom_shells[0].command_line,
        r#""C:\Program Files\Git\bin\bash.exe" --login -i"#
    );
}

#[test]
fn appearance_settings_round_trip_through_settings_table() {
    let db_path = temp_db_path("appearance-settings");
    let storage = Storage::open(db_path.clone()).expect("storage opens");

    let defaults = storage
        .appearance_settings()
        .expect("default appearance settings load");
    assert!(defaults.app_font_family.contains("Inter"));
    assert!(defaults.use_custom_title_bar);

    let updated = storage
        .update_appearance_settings(AppearanceSettings {
            app_font_family: "  \"Custom UI Font\", \"Segoe UI\", sans-serif  ".to_string(),
            color_scheme: "dark".to_string(),
            custom_font_path: Some("  C:/KKTerm/fonts/custom.ttf  ".to_string()),
            use_custom_title_bar: false,
        })
        .expect("appearance settings update");

    assert_eq!(
        updated.app_font_family,
        "\"Custom UI Font\", \"Segoe UI\", sans-serif"
    );
    assert_eq!(
        updated.custom_font_path.as_deref(),
        Some("C:/KKTerm/fonts/custom.ttf")
    );
    assert!(updated.use_custom_title_bar);

    drop(storage);

    let reopened = Storage::open(db_path).expect("storage reopens after app restart");
    let reloaded = reopened
        .appearance_settings()
        .expect("appearance settings reload after restart");
    assert_eq!(reloaded.app_font_family, updated.app_font_family);
}

#[test]
fn appearance_settings_accept_match_os_color_scheme() {
    let storage = Storage::open(temp_db_path("appearance-match-os")).expect("storage opens");

    let updated = storage
        .update_appearance_settings(AppearanceSettings {
            app_font_family: "Inter".to_string(),
            color_scheme: "MATCH-OS".to_string(),
            custom_font_path: None,
            use_custom_title_bar: true,
        })
        .expect("match-os color scheme is accepted");

    assert_eq!(updated.color_scheme, "match-os");
}

#[test]
fn appearance_settings_accept_world_cup_color_scheme() {
    let storage = Storage::open(temp_db_path("appearance-world-cup")).expect("storage opens");

    let updated = storage
        .update_appearance_settings(AppearanceSettings {
            app_font_family: "Inter".to_string(),
            color_scheme: "STARS-AND-STRIPES".to_string(),
            custom_font_path: None,
            use_custom_title_bar: true,
        })
        .expect("World Cup color scheme is accepted");

    assert_eq!(updated.color_scheme, "stars-and-stripes");
}

#[test]
fn ssh_settings_round_trip_through_settings_table() {
    let storage = Storage::open(temp_db_path("ssh-settings")).expect("storage opens");

    let defaults = storage.ssh_settings().expect("default SSH settings load");
    assert_eq!(defaults.default_port, 22);
    assert_eq!(defaults.buffer_lines, 5_000);
    assert_eq!(defaults.default_transparency, 50);
    assert!(defaults.default_use_tmux_sessions);
    assert!(!defaults.use_random_dynamic_background);
    assert!(defaults.hide_common_port_redirects);
    assert!(defaults.allow_osc52_clipboard);
    assert!(defaults.auto_trust_new_host_keys);
    assert!(!defaults.managed_x_server_enabled);
    assert_eq!(defaults.x_server_display, 0);
    assert_eq!(defaults.x_server_args, "-multiwindow -clipboard -wgl");
    assert!(defaults.default_key_path.is_some());
    assert_eq!(defaults.default_ssh_compression, "fast");

    let updated = storage
        .update_ssh_settings(SshSettings {
            default_user: "deploy".to_string(),
            default_port: 2200,
            default_key_path: Some("  C:\\Users\\example\\.ssh\\deploy_ed25519  ".to_string()),
            default_proxy_jump: Some("  bastion.internal  ".to_string()),
            default_ssh_compression: "off".to_string(),
            default_ssh_old_protocols: "legacy".to_string(),
            auto_trust_new_host_keys: true,
            buffer_lines: 12_000,
            default_transparency: 40,
            default_use_tmux_sessions: false,
            use_random_dynamic_background: true,
            hide_common_port_redirects: false,
            allow_osc52_clipboard: false,
            managed_x_server_enabled: true,
            x_server_path: Some("  C:\\Program Files\\VcXsrv\\vcxsrv.exe  ".to_string()),
            x_server_display: 120,
            x_server_args: "  -multiwindow -clipboard -nowgl  ".to_string(),
        })
        .expect("SSH settings update");

    assert_eq!(updated.default_user, "deploy");
    assert_eq!(
        updated.default_key_path.as_deref(),
        Some("C:\\Users\\example\\.ssh\\deploy_ed25519")
    );

    let reloaded = storage.ssh_settings().expect("SSH settings reload");
    assert_eq!(reloaded.default_port, 2200);
    assert_eq!(reloaded.buffer_lines, 12_000);
    assert_eq!(reloaded.default_transparency, 40);
    assert!(!reloaded.default_use_tmux_sessions);
    assert_eq!(reloaded.default_ssh_compression, "off");
    assert!(reloaded.use_random_dynamic_background);
    assert!(!reloaded.hide_common_port_redirects);
    assert!(!reloaded.allow_osc52_clipboard);
    assert!(reloaded.managed_x_server_enabled);
    assert_eq!(
        reloaded.x_server_path.as_deref(),
        Some("C:\\Program Files\\VcXsrv\\vcxsrv.exe")
    );
    assert_eq!(reloaded.x_server_display, 99);
    assert_eq!(reloaded.x_server_args, "-multiwindow -clipboard -nowgl");
    assert_eq!(
        reloaded.default_proxy_jump.as_deref(),
        Some("bastion.internal")
    );
}

#[test]
fn sftp_settings_round_trip_through_settings_table() {
    let storage = Storage::open(temp_db_path("sftp-settings")).expect("storage opens");

    let defaults = storage.sftp_settings().expect("default SFTP settings load");
    assert_eq!(defaults.overwrite_behavior, "fail");
    assert_eq!(defaults.file_explorer_open_mode, "external");
    assert_eq!(
        defaults.file_explorer_terminal_shell,
        default_file_explorer_terminal_shell()
    );
    assert!(!defaults.file_explorer_terminal_elevated);

    let updated = storage
        .update_sftp_settings(SftpSettings {
            overwrite_behavior: "  REPLACE  ".to_string(),
            file_explorer_open_mode: "inline-editor".to_string(),
            file_explorer_terminal_shell: "powershell.exe".to_string(),
            file_explorer_terminal_elevated: cfg!(target_os = "windows"),
        })
        .expect("SFTP settings update");

    assert_eq!(updated.overwrite_behavior, "overwrite");
    assert_eq!(updated.file_explorer_open_mode, "inlineEditor");
    assert_eq!(updated.file_explorer_terminal_shell, "powershell.exe");
    assert_eq!(
        updated.file_explorer_terminal_elevated,
        cfg!(target_os = "windows")
    );

    let reloaded = storage.sftp_settings().expect("SFTP settings reload");
    assert_eq!(reloaded.overwrite_behavior, "overwrite");
    assert_eq!(reloaded.file_explorer_open_mode, "inlineEditor");
    assert_eq!(reloaded.file_explorer_terminal_shell, "powershell.exe");
    assert_eq!(
        reloaded.file_explorer_terminal_elevated,
        cfg!(target_os = "windows")
    );
}

#[test]
fn url_settings_round_trip_through_settings_table() {
    let storage = Storage::open(temp_db_path("url-settings")).expect("storage opens");

    let defaults = storage.url_settings().expect("default URL settings load");
    assert!(!defaults.ignore_certificate_errors);
    assert_eq!(defaults.default_data_partition, None);
    assert_eq!(defaults.default_user_agent, None);
    assert_eq!(defaults.download_folder, None);

    let download_folder = std::env::temp_dir()
        .join("kkterm-url-downloads")
        .to_string_lossy()
        .to_string();

    let updated = storage
        .update_url_settings(UrlSettings {
            ignore_certificate_errors: true,
            default_data_partition: Some(" ops ".to_string()),
            default_user_agent: Some(" CustomUA ".to_string()),
            download_folder: Some(format!(" {download_folder} ")),
        })
        .expect("URL settings update");

    assert!(updated.ignore_certificate_errors);
    assert_eq!(updated.default_data_partition.as_deref(), Some("ops"));
    assert_eq!(updated.default_user_agent.as_deref(), Some("CustomUA"));
    assert_eq!(
        updated.download_folder.as_deref(),
        Some(download_folder.as_str())
    );

    let reloaded = storage.url_settings().expect("URL settings reload");
    assert!(reloaded.ignore_certificate_errors);
    assert_eq!(reloaded.default_data_partition.as_deref(), Some("ops"));
    assert_eq!(reloaded.default_user_agent.as_deref(), Some("CustomUA"));
    assert_eq!(
        reloaded.download_folder.as_deref(),
        Some(download_folder.as_str())
    );
}

#[test]
fn app_proxy_url_normalization_accepts_valid_and_rejects_invalid() {
    // The global app proxy (Settings → Proxy) accepts http/https/socks5
    // endpoints with no credentials, path, query, or fragment.
    assert_eq!(
        crate::storage::normalize_app_proxy_url(Some(" socks5://127.0.0.1:1080 ".to_string()))
            .expect("valid socks5"),
        Some("socks5://127.0.0.1:1080".to_string())
    );
    assert_eq!(
        crate::storage::normalize_app_proxy_url(Some("https://proxy.example:443".to_string()))
            .expect("valid https"),
        Some("https://proxy.example:443".to_string())
    );
    assert_eq!(
        crate::storage::normalize_app_proxy_url(Some("   ".to_string())).expect("blank is none"),
        None
    );

    for invalid in [
        "ftp://proxy.example:21",
        "http://user:password@proxy.example:3128",
        "http://proxy.example",
        "socks5://proxy.example:0",
        "http://proxy.example:3128/path",
    ] {
        assert!(
            crate::storage::normalize_app_proxy_url(Some(invalid.to_string())).is_err(),
            "{invalid} must be rejected"
        );
    }
}

#[test]
fn rdp_and_vnc_settings_round_trip_through_settings_table() {
    let storage = Storage::open(temp_db_path("remote-desktop-settings")).expect("storage opens");

    let rdp_defaults = storage.rdp_settings().expect("default RDP settings load");
    assert_eq!(rdp_defaults.color_depth, 32);
    assert!(!rdp_defaults.administrative_session);
    assert!(!rdp_defaults.open_in_fullscreen);
    assert!(rdp_defaults.redirect_clipboard);
    assert!(!rdp_defaults.redirect_drives);
    assert!(!rdp_defaults.redirect_printers);
    assert!(!rdp_defaults.redirect_ports);
    assert_eq!(rdp_defaults.drive_selection, RdpDriveSelection::All);
    assert!(rdp_defaults.shared_local_folders.is_empty());

    storage
        .update_rdp_settings(RdpSettings {
            color_depth: 24,
            administrative_session: true,
            redirect_clipboard: false,
            redirect_drives: true,
            drive_selection: RdpDriveSelection::Selected {
                drives: vec!["D:\\".to_string(), "c:".to_string(), "D:".to_string()],
            },
            shared_local_folders: vec![
                " /tmp/rdp-share ".to_string(),
                "/tmp/rdp-other".to_string(),
                "/tmp/rdp-share".to_string(),
            ],
            shared_local_folder: None,
            redirect_printers: true,
            redirect_ports: true,
            bitmap_cache: true,
            performance_profile: "quality".to_string(),
            remote_resolution: "automatic".to_string(),
            open_in_fullscreen: true,
            view_mode: "actualSize".to_string(),
        })
        .expect("RDP settings update");

    let rdp_reloaded = storage.rdp_settings().expect("RDP settings reload");
    assert_eq!(rdp_reloaded.color_depth, 24);
    assert!(rdp_reloaded.administrative_session);
    assert!(rdp_reloaded.open_in_fullscreen);
    assert!(!rdp_reloaded.redirect_clipboard);
    assert!(rdp_reloaded.redirect_drives);
    assert!(rdp_reloaded.redirect_printers);
    assert!(rdp_reloaded.redirect_ports);
    assert_eq!(
        rdp_reloaded.drive_selection,
        RdpDriveSelection::Selected {
            drives: vec!["C:".to_string(), "D:".to_string()],
        }
    );
    assert_eq!(
        rdp_reloaded.shared_local_folders,
        vec!["/tmp/rdp-share".to_string(), "/tmp/rdp-other".to_string()]
    );
    assert!(rdp_reloaded.shared_local_folder.is_none());
    assert_eq!(rdp_reloaded.performance_profile, "quality");
    assert_eq!(rdp_reloaded.view_mode, "actualSize");

    let vnc_defaults = storage.vnc_settings().expect("default VNC settings load");
    assert!(vnc_defaults.shared_session);
    assert_eq!(vnc_defaults.color_level, "full");

    storage
        .update_vnc_settings(VncSettings {
            open_in_fullscreen: false,
            shared_session: false,
            view_only: true,
            color_level: "256".to_string(),
            preferred_encoding: "raw".to_string(),
            performance_preset: "custom".to_string(),
            compression_level: 5,
            jpeg_quality: 4,
            jpeg_enabled: false,
            view_mode: "fitWidth".to_string(),
        })
        .expect("VNC settings update");

    let vnc_reloaded = storage.vnc_settings().expect("VNC settings reload");
    assert!(!vnc_reloaded.shared_session);
    assert!(vnc_reloaded.view_only);
    assert_eq!(vnc_reloaded.color_level, "256");
    assert_eq!(vnc_reloaded.preferred_encoding, "raw");
    assert_eq!(vnc_reloaded.performance_preset, "custom");
    assert_eq!(vnc_reloaded.compression_level, 5);
    assert_eq!(vnc_reloaded.jpeg_quality, 4);
    assert!(!vnc_reloaded.jpeg_enabled);
    assert_eq!(vnc_reloaded.view_mode, "fitWidth");
}

#[test]
fn legacy_rdp_settings_default_drive_selection_to_all() {
    let settings: RdpSettings = serde_json::from_str(
        r#"{"colorDepth":32,"redirectClipboard":true,"redirectDrives":true,"bitmapCache":true,"performanceProfile":"balanced","remoteResolution":"automatic","viewMode":"fit"}"#,
    )
    .expect("legacy RDP settings deserialize");

    assert_eq!(settings.drive_selection, RdpDriveSelection::All);
    assert!(!settings.administrative_session);
    assert!(!settings.open_in_fullscreen);
    assert!(settings.shared_local_folders.is_empty());
    assert!(settings.shared_local_folder.is_none());
}

#[test]
fn rdp_startup_fullscreen_survives_database_reopen_and_can_be_disabled() {
    let path = temp_db_path("rdp-startup-fullscreen");
    let storage = Storage::open(path.clone()).expect("storage opens");
    let mut settings = storage.rdp_settings().expect("RDP settings load");
    assert!(!settings.open_in_fullscreen);
    settings.open_in_fullscreen = true;
    storage.update_rdp_settings(settings).expect("fullscreen default enabled");
    drop(storage);

    let storage = Storage::open(path.clone()).expect("storage reopens");
    let mut settings = storage.rdp_settings().expect("saved fullscreen default loads");
    assert!(settings.open_in_fullscreen);
    settings.open_in_fullscreen = false;
    storage.update_rdp_settings(settings).expect("fullscreen default disabled");
    drop(storage);

    let storage = Storage::open(path).expect("storage reopens again");
    assert!(!storage.rdp_settings().expect("disabled default loads").open_in_fullscreen);
}

#[test]
fn rdp_startup_fullscreen_options_preserve_explicit_values_and_group_inheritance() {
    let legacy: RdpConnectionOptions = serde_json::from_str(r#"{"inheritDefaults":false}"#)
        .expect("legacy RDP options deserialize");
    let legacy = normalize_rdp_connection_options(Some(legacy), "rdp")
        .expect("legacy options normalize").expect("RDP options remain");
    assert!(legacy.open_in_fullscreen.is_none());

    for enabled in [false, true] {
        let options: RdpConnectionOptions = serde_json::from_value(serde_json::json!({
            "inheritDefaults": false,
            "openInFullscreen": enabled,
        })).expect("explicit RDP options deserialize");
        let options = normalize_rdp_connection_options(Some(options), "rdp")
            .expect("explicit options normalize").expect("RDP options remain");
        assert_eq!(options.open_in_fullscreen, Some(enabled));
        assert_eq!(serde_json::to_value(options).unwrap()["openInFullscreen"], enabled);
    }

    let inherited: RdpConnectionOptions = serde_json::from_str(
        r#"{"inheritDefaults":true,"openInFullscreen":true}"#,
    ).expect("inherited RDP options deserialize");
    let inherited = normalize_rdp_connection_options(Some(inherited), "rdp")
        .expect("inherited options normalize").expect("RDP options remain");
    assert!(inherited.inherit_defaults);
    assert!(inherited.open_in_fullscreen.is_none());
}

#[test]
fn legacy_rdp_single_shared_folder_normalizes_to_folder_list() {
    let settings: RdpSettings = serde_json::from_str(
        r#"{"colorDepth":32,"redirectClipboard":true,"redirectDrives":true,"sharedLocalFolder":" /tmp/legacy-share ","bitmapCache":true,"performanceProfile":"balanced","remoteResolution":"automatic","viewMode":"fit"}"#,
    )
    .expect("legacy RDP settings deserialize");

    let settings = validate_rdp_settings(settings).expect("legacy RDP settings normalize");
    assert_eq!(settings.shared_local_folders, vec!["/tmp/legacy-share"]);
    assert!(settings.shared_local_folder.is_none());
}

#[test]
fn sftp_protocol_ftp_connection_persists_ssh_auth_fields() {
    let storage = Storage::open(temp_db_path("sftp-protocol-ftp-auth")).expect("storage opens");

    let created = storage
        .create_connection(CreateConnectionRequest {
            name: "SFTP Files".to_string(),
            host: "files.internal".to_string(),
            user: "deploy".to_string(),
            connection_type: "ftp".to_string(),
            folder_id: None,
            workspace_id: None,
            port: Some(22),
            key_path: Some("C:\\Users\\example\\.ssh\\files_ed25519".to_string()),
            proxy_jump: None,
            ssh_socks_proxy: None,
            ssh_socks_proxy_username: None,
            ssh_socks_proxy_inherit_defaults: None,
            ssh_compression: None,
            ssh_old_protocols: None,
            auth_method: Some("keyFile".to_string()),
            local_shell: None,
            local_startup_directory: None,
            local_startup_script: None,
            url: None,
            data_partition: None,
            url_user_agent: None,
            url_proxy: None,
            url_proxy_inherit_defaults: None,
            use_tmux_sessions: None,
            use_psmux_sessions: None,
            serial_line: None,
            serial_speed: None,
            rdp_options: None,
            vnc_options: None,
            ftp_options: Some(crate::ftp::FtpOptions {
                protocol: crate::ftp::FtpProtocol::Sftp,
                ..crate::ftp::FtpOptions::default()
            }),
            cloud_storage_options: None,
            file_view_open_external: false,
            ssh_port_forwardings: None,
        })
        .expect("SFTP protocol FTP connection is created");

    assert_eq!(created.connection_type, "ftp");
    assert_eq!(created.auth_method, "keyFile");
    assert_eq!(
        created.key_path.as_deref(),
        Some("C:\\Users\\example\\.ssh\\files_ed25519")
    );
}

#[test]
fn remote_desktop_connection_options_are_optional_protocol_overrides() {
    let storage =
        Storage::open(temp_db_path("remote-desktop-connection-options")).expect("storage opens");

    let rdp = storage
        .create_connection(CreateConnectionRequest {
            name: "Jumpbox".to_string(),
            host: "jumpbox.internal".to_string(),
            user: "DOMAIN\\admin".to_string(),
            connection_type: "rdp".to_string(),
            folder_id: None,
            port: Some(3389),
            key_path: None,
            proxy_jump: None,
            ssh_socks_proxy: None,
            ssh_socks_proxy_username: None,
            ssh_socks_proxy_inherit_defaults: None,
            ssh_compression: None,
            ssh_old_protocols: None,
            auth_method: None,
            local_shell: None,
            local_startup_directory: None,
            local_startup_script: None,
            url: None,
            data_partition: None,
            url_user_agent: None,
            url_proxy: None,
            url_proxy_inherit_defaults: None,
            use_tmux_sessions: None,
            use_psmux_sessions: None,
            serial_line: None,
            serial_speed: None,
            rdp_options: Some(RdpConnectionOptions {
                inherit_defaults: false,
                color_depth: Some(24),
                administrative_session: Some(true),
                redirect_clipboard: Some(false),
                redirect_drives: Some(true),
                drive_selection: Some(RdpDriveSelection::All),
                shared_local_folders: Some(vec![
                    "/tmp/share-a".to_string(),
                    "/tmp/share-b".to_string(),
                ]),
                shared_local_folder: None,
                redirect_printers: Some(true),
                redirect_ports: Some(true),
                bitmap_cache: Some(true),
                performance_profile: Some("quality".to_string()),
                remote_resolution: None,
                open_in_fullscreen: Some(true),
                view_mode: Some("actualSize".to_string()),
            }),
            vnc_options: Some(VncConnectionOptions {
                open_in_fullscreen: Some(true),
                inherit_defaults: false,
                shared_session: Some(false),
                view_only: Some(true),
                color_level: Some("256".to_string()),
                preferred_encoding: Some("raw".to_string()),
                performance_preset: Some("custom".to_string()),
                compression_level: Some(5),
                jpeg_quality: Some(4),
                jpeg_enabled: Some(false),
                view_mode: Some("fitWidth".to_string()),
            }),
            ftp_options: None,
            cloud_storage_options: None,
            file_view_open_external: false,
            ssh_port_forwardings: None,
            workspace_id: None,
        })
        .expect("RDP connection with options is created");

    assert_eq!(rdp.connection_type, "rdp");
    assert!(rdp.rdp_options.is_some());
    assert!(rdp.vnc_options.is_none());

    let vnc = storage
        .create_connection(CreateConnectionRequest {
            name: "Console".to_string(),
            host: "console.internal".to_string(),
            user: "".to_string(),
            connection_type: "vnc".to_string(),
            folder_id: None,
            port: Some(5900),
            key_path: None,
            proxy_jump: None,
            ssh_socks_proxy: None,
            ssh_socks_proxy_username: None,
            ssh_socks_proxy_inherit_defaults: None,
            ssh_compression: None,
            ssh_old_protocols: None,
            auth_method: None,
            local_shell: None,
            local_startup_directory: None,
            local_startup_script: None,
            url: None,
            data_partition: None,
            url_user_agent: None,
            url_proxy: None,
            url_proxy_inherit_defaults: None,
            use_tmux_sessions: None,
            use_psmux_sessions: None,
            serial_line: None,
            serial_speed: None,
            rdp_options: Some(RdpConnectionOptions {
                inherit_defaults: false,
                color_depth: Some(24),
                administrative_session: Some(true),
                redirect_clipboard: Some(false),
                redirect_drives: Some(true),
                drive_selection: Some(RdpDriveSelection::All),
                shared_local_folders: Some(vec!["/tmp/share-a".to_string()]),
                shared_local_folder: None,
                redirect_printers: Some(true),
                redirect_ports: Some(true),
                bitmap_cache: Some(true),
                performance_profile: Some("quality".to_string()),
                remote_resolution: None,
                open_in_fullscreen: Some(true),
                view_mode: Some("actualSize".to_string()),
            }),
            vnc_options: Some(VncConnectionOptions {
                open_in_fullscreen: Some(true),
                inherit_defaults: false,
                shared_session: Some(false),
                view_only: Some(true),
                color_level: Some("256".to_string()),
                preferred_encoding: Some("raw".to_string()),
                performance_preset: Some("custom".to_string()),
                compression_level: Some(5),
                jpeg_quality: Some(4),
                jpeg_enabled: Some(false),
                view_mode: Some("fitWidth".to_string()),
            }),
            ftp_options: None,
            cloud_storage_options: None,
            file_view_open_external: false,
            ssh_port_forwardings: None,
            workspace_id: None,
        })
        .expect("VNC connection with options is created");

    assert_eq!(vnc.connection_type, "vnc");
    assert!(vnc.rdp_options.is_none());
    let vnc_options = vnc.vnc_options.expect("VNC options persist");
    assert_eq!(vnc_options.open_in_fullscreen, Some(true));
    assert_eq!(vnc_options.performance_preset.as_deref(), Some("custom"));
    assert_eq!(vnc_options.compression_level, Some(5));
    assert_eq!(vnc_options.jpeg_quality, Some(4));
    assert_eq!(vnc_options.jpeg_enabled, Some(false));

    let tree = storage.list_connection_tree().expect("tree reloads");
    let saved_vnc = tree.connections.iter().find(|entry| entry.id == vnc.id).expect("VNC reloads");
    assert_eq!(saved_vnc.vnc_options.as_ref().and_then(|options| options.open_in_fullscreen), Some(true));
    let saved_rdp = tree
        .connections
        .iter()
        .find(|connection| connection.id == rdp.id)
        .expect("RDP connection is listed");
    assert_eq!(
        saved_rdp.rdp_options.as_ref().and_then(|options| options.open_in_fullscreen),
        Some(true)
    );
    assert_eq!(
        saved_rdp
            .rdp_options
            .as_ref()
            .and_then(|options| options.color_depth),
        Some(24)
    );
    assert_eq!(
        saved_rdp
            .rdp_options
            .as_ref()
            .and_then(|options| options.view_mode.as_deref()),
        Some("actualSize")
    );
    assert_eq!(
        saved_rdp
            .rdp_options
            .as_ref()
            .and_then(|options| options.redirect_printers),
        Some(true)
    );
    assert_eq!(
        saved_rdp
            .rdp_options
            .as_ref()
            .and_then(|options| options.redirect_ports),
        Some(true)
    );
}

#[test]
fn ai_provider_settings_round_trip_through_settings_table() {
    let storage = Storage::open(temp_db_path("ai-provider-settings")).expect("storage opens");

    let defaults = storage
        .ai_provider_settings()
        .expect("default AI provider settings load");
    assert!(!defaults.enabled);
    assert_eq!(defaults.provider_kind, "openai");
    assert_eq!(defaults.base_url, "https://api.openai.com/v1");
    assert_eq!(defaults.model, "gpt-5.6-luna");
    assert_eq!(defaults.reasoning_effort, "medium");
    assert_eq!(defaults.custom_instructions, "");
    assert_eq!(defaults.api_mode, "chatCompletions");
    assert_eq!(defaults.extra_headers, "");
    assert_eq!(defaults.cli_execution_policy, "suggestOnly");
    assert_eq!(defaults.tool_permission_mode, "prompt");
    assert!(!defaults.allow_insecure_tls);
    assert!(!defaults.show_all_models);
    assert!(defaults.tools.web_search());
    assert!(defaults.tools.web_fetch());
    assert!(defaults.tools.shell_command());
    assert!(defaults.tools.app_data_file_search());
    assert!(defaults.tools.app_data_file_read());
    assert!(defaults.tools.current_time());
    assert!(defaults.tools.performance_counters());
    assert!(defaults.tools.dashboard());
    assert!(defaults.tools.itops());
    assert!(defaults.tools.installer());
    assert!(defaults.tools.screenshots());
    assert!(defaults.tools.connections());
    assert!(defaults.tools.sessions());
    assert!(defaults.tools.tutorial());
    assert!(defaults.tools.manual());
    assert!(!defaults.tools.email());
    assert!(defaults.tools.network());
    assert!(defaults.tools.watchdog());

    let updated = storage
        .update_ai_provider_settings(AiProviderSettings {
            enabled: true,
            provider_kind: "  OpenRouter  ".to_string(),
            base_url: "  https://llm-gateway.internal/v1/  ".to_string(),
            model: " openai/gpt-5.5 ".to_string(),
            reasoning_effort: " XHIGH ".to_string(),
            output_language: String::new(),
            custom_instructions: String::new(),
            api_mode: " responses ".to_string(),
            extra_headers: "  sid=1, \"env\"=\"3\"  ".to_string(),
            allow_insecure_tls: true,
            allow_insecure_mcp_http: true,
            show_all_models: true,
            cli_execution_policy: "suggest-only".to_string(),
            tool_permission_mode: " Allow All ".to_string(),
            built_in_mcp_server_enabled: true,
            built_in_mcp_allow_all_dangerous: false,
            use_codex_cli: false,
            use_claude_cli: false,
            use_cursor_cli: false,
            claude_cli_path: Some("  C:\\Tools\\claude.exe  ".to_string()),
            codex_cli_path: Some("  codex  ".to_string()),
            cursor_cli_path: Some("  cursor-agent  ".to_string()),
            disabled_skill_names: vec!["ssh-helper".to_string(), "bad name".to_string()],
            custom_skills_enabled: true,
            tools: default_ai_assistant_tool_settings(),
            search_provider: default_search_provider(),
            searxng_url: String::new(),
            email_provider: default_email_provider(),
            email_from: String::new(),
            mailgun_domain: String::new(),
            smtp_host: String::new(),
            smtp_port: default_smtp_port(),
            smtp_username: String::new(),
            smtp_security: default_smtp_security(),
            search_provider_api_key: None,
            email_secret: None,
        })
        .expect("AI provider settings update");

    assert!(updated.enabled);
    assert_eq!(updated.provider_kind, "openrouter");
    assert_eq!(updated.base_url, "https://llm-gateway.internal/v1");
    assert_eq!(updated.model, "openai/gpt-5.5");
    assert_eq!(updated.reasoning_effort, "max");
    assert_eq!(updated.api_mode, "responses");
    assert_eq!(updated.extra_headers, "sid=1, \"env\"=\"3\"");
    assert_eq!(updated.cli_execution_policy, "suggestOnly");
    assert_eq!(updated.tool_permission_mode, "allowAll");
    assert!(updated.allow_insecure_tls);
    assert!(updated.allow_insecure_mcp_http);
    assert!(updated.show_all_models);
    assert_eq!(
        updated.claude_cli_path.as_deref(),
        Some("C:\\Tools\\claude.exe")
    );
    assert_eq!(updated.codex_cli_path.as_deref(), Some("codex"));
    assert_eq!(updated.cursor_cli_path.as_deref(), Some("cursor-agent"));
    assert_eq!(updated.disabled_skill_names, vec!["ssh-helper".to_string()]);

    let reloaded = storage
        .ai_provider_settings()
        .expect("AI provider settings reload");
    assert_eq!(reloaded.base_url, "https://llm-gateway.internal/v1");
    assert_eq!(reloaded.model, "openai/gpt-5.5");
    assert_eq!(reloaded.reasoning_effort, "max");
    assert_eq!(reloaded.api_mode, "responses");
    assert_eq!(reloaded.extra_headers, "sid=1, \"env\"=\"3\"");
    assert_eq!(reloaded.tool_permission_mode, "allowAll");
    assert!(reloaded.allow_insecure_tls);
    assert!(reloaded.allow_insecure_mcp_http);
    assert!(reloaded.show_all_models);
}

#[test]
fn stored_credential_candidates_include_one_ai_key_owner_per_provider() {
    let storage =
        Storage::open(temp_db_path("ai-provider-credential-candidates")).expect("storage opens");

    let candidates = storage
        .list_stored_credential_candidates()
        .expect("credential candidates load");
    let ai_candidates = candidates
        .iter()
        .filter(|candidate| candidate.kind == "aiApiKey")
        .collect::<Vec<_>>();

    for provider_kind in [
        "openai",
        "anthropic",
        "openrouter",
        "zai",
        "moonshot",
        "deepseek",
        "gemini",
        "grok",
        "azure-openai",
        "litellm",
        "github-copilot",
        "ollama-cloud",
        "nvidia",
        "opencode",
        "openai-compatible",
    ] {
        let owner_id = format!("ai-provider:{provider_kind}");
        assert!(
            ai_candidates
                .iter()
                .any(|candidate| candidate.owner_id == owner_id),
            "{provider_kind} should expose a stored credential candidate"
        );
    }
}

#[test]
fn ai_provider_settings_accept_every_registered_provider() {
    let storage = Storage::open(temp_db_path("ai-provider-all-registered")).expect("storage opens");

    for provider_kind in [
        "openai",
        "anthropic",
        "openrouter",
        "zai",
        "moonshot",
        "deepseek",
        "gemini",
        "grok",
        "azure-openai",
        "litellm",
        "github-copilot",
        "ollama",
        "ollama-cloud",
        "nvidia",
        "opencode",
        "openai-compatible",
    ] {
        let mut settings = storage
            .ai_provider_settings()
            .expect("default AI provider settings load");
        settings.provider_kind = provider_kind.to_string();
        settings.base_url = format!("https://{provider_kind}.example.com/v1");

        let updated = storage
            .update_ai_provider_settings(settings)
            .unwrap_or_else(|error| panic!("{provider_kind} should validate: {error}"));
        assert_eq!(updated.provider_kind, provider_kind);
    }
}

#[test]
fn opencode_settings_move_from_legacy_zen_go_endpoint() {
    let storage = Storage::open(temp_db_path("ai-provider-opencode-go-endpoint")).expect("storage opens");
    let mut settings = storage
        .ai_provider_settings()
        .expect("default AI provider settings load");
    settings.provider_kind = "opencode".to_string();
    settings.base_url = "https://opencode.ai/zen/go/v1/".to_string();

    let updated = storage
        .update_ai_provider_settings(settings)
        .expect("OpenCode settings validate");
    assert_eq!(updated.base_url, "https://opencode.ai/inference/go/openai/v1");
    assert_eq!(
        storage
            .ai_provider_settings()
            .expect("OpenCode settings reload")
            .base_url,
        "https://opencode.ai/inference/go/openai/v1"
    );

    let mut other = updated.clone();
    other.provider_kind = "openai-compatible".to_string();
    other.base_url = "https://opencode.ai/zen/go/v1".to_string();
    assert_eq!(
        storage
            .update_ai_provider_settings(other)
            .expect("OpenAI-compatible settings validate")
            .base_url,
        "https://opencode.ai/zen/go/v1",
        "only the fixed OpenCode endpoint is rewritten"
    );
}

#[test]
fn ai_provider_settings_reject_invalid_tool_permission_mode() {
    let storage =
        Storage::open(temp_db_path("ai-provider-tool-permission-mode")).expect("storage opens");

    let error = storage
        .update_ai_provider_settings(AiProviderSettings {
            enabled: true,
            provider_kind: "openai".to_string(),
            base_url: "https://api.openai.com/v1".to_string(),
            model: "gpt-5.5".to_string(),
            reasoning_effort: "medium".to_string(),
            output_language: String::new(),
            custom_instructions: String::new(),
            api_mode: default_ai_api_mode(),
            extra_headers: String::new(),
            allow_insecure_tls: false,
            allow_insecure_mcp_http: false,
            show_all_models: false,
            cli_execution_policy: "suggestOnly".to_string(),
            tool_permission_mode: "autoDeleteEverything".to_string(),
            built_in_mcp_server_enabled: true,
            built_in_mcp_allow_all_dangerous: false,
            use_codex_cli: false,
            use_claude_cli: false,
            use_cursor_cli: false,
            claude_cli_path: None,
            codex_cli_path: None,
            cursor_cli_path: None,
            disabled_skill_names: Vec::new(),
            custom_skills_enabled: true,
            tools: default_ai_assistant_tool_settings(),
            search_provider: default_search_provider(),
            searxng_url: String::new(),
            email_provider: default_email_provider(),
            email_from: String::new(),
            mailgun_domain: String::new(),
            smtp_host: String::new(),
            smtp_port: default_smtp_port(),
            smtp_username: String::new(),
            smtp_security: default_smtp_security(),
            search_provider_api_key: None,
            email_secret: None,
        })
        .expect_err("unknown tool permission mode is rejected");

    assert_eq!(error, "AI tool permission mode must be prompt or allowAll");
}

#[test]
fn ai_provider_settings_reject_invalid_base_url() {
    let storage = Storage::open(temp_db_path("ai-provider-invalid")).expect("storage opens");

    let error = storage
        .update_ai_provider_settings(AiProviderSettings {
            enabled: true,
            provider_kind: "openai".to_string(),
            base_url: "api.openai.com/v1".to_string(),
            model: "gpt-5.5".to_string(),
            reasoning_effort: "medium".to_string(),
            output_language: String::new(),
            custom_instructions: String::new(),
            api_mode: default_ai_api_mode(),
            extra_headers: String::new(),
            allow_insecure_tls: false,
            allow_insecure_mcp_http: false,
            show_all_models: false,
            cli_execution_policy: "suggestOnly".to_string(),
            tool_permission_mode: "prompt".to_string(),
            built_in_mcp_server_enabled: true,
            built_in_mcp_allow_all_dangerous: false,
            use_codex_cli: false,
            use_claude_cli: false,
            use_cursor_cli: false,
            claude_cli_path: None,
            codex_cli_path: None,
            cursor_cli_path: None,
            disabled_skill_names: Vec::new(),
            custom_skills_enabled: true,
            tools: default_ai_assistant_tool_settings(),
            search_provider: default_search_provider(),
            searxng_url: String::new(),
            email_provider: default_email_provider(),
            email_from: String::new(),
            mailgun_domain: String::new(),
            smtp_host: String::new(),
            smtp_port: default_smtp_port(),
            smtp_username: String::new(),
            smtp_security: default_smtp_security(),
            search_provider_api_key: None,
            email_secret: None,
        })
        .expect_err("scheme-less endpoint is rejected");

    assert_eq!(
        error,
        "AI provider endpoint must start with https:// or http://"
    );
}

#[test]
fn ai_provider_settings_reject_blank_model() {
    let storage = Storage::open(temp_db_path("ai-provider-blank-model")).expect("storage opens");

    let error = storage
        .update_ai_provider_settings(AiProviderSettings {
            enabled: true,
            provider_kind: "openai".to_string(),
            base_url: "https://api.openai.com/v1".to_string(),
            model: "   ".to_string(),
            reasoning_effort: "medium".to_string(),
            output_language: String::new(),
            custom_instructions: String::new(),
            api_mode: default_ai_api_mode(),
            extra_headers: String::new(),
            allow_insecure_tls: false,
            allow_insecure_mcp_http: false,
            show_all_models: false,
            cli_execution_policy: "suggestOnly".to_string(),
            tool_permission_mode: "prompt".to_string(),
            built_in_mcp_server_enabled: true,
            built_in_mcp_allow_all_dangerous: false,
            use_codex_cli: false,
            use_claude_cli: false,
            use_cursor_cli: false,
            claude_cli_path: None,
            codex_cli_path: None,
            cursor_cli_path: None,
            disabled_skill_names: Vec::new(),
            custom_skills_enabled: true,
            tools: default_ai_assistant_tool_settings(),
            search_provider: default_search_provider(),
            searxng_url: String::new(),
            email_provider: default_email_provider(),
            email_from: String::new(),
            mailgun_domain: String::new(),
            smtp_host: String::new(),
            smtp_port: default_smtp_port(),
            smtp_username: String::new(),
            smtp_security: default_smtp_security(),
            search_provider_api_key: None,
            email_secret: None,
        })
        .expect_err("blank model is rejected");

    assert_eq!(error, "AI model is required");
}

#[test]
fn ai_provider_settings_trim_and_limit_custom_instructions() {
    let storage =
        Storage::open(temp_db_path("ai-provider-custom-instructions")).expect("storage opens");

    let updated = storage
        .update_ai_provider_settings(AiProviderSettings {
            enabled: true,
            provider_kind: "openai".to_string(),
            base_url: "https://api.openai.com/v1".to_string(),
            model: "gpt-5.5".to_string(),
            reasoning_effort: "medium".to_string(),
            output_language: String::new(),
            custom_instructions: "  Prefer concise PowerShell examples.  ".to_string(),
            api_mode: default_ai_api_mode(),
            extra_headers: String::new(),
            allow_insecure_tls: false,
            allow_insecure_mcp_http: false,
            show_all_models: false,
            cli_execution_policy: "suggestOnly".to_string(),
            tool_permission_mode: "prompt".to_string(),
            built_in_mcp_server_enabled: true,
            built_in_mcp_allow_all_dangerous: false,
            use_codex_cli: false,
            use_claude_cli: false,
            use_cursor_cli: false,
            claude_cli_path: None,
            codex_cli_path: None,
            cursor_cli_path: None,
            disabled_skill_names: Vec::new(),
            custom_skills_enabled: true,
            tools: default_ai_assistant_tool_settings(),
            search_provider: default_search_provider(),
            searxng_url: String::new(),
            email_provider: default_email_provider(),
            email_from: String::new(),
            mailgun_domain: String::new(),
            smtp_host: String::new(),
            smtp_port: default_smtp_port(),
            smtp_username: String::new(),
            smtp_security: default_smtp_security(),
            search_provider_api_key: None,
            email_secret: None,
        })
        .expect("custom instructions update");

    assert_eq!(
        updated.custom_instructions,
        "Prefer concise PowerShell examples."
    );

    let error = storage
        .update_ai_provider_settings(AiProviderSettings {
            custom_instructions: "x".repeat(1001),
            ..updated
        })
        .expect_err("overlong custom instructions are rejected");

    assert_eq!(
        error,
        "AI Assistant custom instructions must be 1000 characters or fewer"
    );
}

#[test]
fn ai_provider_settings_keep_cli_policy_suggest_only() {
    let storage = Storage::open(temp_db_path("ai-provider-cli-policy")).expect("storage opens");

    let error = storage
        .update_ai_provider_settings(AiProviderSettings {
            enabled: true,
            provider_kind: "openai".to_string(),
            base_url: "https://api.openai.com/v1".to_string(),
            model: "gpt-5.5".to_string(),
            reasoning_effort: "medium".to_string(),
            output_language: String::new(),
            custom_instructions: String::new(),
            api_mode: default_ai_api_mode(),
            extra_headers: String::new(),
            allow_insecure_tls: false,
            allow_insecure_mcp_http: false,
            show_all_models: false,
            cli_execution_policy: "executeAutomatically".to_string(),
            tool_permission_mode: "prompt".to_string(),
            built_in_mcp_server_enabled: true,
            built_in_mcp_allow_all_dangerous: false,
            use_codex_cli: false,
            use_claude_cli: false,
            use_cursor_cli: false,
            claude_cli_path: Some("claude".to_string()),
            codex_cli_path: Some("codex".to_string()),
            cursor_cli_path: Some("cursor-agent".to_string()),
            disabled_skill_names: Vec::new(),
            custom_skills_enabled: true,
            tools: default_ai_assistant_tool_settings(),
            search_provider: default_search_provider(),
            searxng_url: String::new(),
            email_provider: default_email_provider(),
            email_from: String::new(),
            mailgun_domain: String::new(),
            smtp_host: String::new(),
            smtp_port: default_smtp_port(),
            smtp_username: String::new(),
            smtp_security: default_smtp_security(),
            search_provider_api_key: None,
            email_secret: None,
        })
        .expect_err("auto-execution policy is rejected");

    assert_eq!(
        error,
        "CLI adapter policy must remain suggest-only for approval-based execution"
    );
}

#[test]
fn main_window_settings_round_trip_through_settings_table() {
    let storage = Storage::open(temp_db_path("main-window-settings")).expect("storage opens");

    assert_eq!(
        storage
            .main_window_settings()
            .expect("missing main window settings load"),
        None
    );

    let updated = storage
        .update_main_window_settings(MainWindowSettings {
            width: 1440,
            height: 900,
            maximized: true,
        })
        .expect("main window settings update");

    assert_eq!(
        updated,
        MainWindowSettings {
            width: 1440,
            height: 900,
            maximized: true,
        }
    );
    assert_eq!(
        storage
            .main_window_settings()
            .expect("main window settings reload"),
        Some(updated)
    );
}

#[test]
fn assistant_chat_history_round_trips_from_flat_json_by_recent_update() {
    let db_path = temp_db_path("assistant-chat-history");
    let assistant_dir = db_path.parent().unwrap().join("assistant-chat-threads");
    let storage = Storage::open(db_path).expect("storage opens");
    let older = AssistantChatThreadRecord {
        id: "thread-older".to_string(),
        title: "Older".to_string(),
        context_label: "Workspace".to_string(),
        messages_json: r#"[{"role":"user","content":"first"}]"#.to_string(),
        created_at: "2026-05-01T00:00:00Z".to_string(),
        updated_at: "2026-05-01T00:00:00Z".to_string(),
    };
    let newer = AssistantChatThreadRecord {
        id: "thread-newer".to_string(),
        title: "Newer".to_string(),
        context_label: "Dashboard".to_string(),
        messages_json: r#"[{"role":"user","content":"second"}]"#.to_string(),
        created_at: "2026-05-02T00:00:00Z".to_string(),
        updated_at: "2026-05-03T00:00:00Z".to_string(),
    };

    storage
        .upsert_assistant_chat_thread(older.clone())
        .expect("older thread saved");
    storage
        .upsert_assistant_chat_thread(newer.clone())
        .expect("newer thread saved");

    let threads = storage
        .list_assistant_chat_threads()
        .expect("assistant chat history loads");
    assert_eq!(threads.len(), 2);
    assert_eq!(threads[0].id, newer.id);
    assert_eq!(threads[1].id, older.id);

    storage
        .delete_assistant_chat_thread(newer.id.clone())
        .expect("newer thread deleted");
    let threads = storage
        .list_assistant_chat_threads()
        .expect("assistant chat history reloads");
    assert_eq!(threads.len(), 1);
    assert_eq!(threads[0].id, older.id);
    assert!(assistant_dir.join("index.json").exists(), "Assistant index must be written");
    let thread_files = fs::read_dir(&assistant_dir)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name() != "index.json")
        .collect::<Vec<_>>();
    assert_eq!(thread_files.len(), 1);
    let stored: AssistantChatThreadRecord =
        serde_json::from_slice(&fs::read(thread_files[0].path()).unwrap()).unwrap();
    assert_eq!(stored.id, older.id);
    storage
        .with_connection(|connection| {
            let rows: i64 = connection
                .query_row("SELECT COUNT(*) FROM assistant_chat_threads", [], |row| row.get(0))
                .map_err(to_storage_error)?;
            assert_eq!(rows, 0, "SQLite Assistant staging table must stay empty");
            Ok(())
        })
        .unwrap();
}

#[test]
fn v64_histories_migrate_to_flat_json_and_current_reopen_is_write_free() {
    let db_path = temp_db_path("flat-json-v64");
    let data_root = db_path.parent().unwrap();
    let cleaner_path = data_root.join("system-cleaner-history");
    {
        let storage = Storage::open(db_path.clone()).expect("fixture storage opens");
        storage
            .with_connection(|connection| {
                connection
                    .execute_batch(
                        "INSERT INTO assistant_chat_threads (
                            id, title, context_label, messages_json, created_at, updated_at
                         ) VALUES ('thread-v63', 'Legacy', 'Workspace', '[]', 'created', 'updated');
                         INSERT INTO system_cleaner_history (
                            id, started_at, completed_at, origin, status,
                            recipe_versions_json, planned_bytes, freed_bytes,
                            deleted_items, skipped_items, details_json
                         ) VALUES (
                            'run-v63', 'started', 'completed', 'manual', 'partial',
                            '{}', 100, 50, 1, 1,
                            '{\"skipped\":[{\"path\":\"C:\\\\kept.txt\",\"reason\":\"locked\"}]}'
                         );
                         PRAGMA user_version = 63;",
                    )
                    .map_err(to_storage_error)
            })
            .expect("v63 rows are prepared");
    }
    let _ = fs::remove_dir_all(&cleaner_path);

    let upgraded = Storage::open(db_path.clone()).expect("v63 storage upgrades");
    assert_eq!(upgraded.list_assistant_chat_threads().unwrap().len(), 1);
    let cleaner = upgraded.system_cleaner_history(10).unwrap();
    assert_eq!(cleaner.len(), 1);
    assert!(cleaner[0].details_json.contains("kept.txt"));
    let schema_version: i64 = upgraded
        .with_connection(|connection| {
            let counts: (i64, i64) = connection
                .query_row(
                    "SELECT
                        (SELECT COUNT(*) FROM assistant_chat_threads),
                        (SELECT COUNT(*) FROM system_cleaner_history)",
                    [],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .map_err(to_storage_error)?;
            assert_eq!(counts, (1, 0));
            let version: i32 = connection
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .map_err(to_storage_error)?;
            assert_eq!(version, SCHEMA_USER_VERSION);
            connection
                .pragma_query_value(None, "schema_version", |row| row.get(0))
                .map_err(to_storage_error)
        })
        .unwrap();
    drop(upgraded);

    let cleaner_before = fs::read_dir(&cleaner_path)
        .unwrap()
        .filter_map(Result::ok)
        .map(|entry| fs::read(entry.path()).unwrap())
        .collect::<Vec<_>>();
    let reopened = Storage::open(db_path).expect("current storage reopens");
    reopened
        .with_connection(|connection| {
            let reopened_schema: i64 = connection
                .pragma_query_value(None, "schema_version", |row| row.get(0))
                .map_err(to_storage_error)?;
            assert_eq!(reopened_schema, schema_version);
            Ok(())
        })
        .unwrap();
    assert_eq!(
        fs::read_dir(cleaner_path)
            .unwrap()
            .filter_map(Result::ok)
            .map(|entry| fs::read(entry.path()).unwrap())
            .collect::<Vec<_>>(),
        cleaner_before
    );
}

#[test]
fn assistant_chat_history_schema_has_list_indexes() {
    let storage = Storage::open(temp_db_path("assistant-chat-indexes")).expect("storage opens");
    let connection = storage.lock().expect("storage lock");
    let indexes = connection
        .prepare(
            "SELECT name FROM sqlite_master
                 WHERE type = 'index' AND tbl_name = 'assistant_chat_threads'
                 ORDER BY name",
        )
        .expect("index query prepares")
        .query_map([], |row| row.get::<_, String>(0))
        .expect("index query runs")
        .collect::<Result<Vec<_>, _>>()
        .expect("indexes collect");

    assert!(indexes.contains(&"idx_assistant_chat_threads_created_at".to_string()));
    assert!(indexes.contains(&"idx_assistant_chat_threads_updated_at".to_string()));
}

#[test]
fn durable_ui_state_round_trip_prefix_and_cleanup() {
    let storage = Storage::open(temp_db_path("durable-ui-state")).expect("storage opens");

    // Missing key reads as None.
    assert_eq!(
        storage
            .get_durable_ui_state("kkterm.quickCommands.web01".to_string())
            .expect("missing key reads"),
        None
    );

    // Upsert then read back.
    storage
        .set_durable_ui_state("kkterm.quickCommands.web01".to_string(), "[1]".to_string())
        .expect("first write");
    storage
        .set_durable_ui_state("kkterm.quickCommands.db01".to_string(), "[2]".to_string())
        .expect("second write");
    storage
        .set_durable_ui_state(
            "kkterm.fileBrowserFavorites.v1".to_string(),
            "[3]".to_string(),
        )
        .expect("favorites write");
    // Conflict on the same key updates in place.
    storage
        .set_durable_ui_state("kkterm.quickCommands.web01".to_string(), "[9]".to_string())
        .expect("overwrite");
    assert_eq!(
        storage
            .get_durable_ui_state("kkterm.quickCommands.web01".to_string())
            .expect("key reads"),
        Some("[9]".to_string())
    );

    // Prefix listing matches literally (LIKE wildcards in a key are escaped).
    let quick = storage
        .list_durable_ui_state("kkterm.quickCommands.".to_string())
        .expect("prefix lists");
    assert_eq!(quick.len(), 2);

    // Per-connection cleanup removes only the matching key.
    storage
        .delete_durable_ui_state("kkterm.quickCommands.web01".to_string())
        .expect("delete one");
    assert_eq!(
        storage
            .list_durable_ui_state("kkterm.quickCommands.".to_string())
            .expect("prefix relists")
            .len(),
        1
    );

    // Namespace cleanup (reset) removes a whole prefix, leaving others intact.
    storage
        .delete_durable_ui_state_by_prefix("kkterm.quickCommands.".to_string())
        .expect("delete prefix");
    assert!(
        storage
            .list_durable_ui_state("kkterm.quickCommands.".to_string())
            .expect("prefix empty")
            .is_empty()
    );
    assert_eq!(
        storage
            .get_durable_ui_state("kkterm.fileBrowserFavorites.v1".to_string())
            .expect("favorites survive")
            .as_deref(),
        Some("[3]")
    );
}

#[test]
fn assistant_memories_scope_and_round_trip() {
    let storage = Storage::open(temp_db_path("assistant-memory")).expect("storage opens");
    let now = "2026-06-12T00:00:00Z".to_string();
    storage
        .upsert_assistant_memory(AssistantMemoryRecord {
            id: "m-global".to_string(),
            scope: "global".to_string(),
            content: "Prefers concise answers".to_string(),
            created_at: now.clone(),
            updated_at: now.clone(),
        })
        .expect("global memory saves");
    storage
        .upsert_assistant_memory(AssistantMemoryRecord {
            id: "m-conn".to_string(),
            scope: "connection:web01".to_string(),
            content: "nginx under systemd".to_string(),
            created_at: now.clone(),
            updated_at: now.clone(),
        })
        .expect("connection memory saves");

    // Only the requested scopes come back.
    let global_only = storage
        .list_assistant_memories(&["global".to_string()])
        .expect("list global");
    assert_eq!(global_only.len(), 1);
    assert_eq!(global_only[0].id, "m-global");

    let both = storage
        .list_assistant_memories(&["global".to_string(), "connection:web01".to_string()])
        .expect("list both");
    assert_eq!(both.len(), 2);

    // A different connection scope never sees web01's note.
    let other = storage
        .list_assistant_memories(&["global".to_string(), "connection:db02".to_string()])
        .expect("list other");
    assert_eq!(other.len(), 1);

    // Update in place keeps the id.
    storage
        .upsert_assistant_memory(AssistantMemoryRecord {
            id: "m-conn".to_string(),
            scope: "connection:web01".to_string(),
            content: "nginx under systemd; logs in /var/log/nginx".to_string(),
            created_at: now.clone(),
            updated_at: "2026-06-12T00:01:00Z".to_string(),
        })
        .expect("update saves");
    let updated = storage
        .list_assistant_memories(&["connection:web01".to_string()])
        .expect("list updated");
    assert_eq!(updated.len(), 1);
    assert!(updated[0].content.contains("/var/log/nginx"));

    assert!(
        storage
            .delete_assistant_memory("m-conn".to_string())
            .expect("delete")
    );
    assert!(
        !storage
            .delete_assistant_memory("m-conn".to_string())
            .expect("second delete is a no-op")
    );
}

#[test]
fn assistant_memory_validation_rejects_bad_scope_and_oversize() {
    let storage = Storage::open(temp_db_path("assistant-memory-validate")).expect("opens");
    let now = "2026-06-12T00:00:00Z".to_string();
    let bad_scope = storage.upsert_assistant_memory(AssistantMemoryRecord {
        id: "x".to_string(),
        scope: "wildcard".to_string(),
        content: "nope".to_string(),
        created_at: now.clone(),
        updated_at: now.clone(),
    });
    assert!(bad_scope.is_err());

    let oversize = storage.upsert_assistant_memory(AssistantMemoryRecord {
        id: "y".to_string(),
        scope: "global".to_string(),
        content: "z".repeat(2_001),
        created_at: now.clone(),
        updated_at: now,
    });
    assert!(oversize.is_err());
}

#[test]
fn default_workspace_is_seeded_and_scopes_the_connection_tree() {
    let storage = Storage::open(temp_db_path("workspace-seed")).expect("storage opens");

    let workspaces = storage.list_workspaces().expect("workspaces load");
    assert_eq!(workspaces.len(), 1, "the Default Workspace is seeded");
    let default = &workspaces[0];
    assert!(default.is_default);

    // A Connection created without an explicit Workspace lands in Default.
    create_test_ssh_connection(&storage, "Bastion", "bastion.internal", None);
    let default_tree = storage
        .list_connection_tree_for_workspace(default.id.clone())
        .expect("default tree loads");
    assert_eq!(default_tree.connections.len(), 1);

    // A fresh Workspace starts empty and isolated from Default.
    let other = storage
        .create_workspace(CreateWorkspaceRequest {
            name: "Staging".to_string(),
            icon: Some("Server".to_string()),
            icon_color: None,
            icon_background_color: None,
            import_connection_ids: None,
        })
        .expect("workspace is created");
    assert!(!other.is_default);
    let other_tree = storage
        .list_connection_tree_for_workspace(other.id.clone())
        .expect("other tree loads");
    assert!(other_tree.connections.is_empty());
}

#[test]
fn workspace_connection_tree_loads_batched_tags_in_sort_order() {
    let storage = Storage::open(temp_db_path("workspace-batched-tags")).expect("storage opens");
    let saved = create_test_ssh_connection_in_workspace(
        &storage,
        "Tagged",
        "tagged.internal",
        DEFAULT_WORKSPACE_ID.to_string(),
    );
    storage
        .with_connection(|connection| {
            connection
                .execute(
                    "INSERT INTO connection_tags (connection_id, tag, sort_order)
                     VALUES (?1, 'later', 2), (?1, 'first', 0), (?1, 'middle', 1)",
                    params![saved.id],
                )
                .map_err(to_storage_error)?;
            Ok(())
        })
        .expect("tags are inserted");

    let tree = storage
        .list_connection_tree_for_workspace(DEFAULT_WORKSPACE_ID.to_string())
        .expect("workspace tree loads");
    assert_eq!(tree.connections.len(), 1);
    assert_eq!(tree.connections[0].tags, ["first", "middle", "later"]);
}

#[test]
fn v20_workspace_migration_keeps_connection_foreign_keys_pointing_at_connections() {
    let db_path = temp_db_path("workspace-migration-fks");
    {
        let connection = rusqlite::Connection::open(&db_path).expect("old database opens");
        connection
                .execute_batch(
                    r#"
                    PRAGMA foreign_keys = OFF;
                    CREATE TABLE connection_folders (
                        id TEXT PRIMARY KEY,
                        name TEXT NOT NULL,
                        parent_folder_id TEXT REFERENCES connection_folders(id) ON DELETE CASCADE,
                        sort_order INTEGER NOT NULL
                    );
                    CREATE TABLE connection_password_credentials (
                        id TEXT PRIMARY KEY,
                        connection_type TEXT NOT NULL CHECK (connection_type IN ('ssh', 'telnet', 'rdp', 'vnc', 'ftp')),
                        host TEXT NOT NULL,
                        username TEXT NOT NULL,
                        label TEXT NOT NULL,
                        created_from_connection_id TEXT REFERENCES connections(id) ON DELETE SET NULL,
                        created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                        updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
                    );
                    CREATE TABLE connections (
                        id TEXT PRIMARY KEY,
                        folder_id TEXT REFERENCES connection_folders(id) ON DELETE CASCADE,
                        name TEXT NOT NULL,
                        tab_title TEXT,
                        host TEXT NOT NULL,
                        username TEXT NOT NULL,
                        port INTEGER,
                        key_path TEXT,
                        proxy_jump TEXT,
                        auth_method TEXT NOT NULL DEFAULT 'keyFile',
                        local_shell TEXT,
                        local_startup_directory TEXT,
                        local_startup_script TEXT,
                        url TEXT,
                        data_partition TEXT,
                        use_tmux_sessions INTEGER NOT NULL DEFAULT 1,
                        tmux_connection_id TEXT,
                        serial_line TEXT,
                        serial_speed INTEGER,
                        rdp_options TEXT,
                        vnc_options TEXT,
                        ftp_options TEXT,
                        password_credential_id TEXT REFERENCES connection_password_credentials(id) ON DELETE SET NULL,
                        icon_data_url TEXT,
                        icon_background_color TEXT,
                        terminal_opacity INTEGER,
                        terminal_background_json TEXT,
                        connection_type TEXT NOT NULL CHECK (connection_type IN ('local', 'ssh', 'telnet', 'serial', 'url', 'rdp', 'vnc', 'ftp')),
                        status TEXT NOT NULL CHECK (status IN ('connected', 'idle', 'offline')),
                        sort_order INTEGER NOT NULL
                    );
                    CREATE TABLE connection_tags (
                        connection_id TEXT NOT NULL REFERENCES connections(id) ON DELETE CASCADE,
                        tag TEXT NOT NULL,
                        sort_order INTEGER NOT NULL,
                        PRIMARY KEY (connection_id, tag)
                    );
                    INSERT INTO connections (
                        id, folder_id, name, tab_title, host, username, port, key_path,
                        proxy_jump, auth_method, local_shell, local_startup_directory,
                        local_startup_script, url, data_partition, use_tmux_sessions,
                        tmux_connection_id, serial_line, serial_speed, rdp_options, vnc_options,
                        ftp_options, password_credential_id, icon_data_url, icon_background_color,
                        terminal_opacity, terminal_background_json, connection_type, status, sort_order
                    )
                    VALUES (
                        'existing', NULL, 'Existing', NULL, 'existing.internal', 'admin',
                        NULL, NULL, NULL, 'agent', NULL, NULL, NULL, NULL, NULL, 1,
                        'tmux-existing', NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL,
                        NULL, NULL, 'ssh', 'idle', 0
                    );
                    INSERT INTO connection_tags (connection_id, tag, sort_order)
                    VALUES ('existing', 'ops', 0);
                    PRAGMA user_version = 19;
                    "#,
                )
                .expect("old schema is created");
    }

    let storage = Storage::open(db_path).expect("storage migrates");
    create_test_ssh_connection(&storage, "New Host", "new.internal", None);

    let schema_sql = storage
            .with_connection(|connection| {
                connection
                    .query_row(
                        "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'connection_tags'",
                        [],
                        |row| row.get::<_, String>(0),
                    )
                    .map_err(to_storage_error)
            })
            .expect("connection_tags schema loads");
    assert!(
        !schema_sql.contains("connections_pre_v20"),
        "connection_tags must not retain the migration scratch table name"
    );
}

#[test]
fn schema_initialization_repairs_v20_connections_pre_table_foreign_keys() {
    let db_path = temp_db_path("workspace-repair-fks");
    {
        let connection = rusqlite::Connection::open(&db_path).expect("corrupt database opens");
        connection
                .execute_batch(
                    r#"
                    PRAGMA foreign_keys = OFF;
                    CREATE TABLE workspaces (
                        id TEXT PRIMARY KEY,
                        name TEXT NOT NULL,
                        icon TEXT,
                        is_default INTEGER NOT NULL DEFAULT 0,
                        sort_order INTEGER NOT NULL
                    );
                    CREATE TABLE connection_folders (
                        id TEXT PRIMARY KEY,
                        name TEXT NOT NULL,
                        parent_folder_id TEXT REFERENCES connection_folders(id) ON DELETE CASCADE,
                        workspace_id TEXT REFERENCES workspaces(id) ON DELETE CASCADE,
                        sort_order INTEGER NOT NULL
                    );
                    CREATE TABLE connection_password_credentials (
                        id TEXT PRIMARY KEY,
                        connection_type TEXT NOT NULL CHECK (connection_type IN ('ssh', 'telnet', 'rdp', 'vnc', 'ftp')),
                        host TEXT NOT NULL,
                        username TEXT NOT NULL,
                        label TEXT NOT NULL,
                        created_from_connection_id TEXT REFERENCES connections_pre_v20(id) ON DELETE SET NULL,
                        created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                        updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
                    );
                    CREATE TABLE connections (
                        id TEXT PRIMARY KEY,
                        folder_id TEXT REFERENCES connection_folders(id) ON DELETE CASCADE,
                        workspace_id TEXT REFERENCES workspaces(id) ON DELETE CASCADE,
                        name TEXT NOT NULL,
                        tab_title TEXT,
                        host TEXT NOT NULL,
                        username TEXT NOT NULL,
                        port INTEGER,
                        key_path TEXT,
                        proxy_jump TEXT,
                        auth_method TEXT NOT NULL DEFAULT 'keyFile',
                        local_shell TEXT,
                        local_startup_directory TEXT,
                        local_startup_script TEXT,
                        url TEXT,
                        data_partition TEXT,
                        use_tmux_sessions INTEGER NOT NULL DEFAULT 1,
                        tmux_connection_id TEXT,
                        serial_line TEXT,
                        serial_speed INTEGER,
                        rdp_options TEXT,
                        vnc_options TEXT,
                        ftp_options TEXT,
                        password_credential_id TEXT REFERENCES connection_password_credentials(id) ON DELETE SET NULL,
                        icon_data_url TEXT,
                        icon_background_color TEXT,
                        terminal_opacity INTEGER,
                        terminal_background_json TEXT,
                        connection_type TEXT NOT NULL CHECK (connection_type IN ('local', 'ssh', 'telnet', 'serial', 'url', 'rdp', 'vnc', 'ftp', 'localFiles')),
                        status TEXT NOT NULL CHECK (status IN ('connected', 'idle', 'offline')),
                        sort_order INTEGER NOT NULL
                    );
                    CREATE TABLE connection_tags (
                        connection_id TEXT NOT NULL REFERENCES connections_pre_v20(id) ON DELETE CASCADE,
                        tag TEXT NOT NULL,
                        sort_order INTEGER NOT NULL,
                        PRIMARY KEY (connection_id, tag)
                    );
                    CREATE TABLE url_credentials (
                        connection_id TEXT PRIMARY KEY REFERENCES connections_pre_v20(id) ON DELETE CASCADE,
                        username TEXT NOT NULL,
                        page_url TEXT,
                        username_selector TEXT,
                        password_selector TEXT,
                        field_values TEXT,
                        updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
                    );
                    INSERT INTO workspaces (id, name, icon, is_default, sort_order)
                    VALUES ('default', 'Default', NULL, 1, 0);
                    INSERT INTO connections (
                        id, folder_id, workspace_id, name, tab_title, host, username, port,
                        key_path, proxy_jump, auth_method, local_shell, local_startup_directory,
                        local_startup_script, url, data_partition, use_tmux_sessions,
                        tmux_connection_id, serial_line, serial_speed, rdp_options, vnc_options,
                        ftp_options, password_credential_id, icon_data_url, icon_background_color,
                        terminal_opacity, terminal_background_json, connection_type, status, sort_order
                    )
                    VALUES (
                        'existing', NULL, 'default', 'Existing', NULL, 'existing.internal',
                        'admin', NULL, NULL, NULL, 'agent', NULL, NULL, NULL, NULL, NULL, 1,
                        'tmux-existing', NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL,
                        NULL, NULL, 'ssh', 'idle', 0
                    );
                    INSERT INTO connection_tags (connection_id, tag, sort_order)
                    VALUES ('existing', 'ops', 0);
                    PRAGMA user_version = 20;
                    "#,
                )
                .expect("stale v20 schema is created");
    }

    let storage = Storage::open(db_path).expect("storage repairs stale fks");
    let created = create_test_ssh_connection(&storage, "New Host", "new.internal", None);
    storage
        .create_connection_password_credential_metadata(created.id.clone(), None)
        .expect("password credential metadata can point at the new connection");

    let stale_reference_count: i64 = storage
        .with_connection(|connection| {
            connection
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master
                         WHERE type = 'table' AND sql LIKE '%connections_pre_v20%'",
                    [],
                    |row| row.get(0),
                )
                .map_err(to_storage_error)
        })
        .expect("schema scan runs");
    assert_eq!(stale_reference_count, 0);
}

#[test]
fn create_workspace_copy_imports_connections_independently() {
    let storage = Storage::open(temp_db_path("workspace-import")).expect("storage opens");
    let source = create_test_ssh_connection(&storage, "Bastion", "bastion.internal", None);

    let imported = storage
        .create_workspace(CreateWorkspaceRequest {
            name: "Ops".to_string(),
            icon: None,
            icon_color: None,
            icon_background_color: None,
            import_connection_ids: Some(vec![source.id.clone()]),
        })
        .expect("workspace with import is created");

    let imported_tree = storage
        .list_connection_tree_for_workspace(imported.id.clone())
        .expect("imported tree loads");
    assert_eq!(imported_tree.connections.len(), 1);
    let copy = &imported_tree.connections[0];
    assert_ne!(copy.id, source.id, "the import is an independent copy");
    assert_eq!(copy.host, source.host);
}

#[test]
fn root_connection_sorting_is_scoped_per_workspace() {
    let storage = Storage::open(temp_db_path("workspace-root-sort")).expect("storage opens");
    create_test_ssh_connection(&storage, "Default A", "default-a.internal", None);
    create_test_ssh_connection(&storage, "Default B", "default-b.internal", None);

    let other = storage
        .create_workspace(CreateWorkspaceRequest {
            name: "Ops".to_string(),
            icon: None,
            icon_color: None,
            icon_background_color: None,
            import_connection_ids: None,
        })
        .expect("workspace is created");
    let ops_a = create_test_ssh_connection_in_workspace(
        &storage,
        "Ops A",
        "ops-a.internal",
        other.id.clone(),
    );
    let ops_b = create_test_ssh_connection_in_workspace(
        &storage,
        "Ops B",
        "ops-b.internal",
        other.id.clone(),
    );

    assert_eq!(
        root_connection_sort_orders(&storage, &other.id),
        vec![("Ops A".to_string(), 0), ("Ops B".to_string(), 1)]
    );

    storage
        .move_connection(MoveConnectionRequest {
            id: ops_b.id.clone(),
            folder_id: None,
            target_index: 0,
        })
        .expect("connection moves within workspace");

    assert_eq!(
        root_connection_sort_orders(&storage, DEFAULT_WORKSPACE_ID),
        vec![("Default A".to_string(), 0), ("Default B".to_string(), 1)]
    );
    assert_eq!(
        root_connection_sort_orders(&storage, &other.id),
        vec![("Ops B".to_string(), 0), ("Ops A".to_string(), 1)]
    );
    assert_ne!(ops_a.id, ops_b.id);
}

#[test]
fn delete_workspace_rejects_the_default_workspace() {
    let storage = Storage::open(temp_db_path("workspace-delete")).expect("storage opens");
    assert!(
        storage
            .delete_workspace(DEFAULT_WORKSPACE_ID.to_string())
            .is_err(),
        "the Default Workspace cannot be deleted"
    );

    let other = storage
        .create_workspace(CreateWorkspaceRequest {
            name: "Temp".to_string(),
            icon: None,
            icon_color: None,
            icon_background_color: None,
            import_connection_ids: None,
        })
        .expect("workspace is created");
    storage
        .delete_workspace(other.id.clone())
        .expect("non-default workspace deletes");
    assert_eq!(storage.list_workspaces().expect("workspaces load").len(), 1);
}

#[test]
fn create_workspace_persists_icon_color() {
    let storage = Storage::open(temp_db_path("workspace-icon-color")).expect("storage opens");

    let workspace = storage
        .create_workspace(CreateWorkspaceRequest {
            name: "Blue Ops".to_string(),
            icon: Some("Server".to_string()),
            icon_color: Some("#2563eb".to_string()),
            icon_background_color: None,
            import_connection_ids: None,
        })
        .expect("workspace is created");
    assert_eq!(workspace.icon_color.as_deref(), Some("#2563eb"));

    let persisted = storage
        .list_workspaces()
        .expect("workspaces load")
        .into_iter()
        .find(|entry| entry.id == workspace.id)
        .expect("new workspace is listed");
    assert_eq!(persisted.icon_color.as_deref(), Some("#2563eb"));
}

#[test]
fn rename_workspace_updates_icon_properties() {
    let storage = Storage::open(temp_db_path("workspace-edit-properties")).expect("storage opens");

    let workspace = storage
        .create_workspace(CreateWorkspaceRequest {
            name: "Blue Ops".to_string(),
            icon: Some("Server".to_string()),
            icon_color: Some("#2563eb".to_string()),
            icon_background_color: None,
            import_connection_ids: None,
        })
        .expect("workspace is created");
    let updated = storage
        .rename_workspace(RenameWorkspaceRequest {
            id: workspace.id.clone(),
            name: "Green Ops".to_string(),
            icon: Some("Folder".to_string()),
            icon_color: Some("#16a34a".to_string()),
            icon_background_color: None,
        })
        .expect("workspace is updated");

    assert_eq!(updated.name, "Green Ops");
    assert_eq!(updated.icon.as_deref(), Some("Folder"));
    assert_eq!(updated.icon_color.as_deref(), Some("#16a34a"));

    let persisted = storage
        .list_workspaces()
        .expect("workspaces load")
        .into_iter()
        .find(|entry| entry.id == workspace.id)
        .expect("workspace is listed");
    assert_eq!(persisted.name, "Green Ops");
    assert_eq!(persisted.icon.as_deref(), Some("Folder"));
    assert_eq!(persisted.icon_color.as_deref(), Some("#16a34a"));
}

#[test]
fn portable_credential_default_applies_only_until_the_user_saves_a_choice() {
    let storage =
        Storage::open(temp_db_path("portable-credential-default")).expect("storage opens");

    assert_eq!(
        storage
            .credential_settings()
            .expect("installed default loads")
            .secret_store,
        default_secret_store()
    );
    assert_eq!(
        storage
            .credential_settings_with_default(Some("file"))
            .expect("portable default loads")
            .secret_store,
        "file"
    );

    // Linux offers only the "file" store, so a differing saved choice can only
    // be exercised where the OS keystore is a valid option.
    #[cfg(not(target_os = "linux"))]
    {
        storage
            .update_credential_settings(CredentialSettings {
                secret_store: "os".to_string(),
            })
            .expect("explicit choice is saved");
        assert_eq!(
            storage
                .credential_settings_with_default(Some("file"))
                .expect("saved choice loads")
                .secret_store,
            "os"
        );
    }
}

#[test]
fn ai_search_provider_defaults_to_exa() {
    assert_eq!(default_search_provider(), "exa");
}

fn temp_db_path(name: &str) -> PathBuf {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("system clock is after Unix epoch")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("kkterm-storage-{name}-{unique}"));
    fs::create_dir_all(&dir).expect("temp directory is created");
    dir.join("kkterm.sqlite3")
}

#[test]
fn v65_connection_note_tables_upgrade_and_current_reopen_is_write_free() {
    let db_path = temp_db_path("connection-notes-v65");
    {
        let storage = Storage::open(db_path.clone()).expect("fixture storage opens");
        storage
            .with_connection(|connection| {
                connection
                    .execute_batch(
                        "DROP TABLE connection_notes;
                         PRAGMA user_version = 64;",
                    )
                    .map_err(to_storage_error)
            })
            .expect("v64 fixture shape is prepared");
    }

    let upgraded = Storage::open(db_path.clone()).expect("v64 storage upgrades");
    let schema_version: i64 = upgraded
        .with_connection(|connection| {
            for table in ["connection_notes"] {
                let count: i64 = connection
                    .query_row(
                        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                        [table],
                        |row| row.get(0),
                    )
                    .map_err(to_storage_error)?;
                assert_eq!(count, 1, "{table} should be created by v65");
            }
            let version: i32 = connection
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .map_err(to_storage_error)?;
            assert_eq!(version, SCHEMA_USER_VERSION);
            connection
                .pragma_query_value(None, "schema_version", |row| row.get(0))
                .map_err(to_storage_error)
        })
        .expect("v65 schema is present");
    drop(upgraded);

    let reopened = Storage::open(db_path.clone()).expect("current storage reopens");
    reopened
        .with_connection(|connection| {
            let reopened_schema_version: i64 = connection
                .pragma_query_value(None, "schema_version", |row| row.get(0))
                .map_err(to_storage_error)?;
            assert_eq!(reopened_schema_version, schema_version);
            Ok(())
        })
        .expect("current-version reopen leaves the migration write-free");
    drop(reopened);
    let _ = fs::remove_file(db_path);
}

#[test]
fn ipam_custom_fields_upgrade_v66_and_current_reopen_preserve_values_without_writes() {
    let db_path = temp_db_path("ipam-custom-fields-v67");
    {
        let storage = Storage::open(db_path.clone()).unwrap();
        storage.with_connection(|conn| {
            conn.execute_batch("DROP TRIGGER itops_custom_field_prefix_delete;
                DROP TRIGGER itops_custom_field_address_delete;
                DROP TRIGGER itops_custom_field_vlan_delete;
                DROP TABLE itops_custom_field_values;
                DROP TABLE itops_custom_fields;
                INSERT INTO itops_ip_prefixes (id, cidr, vrf) VALUES ('p', '192.0.2.0/24', '');
                PRAGMA user_version = 66;").map_err(to_storage_error)
        }).unwrap();
    }
    let upgraded = Storage::open(db_path.clone()).unwrap();
    upgraded.with_connection(|conn| {
        let version: i32 = conn.pragma_query_value(None, "user_version", |row| row.get(0)).unwrap();
        assert_eq!(version, SCHEMA_USER_VERSION);
        assert_eq!(crate::itops::custom_fields::snapshot(conn).unwrap().fields.len(), 0);
        conn.execute_batch("INSERT INTO itops_custom_fields VALUES ('f', 'Circuit', 'prefix', 'text', '[]', 0);
            INSERT INTO itops_custom_field_values VALUES ('v', 'f', 'prefix', 'p', '\"WAN-1\"');").map_err(to_storage_error)
    }).unwrap();
    drop(upgraded);
    let reopened = Storage::open(db_path.clone()).unwrap();
    let before = reopened.with_connection(|conn| {
        Ok((conn.total_changes(), conn.pragma_query_value::<i64, _>(None, "schema_version", |row| row.get(0)).unwrap()))
    }).unwrap();
    reopened.initialize_schema().unwrap();
    reopened.with_connection(|conn| {
        assert_eq!(conn.total_changes(), before.0);
        assert_eq!(conn.pragma_query_value::<i64, _>(None, "schema_version", |row| row.get(0)).unwrap(), before.1);
        let snapshot = crate::itops::custom_fields::snapshot(conn).unwrap();
        assert_eq!(snapshot.values[0].value, serde_json::json!("WAN-1"));
        assert_eq!(conn.query_row("SELECT cidr FROM itops_ip_prefixes WHERE id='p'", [], |row| row.get::<_, String>(0)).unwrap(), "192.0.2.0/24");
        Ok(())
    }).unwrap();
    drop(reopened);
    let _ = fs::remove_file(db_path);
}

#[test]
fn connection_note_binds_on_save_and_unbinds_on_delete() {
    let db_path = temp_db_path("connection-note-lifecycle");
    let storage = Storage::open(db_path.clone()).expect("storage opens");
    let connection = create_test_ssh_connection(&storage, "web-01", "10.0.0.5", None);

    // An unsaved Connection has no note: this is what makes the editor open
    // blank instead of showing a stale body.
    assert!(
        storage
            .get_connection_note(connection.id.clone())
            .expect("note lookup succeeds")
            .is_none(),
        "a Connection starts with no bound note"
    );
    assert!(
        storage
            .list_connection_note_ids()
            .expect("note id listing succeeds")
            .is_empty()
    );

    let saved = storage
        .save_connection_note(connection.id.clone(), "<p>restart: systemctl restart api</p>".to_string())
        .expect("saving binds the note");
    assert_eq!(saved.connection_id, connection.id);
    assert_eq!(
        storage
            .list_connection_note_ids()
            .expect("note id listing succeeds"),
        vec![connection.id.clone()],
        "a saved note makes its Connection report as note-bearing"
    );

    let updated = storage
        .save_connection_note(connection.id.clone(), "<p>vm dir: /srv/vm</p>".to_string())
        .expect("re-saving updates in place");
    assert_eq!(updated.content_html, "<p>vm dir: /srv/vm</p>");
    assert_eq!(
        updated.created_at, saved.created_at,
        "editing a note preserves its original creation time"
    );

    storage
        .delete_connection_note(connection.id.clone())
        .expect("deleting unbinds the note");
    assert!(
        storage
            .get_connection_note(connection.id.clone())
            .expect("note lookup succeeds")
            .is_none(),
        "deleting a note unbinds it from the Connection"
    );
    // A second delete is the user clicking Delete on an already-noteless
    // Connection; it must not surface an error.
    storage
        .delete_connection_note(connection.id.clone())
        .expect("deleting a missing note is a no-op");

    let _ = fs::remove_file(db_path);
}

#[test]
fn note_images_deduplicate_on_disk_and_are_removed_with_their_note() {
    let db_path = temp_db_path("connection-note-images");
    let storage = Storage::open(db_path.clone()).expect("storage opens");
    let connection = create_test_ssh_connection(&storage, "db-01", "10.0.0.6", None);

    let png = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x01];
    let first = storage
        .put_note_asset(connection.id.clone(), "image/png".to_string(), png.clone())
        .expect("storing an image succeeds");
    let second = storage
        .put_note_asset(connection.id.clone(), "image/png".to_string(), png.clone())
        .expect("storing the same image succeeds");
    assert_eq!(
        first, second,
        "pasting the same screenshot twice writes one file"
    );

    // Images are files beside the database, not rows, so the database stays
    // small and the bytes ride the settings backup.
    let image_dir = storage.note_images_dir().join(&connection.id);
    assert!(image_dir.is_dir(), "the Connection gets a note image directory");
    assert_eq!(
        fs::read_dir(&image_dir).expect("image dir lists").count(),
        1,
        "the deduplicated image is stored once on disk"
    );

    let fetched = storage
        .get_note_asset(first.clone())
        .expect("asset lookup succeeds")
        .expect("asset exists");
    assert_eq!(fetched.bytes, png);
    assert_eq!(fetched.mime_type, "image/png");

    // Images can be pasted before the first save, but storing one must not bind
    // a note. Save is the only operation that creates the owning row.
    assert!(
        storage
            .get_connection_note(connection.id.clone())
            .expect("note lookup succeeds")
            .is_none(),
        "storing an image leaves the Connection noteless until save"
    );

    let other = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x02];
    let orphan = storage
        .put_note_asset(connection.id.clone(), "image/png".to_string(), other)
        .expect("storing a second image succeeds");
    let pruned = storage
        .prune_note_assets(connection.id.clone(), vec![first.clone()])
        .expect("pruning succeeds");
    assert_eq!(pruned, 1, "an image dropped during editing is pruned");
    assert!(
        storage
            .get_note_asset(orphan)
            .expect("asset lookup succeeds")
            .is_none()
    );
    assert!(
        storage
            .get_note_asset(first.clone())
            .expect("asset lookup succeeds")
            .is_some(),
        "a still-referenced image survives pruning"
    );

    storage
        .delete_connection_note(connection.id.clone())
        .expect("deleting the note succeeds");
    assert!(
        !image_dir.exists(),
        "deleting a note removes its image directory"
    );
    assert!(
        storage
            .get_note_asset(first)
            .expect("asset lookup succeeds")
            .is_none()
    );

    let _ = fs::remove_file(db_path);
}

#[test]
fn note_image_ids_cannot_escape_the_note_image_directory() {
    let db_path = temp_db_path("connection-note-image-traversal");
    let storage = Storage::open(db_path.clone()).expect("storage opens");

    // Asset ids come out of note HTML, which the user can edit, so a traversal
    // attempt must never resolve to a readable file outside the image root.
    for hostile in [
        "../../etc/passwd",
        "conn/../../secret.png",
        "conn/..%2Fsecret.png",
        "no-slash.png",
        "./aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.png",
        "conn/not-a-content-hash.png",
        "conn/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.svg",
    ] {
        let resolved = storage.get_note_asset(hostile.to_string());
        assert!(
            resolved.is_err() || resolved.expect("lookup resolves").is_none(),
            "{hostile} must not resolve to a readable file"
        );
    }

    let _ = fs::remove_file(db_path);
}

#[test]
fn deleting_a_connection_cascades_its_note() {
    let db_path = temp_db_path("connection-note-cascade");
    let storage = Storage::open(db_path.clone()).expect("storage opens");
    let connection = create_test_ssh_connection(&storage, "app-01", "10.0.0.7", None);
    storage
        .save_connection_note(connection.id.clone(), "<p>keep</p>".to_string())
        .expect("saving binds the note");
    storage
        .put_note_asset(
            connection.id.clone(),
            "image/png".to_string(),
            vec![0x89, 0x50, 0x4E, 0x47],
        )
        .expect("storing an image succeeds");
    let image_dir = storage.note_images_dir().join(&connection.id);
    assert!(image_dir.is_dir());

    storage
        .delete_connection(connection.id.clone())
        .expect("deleting the Connection succeeds");

    assert!(
        !image_dir.exists(),
        "a deleted Connection must not leave orphaned note images"
    );

    assert!(
        storage
            .get_connection_note(connection.id.clone())
            .expect("note lookup succeeds")
            .is_none(),
        "a deleted Connection must not leave an orphaned note"
    );

    // A note may only bind to a Connection that exists, so a stale editor
    // cannot resurrect the row after the Connection is gone.
    assert!(
        storage
            .save_connection_note(connection.id, "<p>stale</p>".to_string())
            .is_err(),
        "saving a note for a deleted Connection is rejected"
    );

    let _ = fs::remove_file(db_path);
}

#[test]
fn note_images_survive_a_settings_export_and_import_round_trip() {
    // Note images are files rather than rows, so they must be carried by the
    // settings bundle explicitly; a round trip is what proves it.
    let source_path = temp_db_path("note-image-backup-source");
    let export_path = temp_db_path("note-image-backup-export").with_extension("kkbackup");
    let png = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x07];
    let asset_id;
    {
        let storage = Storage::open(source_path.clone()).expect("source storage opens");
        let connection = create_test_ssh_connection(&storage, "web-01", "10.0.0.8", None);
        storage
            .save_connection_note(connection.id.clone(), "<p>vm dir: /srv/vm</p>".to_string())
            .expect("saving binds the note");
        asset_id = storage
            .put_note_asset(connection.id.clone(), "image/png".to_string(), png.clone())
            .expect("storing an image succeeds");
        storage
            .export_database(export_path.clone())
            .expect("settings export succeeds");
    }

    let target_path = temp_db_path("note-image-backup-target");
    let target = Storage::open(target_path.clone()).expect("target storage opens");
    target
        .import_database_zip(export_path.clone())
        .expect("settings import succeeds");

    let restored = target
        .get_note_asset(asset_id.clone())
        .expect("asset lookup succeeds")
        .expect("the imported bundle restored the note image");
    assert_eq!(restored.bytes, png, "note image bytes survive the round trip");
    assert_eq!(restored.mime_type, "image/png");

    let (connection_id, _) = asset_id.split_once('/').expect("asset id has a connection");
    let note = target
        .get_connection_note(connection_id.to_string())
        .expect("note lookup succeeds")
        .expect("the note itself survived");
    assert_eq!(note.content_html, "<p>vm dir: /srv/vm</p>");

    let _ = fs::remove_file(source_path);
    let _ = fs::remove_file(target_path);
    let _ = fs::remove_file(export_path);
}

#[test]
fn vnc_startup_fullscreen_survives_database_reopen_and_can_be_disabled() {
    let path = temp_db_path("vnc-startup-fullscreen");
    let storage = Storage::open(path.clone()).expect("storage opens");
    let mut settings = storage.vnc_settings().expect("VNC settings load");
    assert!(!settings.open_in_fullscreen);
    settings.open_in_fullscreen = true;
    storage.update_vnc_settings(settings).expect("fullscreen default enabled");
    drop(storage);

    let storage = Storage::open(path.clone()).expect("storage reopens");
    let mut settings = storage.vnc_settings().expect("saved fullscreen default loads");
    assert!(settings.open_in_fullscreen);
    settings.open_in_fullscreen = false;
    storage.update_vnc_settings(settings).expect("fullscreen default disabled");
    drop(storage);

    let storage = Storage::open(path).expect("storage reopens again");
    assert!(!storage.vnc_settings().expect("disabled default loads").open_in_fullscreen);
}

#[test]
fn vnc_startup_fullscreen_options_preserve_explicit_values_and_group_inheritance() {
    let legacy: VncConnectionOptions = serde_json::from_str(r#"{"inheritDefaults":false}"#)
        .expect("legacy VNC options deserialize");
    let legacy = normalize_vnc_connection_options(Some(legacy), "vnc")
        .expect("legacy options normalize").expect("VNC options remain");
    assert!(legacy.open_in_fullscreen.is_none());

    for enabled in [false, true] {
        let options: VncConnectionOptions = serde_json::from_value(serde_json::json!({
            "inheritDefaults": false,
            "openInFullscreen": enabled,
        })).expect("explicit VNC options deserialize");
        let options = normalize_vnc_connection_options(Some(options), "vnc")
            .expect("explicit options normalize").expect("VNC options remain");
        assert_eq!(options.open_in_fullscreen, Some(enabled));
        assert_eq!(serde_json::to_value(options).unwrap()["openInFullscreen"], enabled);
    }

    let inherited: VncConnectionOptions = serde_json::from_str(
        r#"{"inheritDefaults":true,"openInFullscreen":true}"#,
    ).expect("inherited VNC options deserialize");
    let inherited = normalize_vnc_connection_options(Some(inherited), "vnc")
        .expect("inherited options normalize").expect("VNC options remain");
    assert!(inherited.inherit_defaults);
    assert!(inherited.open_in_fullscreen.is_none());
}

#[test]
fn vnc_startup_fullscreen_legacy_settings_default_off() {
    let settings: VncSettings = serde_json::from_str("{}").expect("legacy defaults load");
    assert!(!settings.open_in_fullscreen);
}
