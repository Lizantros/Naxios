mod seed;
mod plans;
mod spending;
mod runs;
mod local_routes;
mod reliability;
pub use local_routes::LocalRoute;
pub use reliability::{
    repo_mutex_for, with_repo_lock, SharedRepoGroup, SprintReconciliation, StorageDiagnostic,
    CURRENT_SCHEMA_VERSION,
};

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use chrono::Local;
use naxios_core::*;
use rusqlite::{params, Connection};

pub struct Storage {
    conn: Connection,
}

impl Storage {
    pub fn default_db_path() -> PathBuf {
        let base = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("."));
        let dir = base.join("Naxios");
        let _ = std::fs::create_dir_all(&dir);
        dir.join("naxios.db")
    }

    pub fn open_default() -> CoreResult<Self> {
        Self::open(Self::default_db_path())
    }

    pub fn open(path: impl AsRef<Path>) -> CoreResult<Self> {
        let conn = Connection::open(path).map_err(|e| CoreError::Storage(e.to_string()))?;
        let storage = Self { conn };
        storage.run_versioned_migrations(true)?;
        storage.seed_if_empty()?;
        Ok(storage)
    }

    pub fn open_in_memory() -> CoreResult<Self> {
        let conn = Connection::open_in_memory().map_err(|e| CoreError::Storage(e.to_string()))?;
        let storage = Self { conn };
        storage.run_versioned_migrations(false)?;
        storage.seed_if_empty()?;
        Ok(storage)
    }

    fn seed_if_empty(&self) -> CoreResult<()> {
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM workspaces", [], |row| row.get(0))
            .map_err(|e| CoreError::Storage(e.to_string()))?;

        if count == 0 {
            seed::seed_initial_data(self)?;
        }
        Ok(())
    }

    // ---- Workspaces ----

    pub fn list_workspaces(&self) -> CoreResult<Vec<Workspace>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, avatar_letter, kind FROM workspaces ORDER BY rowid ASC")
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map([], |row| {
                let kind_str: String = row.get(3)?;
                Ok(Workspace {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    avatar_letter: row.get(2)?,
                    kind: if kind_str == "professional" {
                        WorkspaceKind::Professional
                    } else {
                        WorkspaceKind::Personal
                    },
                })
            })
            .map_err(|e| CoreError::Storage(e.to_string()))?;

        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| CoreError::Storage(e.to_string()))
    }

    pub fn upsert_workspace(&self, ws: &Workspace) -> CoreResult<()> {
        let kind = match ws.kind {
            WorkspaceKind::Personal => "personal",
            WorkspaceKind::Professional => "professional",
        };
        self.conn
            .execute(
                "INSERT OR REPLACE INTO workspaces (id, name, avatar_letter, kind) VALUES (?1, ?2, ?3, ?4)",
                params![ws.id, ws.name, ws.avatar_letter, kind],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(())
    }

    // ---- Projects ----

    pub fn list_projects(&self, workspace_id: Option<&str>) -> CoreResult<Vec<Project>> {
        let mut projects = Vec::new();
        let sql = if workspace_id.is_some() {
            "SELECT id, workspace_id, project_key, name, slug, description, repo_path, default_branch, active_sprint_id FROM projects WHERE workspace_id = ?1 ORDER BY rowid ASC"
        } else {
            "SELECT id, workspace_id, project_key, name, slug, description, repo_path, default_branch, active_sprint_id FROM projects ORDER BY rowid ASC"
        };
        let mut stmt = self
            .conn
            .prepare(sql)
            .map_err(|e| CoreError::Storage(e.to_string()))?;

        let map_row = |row: &rusqlite::Row<'_>| -> rusqlite::Result<Project> {
            Ok(Project {
                id: row.get(0)?,
                workspace_id: row.get(1)?,
                key: row.get(2)?,
                name: row.get(3)?,
                slug: row.get(4)?,
                description: row.get(5)?,
                repo_path: row.get(6)?,
                default_branch: row.get(7)?,
                active_sprint_id: row.get(8)?,
            })
        };

        if let Some(ws_id) = workspace_id {
            let rows = stmt
                .query_map(params![ws_id], map_row)
                .map_err(|e| CoreError::Storage(e.to_string()))?;
            for r in rows {
                projects.push(r.map_err(|e| CoreError::Storage(e.to_string()))?);
            }
        } else {
            let rows = stmt
                .query_map([], map_row)
                .map_err(|e| CoreError::Storage(e.to_string()))?;
            for r in rows {
                projects.push(r.map_err(|e| CoreError::Storage(e.to_string()))?);
            }
        }
        Ok(projects)
    }

    pub fn upsert_project(&self, p: &Project) -> CoreResult<()> {
        // Use ON CONFLICT DO UPDATE (never INSERT OR REPLACE) so ON DELETE CASCADE
        // on child tables such as `local_routes` is never triggered on project edits.
        self.conn
            .execute(
                "INSERT INTO projects (id, workspace_id, project_key, name, slug, description, repo_path, default_branch, active_sprint_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT(id) DO UPDATE SET
                    workspace_id = excluded.workspace_id,
                    project_key = excluded.project_key,
                    name = excluded.name,
                    slug = excluded.slug,
                    description = excluded.description,
                    repo_path = excluded.repo_path,
                    default_branch = excluded.default_branch,
                    active_sprint_id = excluded.active_sprint_id",
                params![
                    p.id,
                    p.workspace_id,
                    p.key,
                    p.name,
                    p.slug,
                    p.description,
                    p.repo_path,
                    p.default_branch,
                    p.active_sprint_id
                ],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn attach_repository(&self, project_id: &str, repo_path: &str) -> CoreResult<()> {
        self.conn
            .execute(
                "UPDATE projects SET repo_path = ?1 WHERE id = ?2",
                params![repo_path, project_id],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn delete_project(&self, project_id: &str) -> CoreResult<()> {
        let err = |e: rusqlite::Error| CoreError::Storage(e.to_string());
        self.conn.execute_batch("BEGIN IMMEDIATE").map_err(err)?;
        let res = (|| -> CoreResult<()> {
            self.conn
                .execute(
                    "DELETE FROM issue_comments WHERE issue_id IN (SELECT id FROM issues WHERE project_id = ?1)",
                    params![project_id],
                )
                .map_err(err)?;
            self.conn
                .execute("DELETE FROM issues WHERE project_id = ?1", params![project_id])
                .map_err(err)?;
            self.conn
                .execute("DELETE FROM sprints WHERE project_id = ?1", params![project_id])
                .map_err(err)?;
            self.conn
                .execute("DELETE FROM activity_events WHERE project_id = ?1", params![project_id])
                .map_err(err)?;
            self.conn
                .execute("DELETE FROM documents WHERE project_id = ?1", params![project_id])
                .map_err(err)?;
            self.conn
                .execute("DELETE FROM pre_push_checks WHERE project_id = ?1", params![project_id])
                .map_err(err)?;
            self.conn
                .execute("DELETE FROM issue_spending WHERE project = ?1", params![project_id])
                .map_err(err)?;
            self.conn
                .execute("DELETE FROM agent_runs WHERE project = ?1", params![project_id])
                .map_err(err)?;
            self.conn
                .execute("DELETE FROM approval_requests WHERE project_id = ?1", params![project_id])
                .map_err(err)?;
            self.conn
                .execute(
                    "DELETE FROM idempotency_keys WHERE scope LIKE ?1",
                    params![format!("%:{project_id}")],
                )
                .map_err(err)?;
            self.conn
                .execute("DELETE FROM projects WHERE id = ?1", params![project_id])
                .map_err(err)?;
            Ok(())
        })();
        match res {
            Ok(()) => self.conn.execute_batch("COMMIT").map_err(err),
            Err(e) => {
                let _ = self.conn.execute_batch("ROLLBACK");
                Err(e)
            }
        }
    }

    // ---- Sprints ----

    /// SQLite changes this value when another connection (including MCP) commits.
    pub fn external_revision(&self) -> CoreResult<i64> {
        self.conn.query_row("PRAGMA data_version", [], |row| row.get(0))
            .map_err(|e| CoreError::Storage(e.to_string()))
    }

    pub fn list_sprints(&self, project_id: &str) -> CoreResult<Vec<Sprint>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, project_id, name, date_range, goal, active FROM sprints WHERE project_id = ?1 ORDER BY rowid ASC")
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map(params![project_id], |row| {
                Ok(Sprint {
                    id: row.get(0)?,
                    project_id: row.get(1)?,
                    name: row.get(2)?,
                    date_range: row.get(3)?,
                    goal: row.get(4)?,
                    active: row.get::<_, i64>(5)? != 0,
                })
            })
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| CoreError::Storage(e.to_string()))
    }

    pub fn upsert_sprint(&self, s: &Sprint) -> CoreResult<()> {
        let err = |e: rusqlite::Error| CoreError::Storage(e.to_string());
        self.conn
            .execute_batch("SAVEPOINT nx_upsert_sprint")
            .map_err(err)?;
        let res = (|| -> CoreResult<()> {
            let existing_owner: Option<String> = self
                .conn
                .query_row(
                    "SELECT project_id FROM sprints WHERE id = ?1",
                    params![s.id],
                    |row| row.get(0),
                )
                .ok();
            if let Some(ref owner) = existing_owner {
                if owner != &s.project_id {
                    return Err(CoreError::InvalidInput(format!(
                        "Sprint {} belongs to project {owner}, not {}",
                        s.id, s.project_id
                    )));
                }
            }
            if s.active {
                self.conn
                    .execute(
                        "UPDATE sprints SET active = 0 WHERE project_id = ?1 AND id != ?2",
                        params![s.project_id, s.id],
                    )
                    .map_err(err)?;
            }
            self.conn
                .execute(
                    "INSERT INTO sprints (id, project_id, name, date_range, goal, active)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                     ON CONFLICT(id) DO UPDATE SET
                        name = excluded.name,
                        date_range = excluded.date_range,
                        goal = excluded.goal,
                        active = excluded.active",
                    params![s.id, s.project_id, s.name, s.date_range, s.goal, if s.active { 1 } else { 0 }],
                )
                .map_err(err)?;
            if s.active {
                self.conn
                    .execute(
                        "UPDATE projects SET active_sprint_id = ?1 WHERE id = ?2",
                        params![s.id, s.project_id],
                    )
                    .map_err(err)?;
            } else {
                self.conn
                    .execute(
                        "UPDATE projects SET active_sprint_id = NULL WHERE id = ?1 AND active_sprint_id = ?2",
                        params![s.project_id, s.id],
                    )
                    .map_err(err)?;
            }
            Ok(())
        })();
        match res {
            Ok(()) => self
                .conn
                .execute_batch("RELEASE SAVEPOINT nx_upsert_sprint")
                .map_err(err),
            Err(e) => {
                let _ = self
                    .conn
                    .execute_batch("ROLLBACK TO SAVEPOINT nx_upsert_sprint; RELEASE SAVEPOINT nx_upsert_sprint");
                Err(e)
            }
        }
    }

    pub fn set_active_sprint(&self, project_id: &str, sprint_id: &str) -> CoreResult<()> {
        let err = |e: rusqlite::Error| CoreError::Storage(e.to_string());
        let tx = self.conn.unchecked_transaction().map_err(err)?;
        let owner: Option<String> = tx
            .query_row(
                "SELECT project_id FROM sprints WHERE id = ?1",
                params![sprint_id],
                |row| row.get(0),
            )
            .ok();
        if owner.as_deref() != Some(project_id) {
            return Err(CoreError::InvalidInput(format!(
                "Sprint {sprint_id} does not belong to project {project_id}"
            )));
        }
        tx.execute(
            "UPDATE sprints SET active = CASE WHEN id = ?1 THEN 1 ELSE 0 END WHERE project_id = ?2",
            params![sprint_id, project_id],
        )
        .map_err(err)?;
        tx.execute(
            "UPDATE projects SET active_sprint_id = ?1 WHERE id = ?2",
            params![sprint_id, project_id],
        )
        .map_err(err)?;
        tx.commit().map_err(err)?;
        Ok(())
    }

    pub fn delete_sprint(&self, sprint_id: &str) -> CoreResult<()> {
        let project_id: Option<String> = self
            .conn
            .query_row(
                "SELECT project_id FROM sprints WHERE id = ?1",
                params![sprint_id],
                |row| row.get(0),
            )
            .ok();

        // Safely move issues in this sprint back to Backlog (unassigned)
        self.conn
            .execute(
                "UPDATE issues SET sprint_id = NULL WHERE sprint_id = ?1",
                params![sprint_id],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;

        self.conn
            .execute("DELETE FROM sprints WHERE id = ?1", params![sprint_id])
            .map_err(|e| CoreError::Storage(e.to_string()))?;

        if let Some(pid) = project_id {
            let remaining = self.list_sprints(&pid)?;
            if !remaining.iter().any(|s| s.active) {
                if let Some(first) = remaining.first() {
                    let _ = self.set_active_sprint(&pid, &first.id);
                } else {
                    let _ = self.conn.execute(
                        "UPDATE projects SET active_sprint_id = NULL WHERE id = ?1",
                        params![pid],
                    );
                }
            }
        }
        Ok(())
    }

    // ---- Issues ----

    pub fn list_issues(&self, project_id: &str) -> CoreResult<Vec<Issue>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, project_id, sprint_id, title, description, status, priority, difficulty, estimate_hours, assignee, epic, branch, agent, labels_json, criteria_json, github_issue_number, github_url
                 FROM issues WHERE project_id = ?1 ORDER BY rowid ASC",
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map(params![project_id], |row| {
                let status_s: String = row.get(5)?;
                let priority_s: String = row.get(6)?;
                let diff_s: String = row.get(7)?;
                let labels_json: String = row.get(13)?;
                let criteria_json: String = row.get(14)?;
                let gh_num: Option<i64> = row.get(15)?;
                Ok(Issue {
                    id: row.get(0)?,
                    project_id: row.get(1)?,
                    sprint_id: row.get(2)?,
                    title: row.get(3)?,
                    description: row.get(4)?,
                    status: IssueStatus::from_str_loose(&status_s),
                    priority: Priority::from_str_loose(&priority_s),
                    difficulty: Difficulty::from_str_loose(&diff_s),
                    estimate_hours: row.get::<_, i64>(8)? as u32,
                    assignee: row.get(9)?,
                    epic: row.get(10)?,
                    branch: row.get(11)?,
                    agent: row.get(12)?,
                    labels: serde_json::from_str(&labels_json).unwrap_or_default(),
                    criteria: serde_json::from_str(&criteria_json).unwrap_or_default(),
                    github_issue_number: gh_num.map(|n| n as u64),
                    github_url: row.get(16)?,
                })
            })
            .map_err(|e| CoreError::Storage(e.to_string()))?;

        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| CoreError::Storage(e.to_string()))
    }

    pub fn get_issue(&self, issue_id: &str) -> CoreResult<Issue> {
        self.conn
            .query_row(
                "SELECT id, project_id, sprint_id, title, description, status, priority, difficulty, estimate_hours, assignee, epic, branch, agent, labels_json, criteria_json, github_issue_number, github_url
                 FROM issues WHERE id = ?1",
                params![issue_id],
                |row| {
                    let status_s: String = row.get(5)?;
                    let priority_s: String = row.get(6)?;
                    let diff_s: String = row.get(7)?;
                    let labels_json: String = row.get(13)?;
                    let criteria_json: String = row.get(14)?;
                    let gh_num: Option<i64> = row.get(15)?;
                    Ok(Issue {
                        id: row.get(0)?,
                        project_id: row.get(1)?,
                        sprint_id: row.get(2)?,
                        title: row.get(3)?,
                        description: row.get(4)?,
                        status: IssueStatus::from_str_loose(&status_s),
                        priority: Priority::from_str_loose(&priority_s),
                        difficulty: Difficulty::from_str_loose(&diff_s),
                        estimate_hours: row.get::<_, i64>(8)? as u32,
                        assignee: row.get(9)?,
                        epic: row.get(10)?,
                        branch: row.get(11)?,
                        agent: row.get(12)?,
                        labels: serde_json::from_str(&labels_json).unwrap_or_default(),
                        criteria: serde_json::from_str(&criteria_json).unwrap_or_default(),
                        github_issue_number: gh_num.map(|n| n as u64),
                        github_url: row.get(16)?,
                    })
                },
            )
            .map_err(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => CoreError::NotFound(format!("Issue {issue_id}")),
                other => CoreError::Storage(other.to_string()),
            })
    }

    pub fn upsert_issue(&self, issue: &Issue) -> CoreResult<()> {
        let existing_project: Option<String> = self
            .conn
            .query_row(
                "SELECT project_id FROM issues WHERE id = ?1",
                params![issue.id],
                |row| row.get(0),
            )
            .ok();
        if let Some(ref owner) = existing_project {
            if owner != &issue.project_id {
                return Err(CoreError::InvalidInput(format!(
                    "Issue {} belongs to project {owner}, not {}",
                    issue.id, issue.project_id
                )));
            }
        }
        let labels_json = serde_json::to_string(&issue.labels).unwrap_or_else(|_| "[]".into());
        let criteria_json = serde_json::to_string(&issue.criteria).unwrap_or_else(|_| "[]".into());
        self.conn
            .execute(
                "INSERT INTO issues
                 (id, project_id, sprint_id, title, description, status, priority, difficulty, estimate_hours, assignee, epic, branch, agent, labels_json, criteria_json, github_issue_number, github_url)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)
                 ON CONFLICT(id) DO UPDATE SET
                    sprint_id = excluded.sprint_id,
                    title = excluded.title,
                    description = excluded.description,
                    status = excluded.status,
                    priority = excluded.priority,
                    difficulty = excluded.difficulty,
                    estimate_hours = excluded.estimate_hours,
                    assignee = excluded.assignee,
                    epic = excluded.epic,
                    branch = excluded.branch,
                    agent = excluded.agent,
                    labels_json = excluded.labels_json,
                    criteria_json = excluded.criteria_json,
                    github_issue_number = excluded.github_issue_number,
                    github_url = excluded.github_url",
                params![
                    issue.id,
                    issue.project_id,
                    issue.sprint_id,
                    issue.title,
                    issue.description,
                    issue.status.as_str(),
                    issue.priority.as_str(),
                    issue.difficulty.as_str(),
                    issue.estimate_hours as i64,
                    issue.assignee,
                    issue.epic,
                    issue.branch,
                    issue.agent,
                    labels_json,
                    criteria_json,
                    issue.github_issue_number.map(|n| n as i64),
                    issue.github_url,
                ],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn move_issue(&self, issue_id: &str, status: IssueStatus) -> CoreResult<Issue> {
        let mut issue = self.get_issue(issue_id)?;
        issue.status = status;
        self.upsert_issue(&issue)?;
        Ok(issue)
    }

    /// Start reviewed backlog items together. Never replace full issue rows or
    /// regress items already moved by someone else.
    pub fn start_issues(
        &self,
        project_id: &str,
        items: &[(String, String)],
        client: &str,
    ) -> CoreResult<Vec<String>> {
        let db_error = |e: rusqlite::Error| CoreError::Storage(e.to_string());
        let tx = self.conn.unchecked_transaction().map_err(db_error)?;
        let mut changed = Vec::new();
        for (id, title) in items {
            let issue = self.get_issue(id)?;
            if issue.project_id != project_id || &issue.title != title {
                return Err(CoreError::InvalidInput(format!("Project or title mismatch for {id}")));
            }
            if issue.status != IssueStatus::Backlog {
                continue;
            }
            let rows = tx.execute(
                "UPDATE issues SET status='in_progress' WHERE project_id=?1 AND id=?2 AND title=?3 AND status='backlog'",
                params![project_id, id, title],
            ).map_err(db_error)?;
            if rows != 1 {
                return Err(CoreError::InvalidInput(format!("Refresh {id} before retrying")));
            }
            self.record_activity(project_id, ActivityKind::Planning, format!("Started {id} · {title}"), client)?;
            changed.push(id.clone());
        }
        self.record_audit("start_issues", format!("{project_id} [{}]",changed.join(", ")),client,AuditResult::Success)?;
        tx.commit().map_err(db_error)?;
        Ok(changed)
    }

    pub fn toggle_criterion(&self, issue_id: &str, criterion_id: &str) -> CoreResult<Issue> {
        let mut issue = self.get_issue(issue_id)?;
        for c in &mut issue.criteria {
            if c.id == criterion_id {
                c.completed = !c.completed;
            }
        }
        self.upsert_issue(&issue)?;
        Ok(issue)
    }

    pub fn delete_issue(&self, issue_id: &str) -> CoreResult<()> {
        self.conn
            .execute("DELETE FROM issue_comments WHERE issue_id = ?1", params![issue_id])
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        self.conn
            .execute("DELETE FROM issues WHERE id = ?1", params![issue_id])
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn issue_times(&self, project:&str)->CoreResult<BTreeMap<String,i64>> {
        let err=|e:rusqlite::Error|CoreError::Storage(e.to_string());
        let mut q=self.conn.prepare("SELECT t.id,t.stamp FROM issue_touch t JOIN issues i ON t.id=i.id WHERE i.project_id=?1 AND i.status!='done'").map_err(err)?;
        let rows=q.query_map([project],|row|Ok((row.get(0)?,row.get(1)?))).map_err(err)?;
        rows.collect::<Result<_,_>>().map_err(err)
    }
    pub fn list_comments(&self, issue_id: &str) -> CoreResult<Vec<IssueComment>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, issue_id, author, body, created_at FROM issue_comments WHERE issue_id = ?1 ORDER BY seq ASC")
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map(params![issue_id], |row| {
                Ok(IssueComment {
                    id: row.get(0)?,
                    issue_id: row.get(1)?,
                    author: row.get(2)?,
                    body: row.get(3)?,
                    created_at: row.get(4)?,
                })
            })
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| CoreError::Storage(e.to_string()))
    }

    pub fn add_comment(
        &self,
        issue_id: &str,
        author: impl Into<String>,
        body: impl Into<String>,
    ) -> CoreResult<IssueComment> {
        let comment = IssueComment {
            id: uuid::Uuid::new_v4().to_string(),
            issue_id: issue_id.to_string(),
            author: author.into(),
            body: body.into(),
            created_at: Local::now().format("%H:%M").to_string(),
        };
        self.conn
            .execute(
                "INSERT INTO issue_comments (id, issue_id, author, body, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    comment.id,
                    comment.issue_id,
                    comment.author,
                    comment.body,
                    comment.created_at,
                ],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(comment)
    }

    pub fn next_issue_id(&self, _project_id: &str, prefix: &str) -> CoreResult<String> {
        // `issues.id` is a global primary key across all projects; scan globally
        // so two projects with the same prefix never collide on PK.
        let pfx = format!("{prefix}-");
        let pattern = format!("{pfx}%");
        let mut stmt = self
            .conn
            .prepare("SELECT id FROM issues WHERE id LIKE ?1")
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map(params![pattern], |row| row.get::<_, String>(0))
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        let mut max_num = 0u32;
        for id_res in rows {
            let id = id_res.map_err(|e| CoreError::Storage(e.to_string()))?;
            if let Some(rest) = id.strip_prefix(&pfx) {
                if let Ok(n) = rest.parse::<u32>() {
                    max_num = max_num.max(n);
                }
            }
        }
        Ok(format!("{prefix}-{:03}", max_num + 1))
    }

    // ---- Activity Events ----

    pub fn list_activity(&self, project_id: &str, limit: usize) -> CoreResult<Vec<ActivityEvent>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, project_id, time_label, kind, summary, source
                 FROM activity_events WHERE project_id = ?1 ORDER BY seq DESC LIMIT ?2",
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map(params![project_id, limit as i64], |row| {
                let kind_s: String = row.get(3)?;
                Ok(ActivityEvent {
                    id: row.get(0)?,
                    project_id: row.get(1)?,
                    time_label: row.get(2)?,
                    kind: ActivityKind::from_str_loose(&kind_s),
                    summary: row.get(4)?,
                    source: row.get(5)?,
                })
            })
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| CoreError::Storage(e.to_string()))
    }

    pub fn record_activity(
        &self,
        project_id: &str,
        kind: ActivityKind,
        summary: impl Into<String>,
        source: impl Into<String>,
    ) -> CoreResult<()> {
        let time_label = Local::now().format("%H:%M").to_string();
        self.insert_activity(&ActivityEvent {
            id: uuid::Uuid::new_v4().to_string(),
            project_id: project_id.into(),
            time_label,
            kind,
            summary: summary.into(),
            source: source.into(),
        })
    }

    pub fn insert_activity(&self, ev: &ActivityEvent) -> CoreResult<()> {
        self.conn
            .execute(
                "INSERT INTO activity_events (id, project_id, time_label, kind, summary, source)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    ev.id,
                    ev.project_id,
                    ev.time_label,
                    ev.kind.as_str(),
                    ev.summary,
                    ev.source,
                ],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(())
    }

    // ---- Documents ----

    pub fn list_documents(&self, project_id: &str) -> CoreResult<Vec<Document>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, project_id, title, category, content, updated_at FROM documents WHERE project_id = ?1 ORDER BY rowid ASC")
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map(params![project_id], |row| {
                Ok(Document {
                    id: row.get(0)?,
                    project_id: row.get(1)?,
                    title: row.get(2)?,
                    category: row.get(3)?,
                    content: row.get(4)?,
                    updated_at: row.get(5)?,
                })
            })
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| CoreError::Storage(e.to_string()))
    }

    pub fn upsert_document(&self, doc: &Document) -> CoreResult<()> {
        let existing_owner: Option<String> = self
            .conn
            .query_row(
                "SELECT project_id FROM documents WHERE id = ?1",
                params![doc.id],
                |row| row.get(0),
            )
            .ok();
        if let Some(ref owner) = existing_owner {
            if owner != &doc.project_id {
                return Err(CoreError::InvalidInput(format!(
                    "Document {} belongs to project {owner}, not {}",
                    doc.id, doc.project_id
                )));
            }
        }
        self.conn
            .execute(
                "INSERT INTO documents (id, project_id, title, category, content, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(id) DO UPDATE SET
                    title = excluded.title,
                    category = excluded.category,
                    content = excluded.content,
                    updated_at = excluded.updated_at",
                params![doc.id, doc.project_id, doc.title, doc.category, doc.content, doc.updated_at],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(())
    }

    // ---- MCP Clients, Approvals & Audit Log ----

    pub fn list_mcp_clients(&self) -> CoreResult<Vec<McpClient>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, initials, mode_label, connected, permissions_json FROM mcp_clients ORDER BY rowid ASC")
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map([], |row| {
                let perms_json: String = row.get(5)?;
                let raw: BTreeMap<String, String> =
                    serde_json::from_str(&perms_json).unwrap_or_default();
                let mut permissions = BTreeMap::new();
                for (k, v) in raw {
                    if let Some(cap) = Capability::from_key(&k) {
                        permissions.insert(cap, PermissionLevel::from_str_loose(&v));
                    }
                }
                Ok(McpClient {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    initials: row.get(2)?,
                    mode_label: row.get(3)?,
                    connected: row.get::<_, i64>(4)? != 0,
                    permissions,
                })
            })
            .map_err(|e| CoreError::Storage(e.to_string()))?;

        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| CoreError::Storage(e.to_string()))
    }

    pub fn get_mcp_client(&self, client_id: &str) -> CoreResult<McpClient> {
        self.list_mcp_clients()?
            .into_iter()
            .find(|c| c.id == client_id || c.name.eq_ignore_ascii_case(client_id))
            .ok_or_else(|| CoreError::NotFound(format!("MCP client {client_id}")))
    }

    pub fn upsert_mcp_client(&self, client: &McpClient) -> CoreResult<()> {
        let mut raw = BTreeMap::new();
        for (cap, lvl) in &client.permissions {
            raw.insert(cap.as_key().to_string(), lvl.as_str().to_string());
        }
        let perms_json = serde_json::to_string(&raw).unwrap_or_else(|_| "{}".into());
        let mode_label = if client.is_read_write() {
            "Read / write"
        } else {
            "Read only"
        };
        self.conn
            .execute(
                "INSERT INTO mcp_clients (id, name, initials, mode_label, connected, permissions_json)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(id) DO UPDATE SET
                    name = excluded.name,
                    initials = excluded.initials,
                    mode_label = excluded.mode_label,
                    connected = excluded.connected,
                    permissions_json = excluded.permissions_json",
                params![
                    client.id,
                    client.name,
                    client.initials,
                    mode_label,
                    if client.connected { 1 } else { 0 },
                    perms_json,
                ],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn list_approvals(&self) -> CoreResult<Vec<ApprovalRequest>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, client_id, client_name, action, target, reason, created_at, status, project_id, args_hash, revision, expires_at, consumed_at FROM approval_requests ORDER BY rowid DESC")
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map([], |row| {
                let status_s: String = row.get(7)?;
                Ok(ApprovalRequest {
                    id: row.get(0)?,
                    client_id: row.get(1)?,
                    client_name: row.get(2)?,
                    action: row.get(3)?,
                    target: row.get(4)?,
                    reason: row.get(5)?,
                    created_at: row.get(6)?,
                    status: ApprovalStatus::from_str_loose(&status_s),
                    project_id: row.get(8)?,
                    args_hash: row.get(9)?,
                    revision: row.get(10)?,
                    expires_at: row.get(11)?,
                    consumed_at: row.get(12)?,
                })
            })
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| CoreError::Storage(e.to_string()))
    }

    /// Find an existing unexpired pending approval matching the exact scope & args_hash
    /// so repeated calls do not spam duplicate pending rows in the UI.
    pub fn find_pending_approval(
        &self,
        client_id: &str,
        project_id: Option<&str>,
        action: &str,
        args_hash: &str,
        now_unix: i64,
    ) -> CoreResult<Option<String>> {
        let res = self.conn.query_row(
            "SELECT id FROM approval_requests
             WHERE client_id = ?1 AND action = ?2 AND project_id IS ?3 AND args_hash = ?4
               AND status = 'pending' AND (expires_at IS NULL OR expires_at > ?5)
             ORDER BY rowid DESC LIMIT 1",
            params![client_id, action, project_id, args_hash, now_unix],
            |row| row.get::<_, String>(0),
        );
        match res {
            Ok(id) => Ok(Some(id)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(CoreError::Storage(e.to_string())),
        }
    }

    pub fn upsert_approval(&self, req: &ApprovalRequest) -> CoreResult<()> {
        let safe_target = redact_sensitive(&req.target);
        let safe_reason = redact_sensitive(&req.reason);
        self.conn
            .execute(
                "INSERT OR REPLACE INTO approval_requests (id, client_id, client_name, action, target, reason, created_at, status, project_id, args_hash, revision, expires_at, consumed_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                params![
                    req.id,
                    req.client_id,
                    req.client_name,
                    req.action,
                    safe_target,
                    safe_reason,
                    req.created_at,
                    req.status.as_str(),
                    req.project_id,
                    req.args_hash,
                    req.revision,
                    req.expires_at,
                    req.consumed_at,
                ],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn resolve_approval(&self, approval_id: &str, approved: bool) -> CoreResult<()> {
        self.resolve_approval_at(approval_id, approved, chrono::Utc::now().timestamp())
    }

    pub fn resolve_approval_at(
        &self,
        approval_id: &str,
        approved: bool,
        now_unix: i64,
    ) -> CoreResult<()> {
        let err = |e: rusqlite::Error| CoreError::Storage(e.to_string());
        let tx = self.conn.unchecked_transaction().map_err(err)?;
        let row: Option<(String, String, String, String, Option<i64>)> = tx
            .query_row(
                "SELECT status, action, target, client_name, expires_at FROM approval_requests WHERE id = ?1",
                params![approval_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .ok();
        let Some((status, action, target, client_name, expires_at)) = row else {
            return Err(CoreError::InvalidInput("Approval missing or already decided".into()));
        };
        if status != ApprovalStatus::Pending.as_str() {
            return Err(CoreError::InvalidInput("Approval missing or already decided".into()));
        }
        if let Some(exp) = expires_at {
            if exp <= now_unix {
                tx.execute(
                    "UPDATE approval_requests SET status = ?1 WHERE id = ?2 AND status = ?3",
                    params![
                        ApprovalStatus::Expired.as_str(),
                        approval_id,
                        ApprovalStatus::Pending.as_str()
                    ],
                )
                .map_err(err)?;
                self.record_audit(
                    &format!("Expired: {action}"),
                    &target,
                    &client_name,
                    AuditResult::Denied,
                )?;
                tx.commit().map_err(err)?;
                return Err(CoreError::PermissionDenied("Approval request expired".into()));
            }
        }
        let new_status = if approved {
            ApprovalStatus::Approved
        } else {
            ApprovalStatus::Rejected
        };
        let changed = tx
            .execute(
                "UPDATE approval_requests SET status = ?1 WHERE id = ?2 AND status = ?3",
                params![new_status.as_str(), approval_id, ApprovalStatus::Pending.as_str()],
            )
            .map_err(err)?;
        if changed != 1 {
            return Err(CoreError::InvalidInput("Approval missing or already decided".into()));
        }
        self.record_audit(
            &format!("Decision: {action}"),
            &target,
            &client_name,
            if approved {
                AuditResult::Success
            } else {
                AuditResult::Denied
            },
        )?;
        tx.commit().map_err(err)
    }

    /// Atomically validate and consume a human-approved request for execution.
    /// Enforces exact binding to client, project, action, canonical args_hash, revision,
    /// expiration, and single-use consumption (concurrent replays fail).
    #[allow(clippy::too_many_arguments)]
    pub fn consume_approval(
        &self,
        approval_id: &str,
        client_id: &str,
        project_id: Option<&str>,
        action: &str,
        args_hash: &str,
        revision: Option<&str>,
        now_unix: i64,
    ) -> CoreResult<ApprovalRequest> {
        let err = |e: rusqlite::Error| CoreError::Storage(e.to_string());
        // Use BEGIN IMMEDIATE to serialize concurrent approval consumption across connections.
        self.conn.execute_batch("BEGIN IMMEDIATE").map_err(err)?;
        let outcome = (|| -> CoreResult<ApprovalRequest> {
            let req = self
                .conn
                .query_row(
                    "SELECT id, client_id, client_name, action, target, reason, created_at, status, project_id, args_hash, revision, expires_at, consumed_at
                     FROM approval_requests WHERE id = ?1",
                    params![approval_id],
                    |row| {
                        let status_s: String = row.get(7)?;
                        Ok(ApprovalRequest {
                            id: row.get(0)?,
                            client_id: row.get(1)?,
                            client_name: row.get(2)?,
                            action: row.get(3)?,
                            target: row.get(4)?,
                            reason: row.get(5)?,
                            created_at: row.get(6)?,
                            status: ApprovalStatus::from_str_loose(&status_s),
                            project_id: row.get(8)?,
                            args_hash: row.get(9)?,
                            revision: row.get(10)?,
                            expires_at: row.get(11)?,
                            consumed_at: row.get(12)?,
                        })
                    },
                )
                .map_err(|_| CoreError::PermissionDenied("Unknown approval token".into()))?;

            if req.status == ApprovalStatus::Consumed || req.consumed_at.is_some() {
                let _ = self.record_audit(
                    action,
                    &req.target,
                    &req.client_name,
                    AuditResult::Denied,
                );
                return Err(CoreError::PermissionDenied(
                    "Approval already consumed; a fresh decision is required".into(),
                ));
            }
            if req.status != ApprovalStatus::Approved {
                let _ = self.record_audit(
                    action,
                    &req.target,
                    &req.client_name,
                    AuditResult::Denied,
                );
                return Err(CoreError::PermissionDenied(format!(
                    "Approval is {} and cannot be executed",
                    req.status.as_str()
                )));
            }
            if let Some(exp) = req.expires_at {
                if exp <= now_unix {
                    let _ = self.conn.execute(
                        "UPDATE approval_requests SET status = ?1 WHERE id = ?2",
                        params![ApprovalStatus::Expired.as_str(), approval_id],
                    );
                    let _ = self.record_audit(
                        &format!("Expired: {action}"),
                        &req.target,
                        &req.client_name,
                        AuditResult::Denied,
                    );
                    return Err(CoreError::PermissionDenied(
                        "Approval expired; a fresh decision is required".into(),
                    ));
                }
            }
            if req.client_id != client_id
                || req.action != action
                || req.project_id.as_deref() != project_id
                || req.args_hash.as_deref() != Some(args_hash)
                || (req.revision.is_some() && req.revision.as_deref() != revision)
            {
                let _ = self.record_audit(
                    action,
                    &req.target,
                    &req.client_name,
                    AuditResult::Denied,
                );
                return Err(CoreError::PermissionDenied(
                    "Approval scope or arguments changed; a fresh decision is required".into(),
                ));
            }

            let changed = self
                .conn
                .execute(
                    "UPDATE approval_requests SET status = ?1, consumed_at = ?2
                     WHERE id = ?3 AND status = ?4 AND consumed_at IS NULL",
                    params![
                        ApprovalStatus::Consumed.as_str(),
                        now_unix,
                        approval_id,
                        ApprovalStatus::Approved.as_str()
                    ],
                )
                .map_err(err)?;
            if changed != 1 {
                return Err(CoreError::PermissionDenied(
                    "Approval already consumed; a fresh decision is required".into(),
                ));
            }
            let mut consumed = req;
            consumed.status = ApprovalStatus::Consumed;
            consumed.consumed_at = Some(now_unix);
            Ok(consumed)
        })();

        match outcome {
            Ok(val) => {
                if let Err(e) = self.conn.execute_batch("COMMIT") {
                    let _ = self.conn.execute_batch("ROLLBACK");
                    return Err(CoreError::Storage(e.to_string()));
                }
                Ok(val)
            }
            Err(e) => {
                if self.conn.execute_batch("COMMIT").is_err() {
                    let _ = self.conn.execute_batch("ROLLBACK");
                }
                Err(e)
            }
        }
    }

    pub fn list_audit_log(&self, limit: usize) -> CoreResult<Vec<AuditEntry>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, time_label, action, target, client_name, result FROM audit_log ORDER BY seq DESC LIMIT ?1")
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map(params![limit as i64], |row| {
                let res_s: String = row.get(5)?;
                Ok(AuditEntry {
                    id: row.get(0)?,
                    time_label: row.get(1)?,
                    action: row.get(2)?,
                    target: row.get(3)?,
                    client_name: row.get(4)?,
                    result: AuditResult::from_str_loose(&res_s),
                })
            })
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| CoreError::Storage(e.to_string()))
    }

    pub fn record_audit(
        &self,
        action: impl Into<String>,
        target: impl Into<String>,
        client_name: impl Into<String>,
        result: AuditResult,
    ) -> CoreResult<()> {
        let time_label = Local::now().format("%H:%M:%S").to_string();
        let action_s = redact_sensitive(&action.into());
        let target_s = redact_sensitive(&target.into());
        self.insert_audit(&AuditEntry {
            id: uuid::Uuid::new_v4().to_string(),
            time_label,
            action: action_s,
            target: target_s,
            client_name: client_name.into(),
            result,
        })
    }

    pub fn list_checks(&self, project_id: &str) -> CoreResult<Vec<PrePushCheck>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, project_id, name, command, enabled, required_before_push, last_status, last_output
                 FROM pre_push_checks WHERE project_id = ?1 ORDER BY rowid ASC",
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map(params![project_id], |row| {
                let st_s: String = row.get(6)?;
                Ok(PrePushCheck {
                    id: row.get(0)?,
                    project_id: row.get(1)?,
                    name: row.get(2)?,
                    command: row.get(3)?,
                    enabled: row.get::<_, i64>(4)? != 0,
                    required_before_push: row.get::<_, i64>(5)? != 0,
                    last_status: CheckStatus::from_str_loose(&st_s),
                    last_output: row.get(7)?,
                })
            })
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| CoreError::Storage(e.to_string()))
    }

    pub fn upsert_check(&self, check: &PrePushCheck) -> CoreResult<()> {
        self.conn
            .execute(
                "INSERT INTO pre_push_checks (id, project_id, name, command, enabled, required_before_push, last_status, last_output)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(id) DO UPDATE SET
                    name = excluded.name,
                    command = excluded.command,
                    enabled = excluded.enabled,
                    required_before_push = excluded.required_before_push,
                    last_status = excluded.last_status,
                    last_output = excluded.last_output",
                params![
                    check.id,
                    check.project_id,
                    check.name,
                    check.command,
                    if check.enabled { 1 } else { 0 },
                    if check.required_before_push { 1 } else { 0 },
                    check.last_status.as_str(),
                    check.last_output,
                ],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn delete_check(&self, check_id: &str) -> CoreResult<()> {
        self.conn
            .execute("DELETE FROM pre_push_checks WHERE id = ?1", params![check_id])
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn insert_audit(&self, entry: &AuditEntry) -> CoreResult<()> {
        self.conn
            .execute(
                "INSERT INTO audit_log (id, time_label, action, target, client_name, result)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    entry.id,
                    entry.time_label,
                    entry.action,
                    entry.target,
                    entry.client_name,
                    entry.result.as_str(),
                ],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activity_uses_real_edits_and_comments_only(){
        let db=Storage::open_in_memory().unwrap();
        let mut issue=db.get_issue("PF-024").unwrap();
        issue.status=IssueStatus::Todo;
        db.upsert_issue(&issue).unwrap();
        let times=||db.issue_times(&issue.project_id).unwrap();
        db.conn.execute("UPDATE issue_touch SET stamp=1 WHERE id='PF-024'",[]).unwrap();
        db.upsert_issue(&issue).unwrap();
        assert_eq!(times()["PF-024"],1);
        db.add_comment(&issue.id,"Tester","Follow up").unwrap();
        assert!(times()["PF-024"]>1);
        issue.status=IssueStatus::Done;
        db.upsert_issue(&issue).unwrap();
        assert!(!times().contains_key("PF-024"));
    }
    #[test]
    fn desktop_detects_mcp_batch_without_replacing_criteria() {
        let path = std::env::temp_dir().join(format!("nx-{}.db", uuid::Uuid::new_v4()));
        {
            let desktop = Storage::open(&path).unwrap();
            let server = Storage::open(&path).unwrap();
            let old = desktop.external_revision().unwrap();
            let mut issue = desktop.get_issue("PF-024").unwrap();
            issue.status = IssueStatus::Backlog;
            desktop.upsert_issue(&issue).unwrap();
            assert_eq!(desktop.external_revision().unwrap(), old);
            let items = [(issue.id.clone(), issue.title.clone())];
            let changed = server.start_issues(&issue.project_id, &items, "Codex").unwrap();
            assert_eq!(changed, vec![issue.id.clone()]);
            assert_ne!(desktop.external_revision().unwrap(), old);
            let updated = desktop.get_issue(&issue.id).unwrap();
            assert_eq!(updated.status, IssueStatus::InProgress);
            assert_eq!(updated.criteria, issue.criteria);
        }
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn seeds_panier_fute_and_supports_issue_mutations() {
        let storage = Storage::open_in_memory().unwrap();
        let workspaces = storage.list_workspaces().unwrap();
        assert_eq!(workspaces.len(), 1);
        assert_eq!(workspaces[0].name, "Personal");

        let projects = storage.list_projects(Some(&workspaces[0].id)).unwrap();
        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].name, "Panier Futé");

        let issues = storage.list_issues(&projects[0].id).unwrap();
        assert_eq!(issues.len(), 8);

        let moved = storage.move_issue("PF-024", IssueStatus::InReview).unwrap();
        assert_eq!(moved.status, IssueStatus::InReview);

        let toggled = storage.toggle_criterion("PF-024", "crit-3").unwrap();
        assert!(toggled.criteria.iter().find(|c| c.id == "crit-3").unwrap().completed);
    }

    #[test]
    fn mcp_clients_and_approvals_roundtrip() {
        let storage = Storage::open_in_memory().unwrap();
        let clients = storage.list_mcp_clients().unwrap();
        assert_eq!(clients.len(), 3);
        assert_eq!(clients[0].name, "Claude Code");

        let approvals = storage.list_approvals().unwrap();
        assert_eq!(approvals.len(), 1);
        let before = storage.list_audit_log(100).unwrap().len();
        storage.resolve_approval(&approvals[0].id, true).unwrap();
        assert!(storage.resolve_approval(&approvals[0].id, true).is_err());
        assert!(storage.resolve_approval(&approvals[0].id, false).is_err());
        assert!(storage.resolve_approval("unknown", true).is_err());
        assert_eq!(storage.list_audit_log(100).unwrap().len(), before + 1);

        let after = storage.list_approvals().unwrap();
        assert_eq!(after[0].status, ApprovalStatus::Approved);

        // Updating a client's permissions must NOT reorder it to the bottom
        let mut codex = storage.get_mcp_client("codex").unwrap();
        codex
            .permissions
            .insert(Capability::PlanSprints, PermissionLevel::Blocked);
        storage.upsert_mcp_client(&codex).unwrap();
        let clients_after = storage.list_mcp_clients().unwrap();
        assert_eq!(clients_after[0].id, "claude-code");
        assert_eq!(clients_after[1].id, "codex");
        assert_eq!(clients_after[2].id, "gemini-cli");
    }

    #[test]
    fn x01_two_projects_same_normalized_path_and_sprint_reconciliation() {
        let storage = Storage::open_in_memory().unwrap();
        let proj_a = Project {
            id: "proj-a".into(),
            workspace_id: "ws-default".into(),
            key: "PA".into(),
            name: "Project A".into(),
            slug: "project-a".into(),
            description: "A".into(),
            repo_path: Some(r"C:\Temp\NaxiosSharedRepo\".into()),
            default_branch: "main".into(),
            active_sprint_id: Some("sp-a-old".into()),
        };
        let proj_b = Project {
            id: "proj-b".into(),
            workspace_id: "ws-default".into(),
            key: "PB".into(),
            name: "Project B".into(),
            slug: "project-b".into(),
            description: "B".into(),
            repo_path: Some("c:/temp/naxiossharedrepo".into()),
            default_branch: "main".into(),
            active_sprint_id: None,
        };
        storage.upsert_project(&proj_a).unwrap();
        storage.upsert_project(&proj_b).unwrap();

        // Shared repo group detected without deleting or detaching either project
        let groups = storage.shared_repo_groups().unwrap();
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].project_ids, vec!["proj-a", "proj-b"]);

        // Both paths share the exact same in-process Git lock
        let lock_a = repo_mutex_for(proj_a.repo_path.as_deref().unwrap());
        let lock_b = repo_mutex_for(proj_b.repo_path.as_deref().unwrap());
        assert!(std::sync::Arc::ptr_eq(&lock_a, &lock_b));

        // Cross-project issue overwrite is rejected
        let issue_a = Issue {
            id: "PA-001".into(),
            project_id: "proj-a".into(),
            sprint_id: None,
            title: "Alpha task".into(),
            description: "".into(),
            status: IssueStatus::Backlog,
            priority: Priority::Medium,
            difficulty: Difficulty::Low,
            estimate_hours: 2,
            assignee: "You".into(),
            epic: None,
            branch: None,
            agent: None,
            labels: vec![],
            criteria: vec![AcceptanceCriterion {
                id: "c1".into(),
                text: "Keep isolated".into(),
                completed: false,
            }],
            github_issue_number: None,
            github_url: None,
        };
        storage.upsert_issue(&issue_a).unwrap();
        let mut cross = issue_a.clone();
        cross.project_id = "proj-b".into();
        assert!(storage.upsert_issue(&cross).is_err());
        assert!(storage.list_issues("proj-b").unwrap().is_empty());

        // Inject active_sprint_id desync (legacy sp-a-old vs active=1 on sp-a-new)
        storage
            .conn
            .execute(
                "INSERT INTO sprints (id, project_id, name, date_range, goal, active) VALUES ('sp-a-old', 'proj-a', 'Old 01', 'Past', 'Legacy', 0)",
                [],
            )
            .unwrap();
        storage
            .conn
            .execute(
                "INSERT INTO sprints (id, project_id, name, date_range, goal, active) VALUES ('sp-a-new', 'proj-a', '01 New', 'Now', 'Current', 1)",
                [],
            )
            .unwrap();

        let diag_before = storage.diagnose().unwrap();
        assert!(diag_before
            .active_sprint_mismatches
            .iter()
            .any(|m| m.contains("proj-a")));

        let reconciled = storage.reconcile_active_sprints().unwrap();
        assert_eq!(reconciled.len(), 1);
        assert_eq!(reconciled[0].project_id, "proj-a");
        assert_eq!(
            reconciled[0].reconciled_active_sprint_id.as_deref(),
            Some("sp-a-new")
        );
        // Both sprints preserved, zero deletions
        assert_eq!(storage.list_sprints("proj-a").unwrap().len(), 2);
        // Re-running reconciliation is idempotent
        assert!(storage.reconcile_active_sprints().unwrap().is_empty());
        // Cross-project sprint activation is rejected
        assert!(storage.set_active_sprint("proj-b", "sp-a-new").is_err());
    }

    #[test]
    fn x02_versioned_migration_backup_restore_and_redacted_export() {
        let dir = std::env::temp_dir().join(format!("nx-x02-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("legacy.db");
        let backup_path = dir.join("backup.db");
        let corrupt_path = dir.join("corrupt.db");

        // Build a legacy v0 database (no schema_migrations, no github columns, no approval binding columns)
        {
            let conn = Connection::open(&db_path).unwrap();
            conn.execute_batch(
                "
                CREATE TABLE workspaces (id TEXT PRIMARY KEY, name TEXT NOT NULL, avatar_letter TEXT NOT NULL, kind TEXT NOT NULL);
                CREATE TABLE projects (id TEXT PRIMARY KEY, workspace_id TEXT NOT NULL, project_key TEXT NOT NULL, name TEXT NOT NULL, slug TEXT NOT NULL, description TEXT NOT NULL, repo_path TEXT, default_branch TEXT NOT NULL, active_sprint_id TEXT);
                CREATE TABLE sprints (id TEXT PRIMARY KEY, project_id TEXT NOT NULL, name TEXT NOT NULL, date_range TEXT NOT NULL, goal TEXT NOT NULL, active INTEGER NOT NULL DEFAULT 0);
                CREATE TABLE issues (id TEXT PRIMARY KEY, project_id TEXT NOT NULL, sprint_id TEXT, title TEXT NOT NULL, description TEXT NOT NULL, status TEXT NOT NULL, priority TEXT NOT NULL, difficulty TEXT NOT NULL, estimate_hours INTEGER NOT NULL, assignee TEXT NOT NULL, epic TEXT, branch TEXT, agent TEXT, labels_json TEXT NOT NULL, criteria_json TEXT NOT NULL);
                CREATE TABLE activity_events (seq INTEGER PRIMARY KEY AUTOINCREMENT, id TEXT UNIQUE NOT NULL, project_id TEXT NOT NULL, time_label TEXT NOT NULL, kind TEXT NOT NULL, summary TEXT NOT NULL, source TEXT NOT NULL);
                CREATE TABLE documents (id TEXT PRIMARY KEY, project_id TEXT NOT NULL, title TEXT NOT NULL, category TEXT NOT NULL, content TEXT NOT NULL, updated_at TEXT NOT NULL);
                CREATE TABLE mcp_clients (id TEXT PRIMARY KEY, name TEXT NOT NULL, initials TEXT NOT NULL, mode_label TEXT NOT NULL, connected INTEGER NOT NULL DEFAULT 1, permissions_json TEXT NOT NULL);
                CREATE TABLE approval_requests (id TEXT PRIMARY KEY, client_id TEXT NOT NULL, client_name TEXT NOT NULL, action TEXT NOT NULL, target TEXT NOT NULL, reason TEXT NOT NULL, created_at TEXT NOT NULL, status TEXT NOT NULL);
                CREATE TABLE audit_log (seq INTEGER PRIMARY KEY AUTOINCREMENT, id TEXT UNIQUE NOT NULL, time_label TEXT NOT NULL, action TEXT NOT NULL, target TEXT NOT NULL, client_name TEXT NOT NULL, result TEXT NOT NULL);
                CREATE TABLE issue_comments (seq INTEGER PRIMARY KEY AUTOINCREMENT, id TEXT UNIQUE NOT NULL, issue_id TEXT NOT NULL, author TEXT NOT NULL, body TEXT NOT NULL, created_at TEXT NOT NULL);
                CREATE TABLE pre_push_checks (id TEXT PRIMARY KEY, project_id TEXT NOT NULL, name TEXT NOT NULL, command TEXT NOT NULL, enabled INTEGER NOT NULL DEFAULT 1, required_before_push INTEGER NOT NULL DEFAULT 1, last_status TEXT NOT NULL DEFAULT 'idle', last_output TEXT NOT NULL DEFAULT '');
                INSERT INTO workspaces VALUES ('ws-1', 'Personal', 'P', 'personal');
                INSERT INTO projects VALUES ('proj-leg', 'ws-1', 'LG', 'Legacy', 'legacy', 'Old DB', 'C:\\Users\\secretuser\\SecretRepo', 'main', 'sp-1');
                INSERT INTO sprints VALUES ('sp-1', 'proj-leg', 'Sprint 01', 'Active', 'Goal', 1);
                INSERT INTO issues VALUES ('LG-001', 'proj-leg', 'sp-1', 'Survive migration', '', 'todo', 'high', 'medium', 2, 'You', NULL, NULL, NULL, '[]', '[{\"id\":\"c1\",\"text\":\"Keep criterion\",\"completed\":true}]');
                INSERT INTO mcp_clients VALUES ('claude-code', 'Claude Code', 'CC', 'Read only', 1, '{\"read_project_context\":\"allowed\"}');
                ",
            )
            .unwrap();
        }

        // Open migrates cleanly to CURRENT_SCHEMA_VERSION preserving all records
        {
            let storage = Storage::open(&db_path).unwrap();
            assert_eq!(storage.schema_version().unwrap(), CURRENT_SCHEMA_VERSION);
            let issue = storage.get_issue("LG-001").unwrap();
            assert_eq!(issue.criteria.len(), 1);
            assert!(issue.criteria[0].completed);
            storage
                .record_audit("push", "token=ghp_SUPERSECRET999", "Claude Code", AuditResult::Denied)
                .unwrap();

            // Redacted export strips secrets and full private paths
            let exported = storage.export_redacted().unwrap().to_string();
            assert!(!exported.contains("ghp_SUPERSECRET999"));
            assert!(!exported.contains("secretuser"));
            assert!(exported.contains("SecretRepo"));

            // Backup to standalone file
            storage.backup_to(&backup_path).unwrap();
        }

        // Corrupt backup must be rejected without touching db_path
        std::fs::write(&corrupt_path, b"not a sqlite database").unwrap();
        assert!(Storage::restore_from(&corrupt_path, &db_path).is_err());

        // Mutate db_path, then restore from valid backup and verify original state returns offline
        {
            let storage = Storage::open(&db_path).unwrap();
            storage.delete_issue("LG-001").unwrap();
            assert!(storage.get_issue("LG-001").is_err());
        }
        Storage::restore_from(&backup_path, &db_path).unwrap();
        {
            let restored = Storage::open(&db_path).unwrap();
            assert_eq!(restored.schema_version().unwrap(), CURRENT_SCHEMA_VERSION);
            assert_eq!(restored.get_issue("LG-001").unwrap().title, "Survive migration");
            assert!(restored.diagnose().unwrap().integrity_ok);
        }

        let _ = std::fs::remove_dir_all(&dir);
    }
}
