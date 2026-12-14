use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use naxios_core::{normalize_repo_path, redact_sensitive, CoreError, CoreResult};
use rusqlite::{params, Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::Storage;

pub const CURRENT_SCHEMA_VERSION: i64 = 3;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SprintReconciliation {
    pub project_id: String,
    pub previous_active_sprint_id: Option<String>,
    pub reconciled_active_sprint_id: Option<String>,
    pub had_multiple_active_flags: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SharedRepoGroup {
    pub normalized_repo_path: String,
    pub project_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StorageDiagnostic {
    pub schema_version: i64,
    pub integrity_ok: bool,
    pub integrity_message: String,
    pub project_count: i64,
    pub sprint_count: i64,
    pub issue_count: i64,
    pub approval_count: i64,
    pub audit_count: i64,
    pub active_sprint_mismatches: Vec<String>,
    pub shared_repo_groups: Vec<SharedRepoGroup>,
}

static REPO_LOCKS: OnceLock<Mutex<HashMap<String, Arc<Mutex<()>>>>> = OnceLock::new();

/// Acquire a process-wide mutex keyed by normalized repository path so two projects
/// pointing to the same Windows directory (even with different casing/separators)
/// serialize Git mutations against the same lock.
pub fn repo_mutex_for(repo_path: &str) -> Arc<Mutex<()>> {
    let key = normalize_repo_path(repo_path);
    let table = REPO_LOCKS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = table.lock().unwrap();
    guard
        .entry(key)
        .or_insert_with(|| Arc::new(Mutex::new(())))
        .clone()
}

pub fn with_repo_lock<T>(repo_path: &str, f: impl FnOnce() -> CoreResult<T>) -> CoreResult<T> {
    let lock = repo_mutex_for(repo_path);
    let _guard = lock
        .lock()
        .map_err(|_| CoreError::Storage("Repository lock poisoned".into()))?;
    f()
}

fn has_column(conn: &Connection, table: &str, col: &str) -> CoreResult<bool> {
    let sql = format!("PRAGMA table_info({table})");
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| CoreError::Storage(e.to_string()))?;
    let rows = stmt
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|e| CoreError::Storage(e.to_string()))?;
    for r in rows {
        if r.map_err(|e| CoreError::Storage(e.to_string()))? == col {
            return Ok(true);
        }
    }
    Ok(false)
}

impl Storage {
    pub(crate) fn run_versioned_migrations(&self, is_file_backed: bool) -> CoreResult<()> {
        let err = |e: rusqlite::Error| CoreError::Storage(e.to_string());
        self.conn
            .execute_batch("PRAGMA foreign_keys = ON; PRAGMA busy_timeout = 5000;")
            .map_err(err)?;
        if is_file_backed {
            let _ = self.conn.execute_batch("PRAGMA journal_mode = WAL;");
        }

        self.conn
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS schema_migrations (
                    version INTEGER PRIMARY KEY,
                    name TEXT NOT NULL,
                    applied_at INTEGER NOT NULL
                );",
            )
            .map_err(err)?;

        let current: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
                [],
                |row| row.get(0),
            )
            .map_err(err)?;

        if current < 1 {
            let tx = self.conn.unchecked_transaction().map_err(err)?;
            tx.execute_batch(
                "
                CREATE TABLE IF NOT EXISTS workspaces (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    avatar_letter TEXT NOT NULL,
                    kind TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS projects (
                    id TEXT PRIMARY KEY,
                    workspace_id TEXT NOT NULL,
                    project_key TEXT NOT NULL,
                    name TEXT NOT NULL,
                    slug TEXT NOT NULL,
                    description TEXT NOT NULL,
                    repo_path TEXT,
                    default_branch TEXT NOT NULL,
                    active_sprint_id TEXT
                );

                CREATE TABLE IF NOT EXISTS sprints (
                    id TEXT PRIMARY KEY,
                    project_id TEXT NOT NULL,
                    name TEXT NOT NULL,
                    date_range TEXT NOT NULL,
                    goal TEXT NOT NULL,
                    active INTEGER NOT NULL DEFAULT 0
                );

                CREATE TABLE IF NOT EXISTS issues (
                    id TEXT PRIMARY KEY,
                    project_id TEXT NOT NULL,
                    sprint_id TEXT,
                    title TEXT NOT NULL,
                    description TEXT NOT NULL,
                    status TEXT NOT NULL,
                    priority TEXT NOT NULL,
                    difficulty TEXT NOT NULL,
                    estimate_hours INTEGER NOT NULL,
                    assignee TEXT NOT NULL,
                    epic TEXT,
                    branch TEXT,
                    agent TEXT,
                    labels_json TEXT NOT NULL,
                    criteria_json TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS activity_events (
                    seq INTEGER PRIMARY KEY AUTOINCREMENT,
                    id TEXT UNIQUE NOT NULL,
                    project_id TEXT NOT NULL,
                    time_label TEXT NOT NULL,
                    kind TEXT NOT NULL,
                    summary TEXT NOT NULL,
                    source TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS documents (
                    id TEXT PRIMARY KEY,
                    project_id TEXT NOT NULL,
                    title TEXT NOT NULL,
                    category TEXT NOT NULL,
                    content TEXT NOT NULL,
                    updated_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS mcp_clients (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    initials TEXT NOT NULL,
                    mode_label TEXT NOT NULL,
                    connected INTEGER NOT NULL DEFAULT 1,
                    permissions_json TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS approval_requests (
                    id TEXT PRIMARY KEY,
                    client_id TEXT NOT NULL,
                    client_name TEXT NOT NULL,
                    action TEXT NOT NULL,
                    target TEXT NOT NULL,
                    reason TEXT NOT NULL,
                    created_at TEXT NOT NULL,
                    status TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS audit_log (
                    seq INTEGER PRIMARY KEY AUTOINCREMENT,
                    id TEXT UNIQUE NOT NULL,
                    time_label TEXT NOT NULL,
                    action TEXT NOT NULL,
                    target TEXT NOT NULL,
                    client_name TEXT NOT NULL,
                    result TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS issue_comments (
                    seq INTEGER PRIMARY KEY AUTOINCREMENT,
                    id TEXT UNIQUE NOT NULL,
                    issue_id TEXT NOT NULL,
                    author TEXT NOT NULL,
                    body TEXT NOT NULL,
                    created_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS pre_push_checks (
                    id TEXT PRIMARY KEY,
                    project_id TEXT NOT NULL,
                    name TEXT NOT NULL,
                    command TEXT NOT NULL,
                    enabled INTEGER NOT NULL DEFAULT 1,
                    required_before_push INTEGER NOT NULL DEFAULT 1,
                    last_status TEXT NOT NULL DEFAULT 'idle',
                    last_output TEXT NOT NULL DEFAULT ''
                );

                CREATE TABLE IF NOT EXISTS issue_spending(
                    project TEXT NOT NULL,
                    issue TEXT NOT NULL,
                    cap INTEGER NOT NULL DEFAULT 0,
                    used INTEGER NOT NULL DEFAULT 0,
                    PRIMARY KEY(project,issue)
                );

                CREATE TABLE IF NOT EXISTS issue_touch(id TEXT PRIMARY KEY, stamp INTEGER NOT NULL);

                CREATE TRIGGER IF NOT EXISTS nx_new AFTER INSERT ON issues BEGIN
                    INSERT INTO issue_touch VALUES(new.id,unixepoch()) ON CONFLICT(id) DO UPDATE SET stamp=excluded.stamp;
                END;

                CREATE TRIGGER IF NOT EXISTS nx_changed AFTER UPDATE ON issues
                WHEN old.status IS NOT new.status OR old.title IS NOT new.title OR old.description IS NOT new.description
                    OR old.assignee IS NOT new.assignee OR old.criteria_json IS NOT new.criteria_json OR old.sprint_id IS NOT new.sprint_id
                    OR old.branch IS NOT new.branch OR old.labels_json IS NOT new.labels_json OR old.priority IS NOT new.priority
                    OR old.agent IS NOT new.agent OR old.estimate_hours IS NOT new.estimate_hours
                BEGIN
                    INSERT INTO issue_touch VALUES(new.id,unixepoch()) ON CONFLICT(id) DO UPDATE SET stamp=excluded.stamp;
                END;

                CREATE TRIGGER IF NOT EXISTS nx_comment AFTER INSERT ON issue_comments BEGIN
                    INSERT INTO issue_touch VALUES(new.issue_id,unixepoch()) ON CONFLICT(id) DO UPDATE SET stamp=excluded.stamp;
                END;

                CREATE TRIGGER IF NOT EXISTS nx_removed AFTER DELETE ON issues BEGIN
                    DELETE FROM issue_touch WHERE id=old.id;
                END;

                CREATE TABLE IF NOT EXISTS local_routes (
                    project TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                    operation TEXT NOT NULL,
                    provider TEXT NOT NULL,
                    port INTEGER NOT NULL,
                    model TEXT NOT NULL,
                    allow_mcp INTEGER NOT NULL DEFAULT 0,
                    PRIMARY KEY(project,operation)
                );
                ",
            )
            .map_err(err)?;
            tx.execute(
                "INSERT INTO schema_migrations (version, name, applied_at) VALUES (1, 'base_schema', unixepoch())",
                [],
            )
            .map_err(err)?;
            tx.commit().map_err(err)?;
        }

        self.migrate_runs()?;

        if current < 2 {
            let tx = self.conn.unchecked_transaction().map_err(err)?;
            if !has_column(&tx, "issues", "github_issue_number")? {
                tx.execute("ALTER TABLE issues ADD COLUMN github_issue_number INTEGER", [])
                    .map_err(err)?;
            }
            if !has_column(&tx, "issues", "github_url")? {
                tx.execute("ALTER TABLE issues ADD COLUMN github_url TEXT", [])
                    .map_err(err)?;
            }
            tx.execute(
                "INSERT INTO schema_migrations (version, name, applied_at) VALUES (2, 'issue_github_links', unixepoch())",
                [],
            )
            .map_err(err)?;
            tx.commit().map_err(err)?;
        }

        if current < 3 {
            let tx = self.conn.unchecked_transaction().map_err(err)?;
            for (col, ddl) in [
                ("project_id", "ALTER TABLE approval_requests ADD COLUMN project_id TEXT"),
                ("args_hash", "ALTER TABLE approval_requests ADD COLUMN args_hash TEXT"),
                ("revision", "ALTER TABLE approval_requests ADD COLUMN revision TEXT"),
                ("expires_at", "ALTER TABLE approval_requests ADD COLUMN expires_at INTEGER"),
                ("consumed_at", "ALTER TABLE approval_requests ADD COLUMN consumed_at INTEGER"),
            ] {
                if !has_column(&tx, "approval_requests", col)? {
                    tx.execute(ddl, []).map_err(err)?;
                }
            }
            tx.execute_batch(
                "CREATE TABLE IF NOT EXISTS idempotency_keys (
                    scope TEXT NOT NULL,
                    key TEXT NOT NULL,
                    response_json TEXT NOT NULL,
                    created_at INTEGER NOT NULL,
                    PRIMARY KEY(scope, key)
                );",
            )
            .map_err(err)?;
            tx.execute(
                "INSERT INTO schema_migrations (version, name, applied_at) VALUES (3, 'bound_approvals_and_idempotency', unixepoch())",
                [],
            )
            .map_err(err)?;
            tx.commit().map_err(err)?;
        }

        self.conn
            .execute_batch(&format!("PRAGMA user_version = {CURRENT_SCHEMA_VERSION};"))
            .map_err(err)?;
        Ok(())
    }

    pub fn schema_version(&self) -> CoreResult<i64> {
        self.conn
            .query_row(
                "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
                [],
                |row| row.get(0),
            )
            .map_err(|e| CoreError::Storage(e.to_string()))
    }

    /// Create a consistent standalone SQLite backup using `VACUUM INTO` via a temp file
    /// so an existing backup is never destroyed if `VACUUM INTO` fails.
    pub fn backup_to(&self, dest: impl AsRef<Path>) -> CoreResult<PathBuf> {
        let dest_path = dest.as_ref().to_path_buf();
        if let Some(parent) = dest_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| CoreError::Storage(format!("Could not create backup dir: {e}")))?;
            }
        }
        let tmp_path = dest_path.with_extension(format!("bak-{}.tmp", uuid::Uuid::new_v4()));
        let escaped = tmp_path.to_string_lossy().replace('\'', "''");
        if let Err(e) = self.conn.execute_batch(&format!("VACUUM INTO '{escaped}';")) {
            let _ = std::fs::remove_file(&tmp_path);
            return Err(CoreError::Storage(format!("Backup failed: {e}")));
        }
        if dest_path.exists() {
            std::fs::remove_file(&dest_path)
                .map_err(|e| CoreError::Storage(format!("Could not replace backup file: {e}")))?;
        }
        std::fs::rename(&tmp_path, &dest_path)
            .map_err(|e| CoreError::Storage(format!("Could not finalize backup file: {e}")))?;
        Ok(dest_path)
    }

    /// Verify backup integrity before atomically restoring it over `target`.
    /// Never overwrites `target` if the backup is missing or corrupt.
    pub fn restore_from(
        backup_path: impl AsRef<Path>,
        target_path: impl AsRef<Path>,
    ) -> CoreResult<()> {
        let backup = backup_path.as_ref();
        let target = target_path.as_ref();
        if !backup.is_file() {
            return Err(CoreError::NotFound(format!(
                "Backup file not found: {}",
                backup.display()
            )));
        }
        let check_conn = Connection::open_with_flags(backup, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|e| CoreError::Storage(format!("Backup unreadable: {e}")))?;
        let integrity: String = check_conn
            .query_row("PRAGMA integrity_check", [], |row| row.get(0))
            .map_err(|e| CoreError::Storage(format!("Backup integrity check failed: {e}")))?;
        if integrity != "ok" {
            return Err(CoreError::Storage(format!(
                "Backup failed integrity check: {integrity}"
            )));
        }
        let has_projects: i64 = check_conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='projects'",
                [],
                |row| row.get(0),
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        if has_projects == 0 {
            return Err(CoreError::Storage(
                "Backup does not contain Naxios schema".into(),
            ));
        }
        drop(check_conn);

        if let Some(parent) = target.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| CoreError::Storage(e.to_string()))?;
            }
        }
        let staged = target.with_extension("restore.tmp");
        std::fs::copy(backup, &staged)
            .map_err(|e| CoreError::Storage(format!("Failed to stage restore: {e}")))?;
        if target.exists() {
            let safety = target.with_extension("pre-restore.bak");
            let _ = std::fs::copy(target, &safety);
            // Remove WAL/SHM sidecars so SQLite does not replay old WAL frames onto the restored DB.
            let _ = std::fs::remove_file(format!("{}-wal", target.display()));
            let _ = std::fs::remove_file(format!("{}-shm", target.display()));
        }
        std::fs::rename(&staged, target)
            .map_err(|e| CoreError::Storage(format!("Failed to swap restored DB: {e}")))?;

        // Verify restored DB opens cleanly offline.
        let _reopened = Storage::open(target)?;
        Ok(())
    }

    /// Detect projects sharing the same normalized repository path (without mutating anything).
    pub fn shared_repo_groups(&self) -> CoreResult<Vec<SharedRepoGroup>> {
        let projects = self.list_projects(None)?;
        let mut by_path: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for p in projects {
            if let Some(rp) = p.repo_path.as_deref() {
                let norm = normalize_repo_path(rp);
                if !norm.is_empty() {
                    by_path.entry(norm).or_default().push(p.id);
                }
            }
        }
        Ok(by_path
            .into_iter()
            .filter(|(_, ids)| ids.len() > 1)
            .map(|(normalized_repo_path, project_ids)| SharedRepoGroup {
                normalized_repo_path,
                project_ids,
            })
            .collect())
    }

    /// Reconcile `projects.active_sprint_id` and `sprints.active` so every project has
    /// at most one active sprint and both sources of truth agree. Never deletes any sprint or issue.
    pub fn reconcile_active_sprints(&self) -> CoreResult<Vec<SprintReconciliation>> {
        let err = |e: rusqlite::Error| CoreError::Storage(e.to_string());
        let projects = self.list_projects(None)?;
        let mut results = Vec::new();
        let tx = self.conn.unchecked_transaction().map_err(err)?;
        for project in projects {
            let sprints = self.list_sprints(&project.id)?;
            let active_flagged: Vec<&naxios_core::Sprint> =
                sprints.iter().filter(|s| s.active).collect();
            let current_valid = project
                .active_sprint_id
                .as_deref()
                .and_then(|aid| sprints.iter().find(|s| s.id == aid))
                .map(|s| s.id.clone());

            // Prefer an explicitly active-flagged sprint (last one if multiple, e.g. newer Sprint 01),
            // otherwise keep valid active_sprint_id, otherwise None.
            let chosen = active_flagged
                .last()
                .map(|s| s.id.clone())
                .or(current_valid);

            let had_multiple = active_flagged.len() > 1;
            let mismatch = project.active_sprint_id != chosen
                || had_multiple
                || (chosen.is_some() && active_flagged.is_empty());

            if mismatch {
                if let Some(ref cid) = chosen {
                    tx.execute(
                        "UPDATE sprints SET active = CASE WHEN id = ?1 THEN 1 ELSE 0 END WHERE project_id = ?2",
                        params![cid, project.id],
                    )
                    .map_err(err)?;
                    tx.execute(
                        "UPDATE projects SET active_sprint_id = ?1 WHERE id = ?2",
                        params![cid, project.id],
                    )
                    .map_err(err)?;
                } else {
                    tx.execute(
                        "UPDATE sprints SET active = 0 WHERE project_id = ?1",
                        params![project.id],
                    )
                    .map_err(err)?;
                    tx.execute(
                        "UPDATE projects SET active_sprint_id = NULL WHERE id = ?1",
                        params![project.id],
                    )
                    .map_err(err)?;
                }
                results.push(SprintReconciliation {
                    project_id: project.id,
                    previous_active_sprint_id: project.active_sprint_id,
                    reconciled_active_sprint_id: chosen,
                    had_multiple_active_flags: had_multiple,
                });
            }
        }
        tx.commit().map_err(err)?;
        Ok(results)
    }

    pub fn diagnose(&self) -> CoreResult<StorageDiagnostic> {
        let err = |e: rusqlite::Error| CoreError::Storage(e.to_string());
        let integrity_message: String = self
            .conn
            .query_row("PRAGMA integrity_check", [], |row| row.get(0))
            .map_err(err)?;
        let count = |table: &str| -> CoreResult<i64> {
            self.conn
                .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| row.get(0))
                .map_err(err)
        };
        let mut mismatches = Vec::new();
        for p in self.list_projects(None)? {
            let sprints = self.list_sprints(&p.id)?;
            let active_ids: Vec<String> = sprints
                .iter()
                .filter(|s| s.active)
                .map(|s| s.id.clone())
                .collect();
            let expected = match active_ids.as_slice() {
                [] => None,
                [single] => Some(single.clone()),
                _ => {
                    mismatches.push(format!(
                        "{}: multiple active sprints {:?}",
                        p.id, active_ids
                    ));
                    continue;
                }
            };
            if p.active_sprint_id != expected {
                mismatches.push(format!(
                    "{}: active_sprint_id={:?} vs sprints.active={:?}",
                    p.id, p.active_sprint_id, expected
                ));
            }
        }
        Ok(StorageDiagnostic {
            schema_version: self.schema_version()?,
            integrity_ok: integrity_message == "ok",
            integrity_message,
            project_count: count("projects")?,
            sprint_count: count("sprints")?,
            issue_count: count("issues")?,
            approval_count: count("approval_requests")?,
            audit_count: count("audit_log")?,
            active_sprint_mismatches: mismatches,
            shared_repo_groups: self.shared_repo_groups()?,
        })
    }

    /// Export a redacted diagnostic bundle safe to attach to bug reports or PRs.
    /// Strips private filesystem directories and redacts any credential-like strings.
    pub fn export_redacted(&self) -> CoreResult<Value> {
        let mut diag = self.diagnose()?;
        for group in &mut diag.shared_repo_groups {
            let basename = Path::new(&group.normalized_repo_path)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "[redacted]".into());
            group.normalized_repo_path = format!("<redacted>/{basename}");
        }
        let projects: Vec<Value> = self
            .list_projects(None)?
            .into_iter()
            .map(|p| {
                let repo_basename = p.repo_path.as_deref().and_then(|rp| {
                    Path::new(rp)
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                });
                json!({
                    "id": p.id,
                    "key": p.key,
                    "name": redact_sensitive(&p.name),
                    "repo_basename": repo_basename,
                    "default_branch": p.default_branch,
                    "active_sprint_id": p.active_sprint_id,
                })
            })
            .collect();
        let audit: Vec<Value> = self
            .list_audit_log(100)?
            .into_iter()
            .map(|a| {
                json!({
                    "time_label": a.time_label,
                    "action": redact_sensitive(&a.action),
                    "target": redact_sensitive(&a.target),
                    "client_name": a.client_name,
                    "result": a.result.as_str(),
                })
            })
            .collect();
        Ok(json!({
            "diagnostic": diag,
            "projects": projects,
            "recent_audit": audit,
        }))
    }

    pub fn get_idempotent_response(&self, scope: &str, key: &str) -> CoreResult<Option<Value>> {
        let res = self.conn.query_row(
            "SELECT response_json FROM idempotency_keys WHERE scope = ?1 AND key = ?2",
            params![scope, key],
            |row| row.get::<_, String>(0),
        );
        match res {
            Ok(raw) => Ok(Some(
                serde_json::from_str(&raw)
                    .map_err(|e| CoreError::Storage(format!("Corrupt idempotency record: {e}")))?,
            )),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(CoreError::Storage(e.to_string())),
        }
    }

    pub fn save_idempotent_response(
        &self,
        scope: &str,
        key: &str,
        response: &Value,
    ) -> CoreResult<()> {
        let raw = serde_json::to_string(response).map_err(|e| CoreError::Storage(e.to_string()))?;
        self.conn
            .execute(
                "INSERT OR IGNORE INTO idempotency_keys (scope, key, response_json, created_at)
                 VALUES (?1, ?2, ?3, unixepoch())",
                params![scope, key, raw],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(())
    }
}
