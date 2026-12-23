#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod tasks;
mod providers;
mod registration;
mod owned;
mod focus;
mod scope;
mod publish;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use naxios_core::*;
use naxios_git::{
    CommitEntry, ConflictFile, ConflictResolution, FileDiff, GitService, PullRequestSummary,
    RepoStatus,
};
use naxios_storage::Storage;
use serde::Serialize;
use tauri::State;

struct BackendState {
    storage: Storage,
    active_project_id: String,
    selected_diff_file: Option<String>,
    cached_prs: Vec<PullRequestSummary>,
    dismissed_gh: HashSet<u64>,
}

fn dismissed_gh_path() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .or_else(|| std::env::var_os("HOME"))?;
    Some(PathBuf::from(base).join("Naxios").join("dismissed_gh.txt"))
}

fn load_dismissed_gh() -> HashSet<u64> {
    dismissed_gh_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|raw| {
            raw.lines()
                .filter_map(|l| l.trim().parse::<u64>().ok())
                .collect()
        })
        .unwrap_or_default()
}

fn save_dismissed_gh(set: &HashSet<u64>) {
    if let Some(p) = dismissed_gh_path() {
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let body: String = set.iter().map(|n| format!("{n}\n")).collect();
        let _ = std::fs::write(p, body);
    }
}

fn slugify_branch(key: &str, title: &str) -> String {
    let slug: String = title
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .take(5)
        .collect::<Vec<_>>()
        .join("-");
    let clean_key = key.to_lowercase();
    if slug.is_empty() {
        format!("feat/{clean_key}")
    } else {
        format!("feat/{clean_key}-{slug}")
    }
}

struct AppState(Arc<Mutex<BackendState>>);

#[derive(Debug, Clone, Serialize)]
struct DocSectionDto {
    heading: String,
    body: String,
}

#[derive(Debug, Clone, Serialize)]
struct DocChapterDto {
    id: String,
    title: String,
    subtitle: String,
    sections: Vec<DocSectionDto>,
}

#[derive(Debug, Clone, Serialize)]
struct TutorialStepDto {
    title: String,
    body: String,
    tip: String,
}

#[derive(Debug, Clone, Serialize)]
struct AppSnapshot {
    projects: Vec<Project>,
    active_project_id: String,
    sprints: Vec<Sprint>,
    issues: Vec<Issue>,
    activity: Vec<ActivityEvent>,
    mcp_clients: Vec<McpClient>,
    approvals: Vec<ApprovalRequest>,
    audit_log: Vec<AuditEntry>,
    pre_push_checks: Vec<PrePushCheck>,
    repo_path: String,
    using_real_repo: bool,
    repo_status: RepoStatus,
    selected_diff_file: Option<String>,
    current_diff: FileDiff,
    recent_commits: Vec<CommitEntry>,
    pull_requests: Vec<PullRequestSummary>,
    conflicts: Vec<ConflictFile>,
    branch_committed_files: Vec<String>,
    docs_fr: Vec<DocChapterDto>,
    docs_en: Vec<DocChapterDto>,
    docs_de: Vec<DocChapterDto>,
    tutorial_fr: Vec<TutorialStepDto>,
    tutorial_en: Vec<TutorialStepDto>,
    tutorial_de: Vec<TutorialStepDto>,
}

fn map_docs(lang: Language) -> Vec<DocChapterDto> {
    doc_chapters(lang)
        .iter()
        .map(|ch| DocChapterDto {
            id: ch.id.to_string(),
            title: ch.title.to_string(),
            subtitle: ch.subtitle.to_string(),
            sections: ch
                .sections
                .iter()
                .map(|s| DocSectionDto {
                    heading: s.heading.to_string(),
                    body: s.body.to_string(),
                })
                .collect(),
        })
        .collect()
}

fn map_tutorial(lang: Language) -> Vec<TutorialStepDto> {
    tutorial_steps(lang)
        .iter()
        .map(|s| TutorialStepDto {
            title: s.title.to_string(),
            body: s.body.to_string(),
            tip: s.tip.to_string(),
        })
        .collect()
}

impl BackendState {
    fn new() -> Self {
        let storage = Storage::open_default()
            .unwrap_or_else(|_| Storage::open_in_memory().expect("in-memory sqlite"));
        let projects = storage.list_projects(None).unwrap_or_default();
        let active_project_id = projects
            .first()
            .map(|p| p.id.clone())
            .unwrap_or_else(|| "proj-pf".into());
        Self {
            storage,
            active_project_id,
            selected_diff_file: None,
            cached_prs: vec![],
            dismissed_gh: load_dismissed_gh(),
        }
    }

    fn active_repo_path(&self) -> Option<PathBuf> {
        let projects = self.storage.list_projects(None).unwrap_or_default();
        let raw = projects
            .iter()
            .find(|p| p.id == self.active_project_id)
            .and_then(|p| p.repo_path.as_deref())
            .unwrap_or("")
            .trim();
        if raw.is_empty() {
            None
        } else {
            let p = PathBuf::from(raw);
            if GitService::is_git_repo(&p) {
                Some(p)
            } else {
                None
            }
        }
    }

    fn snapshot(&mut self) -> AppSnapshot {
        let projects = self.storage.list_projects(None).unwrap_or_default();
        if !projects.iter().any(|p| p.id == self.active_project_id) {
            if let Some(first) = projects.first() {
                self.active_project_id = first.id.clone();
            }
        }
        let repo_path = projects
            .iter()
            .find(|p| p.id == self.active_project_id)
            .and_then(|p| p.repo_path.clone())
            .unwrap_or_default();

        let sprints = self
            .storage
            .list_sprints(&self.active_project_id)
            .unwrap_or_default();
        let issues = self
            .storage
            .list_issues(&self.active_project_id)
            .unwrap_or_default();
        let activity = self
            .storage
            .list_activity(&self.active_project_id, 20)
            .unwrap_or_default();
        let mcp_clients = self.storage.list_mcp_clients().unwrap_or_default();
        let approvals = self.storage.list_approvals().unwrap_or_default();
        let audit_log = self.storage.list_audit_log(30).unwrap_or_default();
        let pre_push_checks = self
            .storage
            .list_checks(&self.active_project_id)
            .unwrap_or_default();

        let (
            using_real_repo,
            repo_status,
            current_diff,
            recent_commits,
            pull_requests,
            conflicts,
            branch_committed_files,
        ) = if let Some(path) = self.active_repo_path() {
            if let Ok(st) = GitService::status(&path) {
                let chosen = self
                    .selected_diff_file
                    .clone()
                    .filter(|sel| st.files.iter().any(|f| &f.path == sel))
                    .or_else(|| st.files.first().map(|f| f.path.clone()));
                self.selected_diff_file = chosen.clone();
                let diff = if let Some(sel) = &chosen {
                    // Prefer unstaged diff when a file has both staged & unstaged hunks
                    // so users can continue selecting/staging remaining code blocks!
                    let has_unstaged = st.files.iter().any(|f| &f.path == sel && !f.staged);
                    let staged = !has_unstaged;
                    GitService::diff_file(&path, sel, staged)
                        .unwrap_or_else(|_| FileDiff::empty(sel.clone()))
                } else {
                    FileDiff::empty("Working tree clean")
                };
                let commits = GitService::recent_commits(&path, 20).unwrap_or_default();
                let prs = self.cached_prs.clone();
                let confs = GitService::list_conflicts(&path);
                let committed = if st.branch != "main" && st.branch != "master" {
                    GitService::committed_files_on_branch(&path, "main")
                } else {
                    vec![]
                };
                (true, st, diff, commits, prs, confs, committed)
            } else {
                empty_git()
            }
        } else if self.active_project_id == "proj-pf" {
            let (st, diff) = GitService::demo_status();
            self.selected_diff_file = st.files.first().map(|f| f.path.clone());
            (
                false,
                st,
                diff,
                GitService::demo_commits(),
                vec![],
                vec![],
                vec![],
            )
        } else {
            self.selected_diff_file = None;
            empty_git()
        };

        AppSnapshot {
            projects,
            active_project_id: self.active_project_id.clone(),
            sprints,
            issues,
            activity,
            mcp_clients,
            approvals,
            audit_log,
            pre_push_checks,
            repo_path,
            using_real_repo,
            repo_status,
            selected_diff_file: self.selected_diff_file.clone(),
            current_diff,
            recent_commits,
            pull_requests,
            conflicts,
            branch_committed_files,
            docs_fr: map_docs(Language::Fr),
            docs_en: map_docs(Language::En),
            docs_de: map_docs(Language::De),
            tutorial_fr: map_tutorial(Language::Fr),
            tutorial_en: map_tutorial(Language::En),
            tutorial_de: map_tutorial(Language::De),
        }
    }
}

fn empty_git() -> (
    bool,
    RepoStatus,
    FileDiff,
    Vec<CommitEntry>,
    Vec<PullRequestSummary>,
    Vec<ConflictFile>,
    Vec<String>,
) {
    (
        false,
        RepoStatus {
            branch: "main".into(),
            remote: "none".into(),
            ahead: 0,
            behind: 0,
            files: vec![],
            branches: vec!["main".into()],
            suggestion: None,
        },
        FileDiff::empty("No Git repository linked"),
        vec![],
        vec![],
        vec![],
        vec![],
    )
}

#[tauri::command]
async fn planning_updates(
    state: State<'_, AppState>,
    project_id: String,
    revision: Option<i64>,
) -> Result<Option<serde_json::Value>, String> {
    let shared = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let s = shared.lock().unwrap();
        let db = &s.storage;
        let current = db.external_revision().map_err(|e| e.to_string())?;
        if s.active_project_id != project_id || revision == Some(current) {
            return Ok(None);
        }
        let issues = db.list_issues(&project_id).map_err(|e| e.to_string())?;
        let sprints = db.list_sprints(&project_id).map_err(|e| e.to_string())?;
        let activity = db.list_activity(&project_id, 20).map_err(|e| e.to_string())?;
        let approvals = db.list_approvals().map_err(|e| e.to_string())?;
        let audit_log = db.list_audit_log(30).map_err(|e| e.to_string())?;
        let mcp_clients = db.list_mcp_clients().map_err(|e| e.to_string())?;
        Ok(Some(serde_json::json!({
            "revision": current,
            "issues": issues,
            "sprints": sprints,
            "activity": activity,
            "approvals": approvals,
            "audit_log": audit_log,
            "mcp_clients": mcp_clients
        })))
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn get_state(state: State<'_, AppState>) -> Result<AppSnapshot, String> {
    let shared = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || shared.lock().unwrap().snapshot())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn select_project(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<AppSnapshot, String> {
    let shared = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut s = shared.lock().unwrap();
        s.active_project_id = project_id;
        s.selected_diff_file = None;
        s.cached_prs.clear();
        s.snapshot()
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn refresh_pull_requests(state: State<'_, AppState>) -> Result<AppSnapshot, String> {
    let shared = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (target_pid, repo) = {
            let s = shared.lock().unwrap();
            (s.active_project_id.clone(), s.active_repo_path())
        };
        let prs = repo
            .map(|p| GitService::list_pull_requests(&p))
            .unwrap_or_default();
        let mut s = shared.lock().unwrap();
        if s.active_project_id == target_pid {
            s.cached_prs = prs;
        }
        s.snapshot()
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn create_project(
    state: State<'_, AppState>,
    name: String,
    key: String,
    repo_path: String,
) -> AppSnapshot {
    let mut s = state.0.lock().unwrap();
    let trimmed = name.trim().to_string();
    if !trimmed.is_empty() {
        let slug = trimmed
            .to_lowercase()
            .replace(|ch: char| !ch.is_alphanumeric(), "-");
        let clean_key = if key.trim().is_empty() {
            trimmed
                .chars()
                .filter(|ch| ch.is_alphabetic())
                .take(3)
                .collect::<String>()
                .to_uppercase()
        } else {
            key.trim().to_uppercase()
        };
        let id = format!("proj-{}", &uuid::Uuid::new_v4().to_string()[..8]);
        let repo = if repo_path.trim().is_empty() {
            None
        } else {
            Some(repo_path.trim().to_string())
        };
        let sprint_id = format!("sp-{}", &uuid::Uuid::new_v4().to_string()[..8]);
        let proj = Project {
            id: id.clone(),
            workspace_id: "ws-default".into(),
            name: trimmed.clone(),
            slug,
            key: if clean_key.is_empty() {
                "NX".into()
            } else {
                clean_key
            },
            repo_path: repo,
            default_branch: "main".into(),
            active_sprint_id: Some(sprint_id.clone()),
            description: format!("Local project {trimmed}"),
        };
        if s.storage.upsert_project(&proj).is_ok() {
            let sprint = Sprint {
                id: sprint_id,
                project_id: id.clone(),
                name: "Sprint 01".into(),
                date_range: "Active".into(),
                goal: format!("Initial delivery for {trimmed}"),
                active: true,
            };
            let _ = s.storage.upsert_sprint(&sprint);
            s.active_project_id = id;
            s.selected_diff_file = None;
        }
    }
    s.snapshot()
}

#[tauri::command]
fn delete_project(state: State<'_, AppState>, project_id: String) -> AppSnapshot {
    let mut s = state.0.lock().unwrap();
    let _ = s.storage.delete_project(&project_id);
    s.snapshot()
}

#[tauri::command]
async fn create_issue(
    state: State<'_, AppState>,
    title: String,
    description: String,
    status: IssueStatus,
    priority: Priority,
    estimate_hours: u32,
) -> Result<(AppSnapshot, Option<String>), String> {
    let shared = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut github_error = None;
        let t = title.trim().to_string();
        if !t.is_empty() {
            let (id, active_project_id, sprint_id, repo) = {
                let s = shared.lock().unwrap();
                let projects = s.storage.list_projects(None).unwrap_or_default();
                let prefix = projects
                    .iter()
                    .find(|p| p.id == s.active_project_id)
                    .map(|p| p.key.clone())
                    .unwrap_or_else(|| "NX".into());
                let id = s
                    .storage
                    .next_issue_id(&s.active_project_id, &prefix)
                    .unwrap_or_else(|_| format!("{prefix}-001"));
                let sprint_id = s
                    .storage
                    .list_sprints(&s.active_project_id)
                    .unwrap_or_default()
                    .into_iter()
                    .find(|sp| sp.active)
                    .map(|sp| sp.id);
                (id, s.active_project_id.clone(), sprint_id, s.active_repo_path())
            };

            let github_repo = repo.as_ref().filter(|r| GitService::has_github_remote(r));
            let (gh_num, gh_url) = if let Some(repo) = github_repo {
                match GitService::create_github_issue(repo, &format!("[{id}] {t}"), &description) {
                    Ok((n, u)) => (Some(n), Some(u)),
                    Err(e) => {
                        github_error = Some(redact_sensitive(&e.to_string()));
                        (None, None)
                    }
                }
            } else {
                (None, None)
            };

            let branch_key = gh_num
                .map(|n| n.to_string())
                .unwrap_or_else(|| id.clone());
            let branch_name = slugify_branch(&branch_key, &t);
            if let Some(ref repo) = repo {
                let _ = GitService::create_branch_ref(repo, &branch_name);
            }

            let issue = Issue {
                id: id.clone(),
                project_id: active_project_id.clone(),
                sprint_id,
                title: t.clone(),
                description,
                status,
                priority,
                difficulty: Difficulty::Medium,
                estimate_hours: estimate_hours.max(1),
                assignee: "You".into(),
                epic: None,
                branch: Some(branch_name),
                agent: None,
                labels: vec![],
                criteria: vec![],
                github_issue_number: gh_num,
                github_url: gh_url,
            };
            let s = shared.lock().unwrap();
            if s.storage.upsert_issue(&issue).is_ok() {
                let _ = s.storage.record_activity(
                    &active_project_id,
                    ActivityKind::Planning,
                    format!("Created {id}: {t}"),
                    &id,
                );
            }
        }
        Ok((shared.lock().unwrap().snapshot(), github_error))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn move_issue(state: State<'_, AppState>, issue_id: String, status: IssueStatus) -> AppSnapshot {
    let mut s = state.0.lock().unwrap();
    let prev = s
        .storage
        .list_issues(&s.active_project_id)
        .unwrap_or_default()
        .into_iter()
        .find(|i| i.id == issue_id);
    if s.storage.move_issue(&issue_id, status).is_ok() {
        if let Some(iss) = prev {
            if let (Some(gh_num), Some(repo)) = (iss.github_issue_number, s.active_repo_path()) {
                if status == IssueStatus::Done && iss.status != IssueStatus::Done {
                    let _ = GitService::close_github_issue(&repo, gh_num);
                } else if status != IssueStatus::Done && iss.status == IssueStatus::Done {
                    let _ = GitService::reopen_github_issue(&repo, gh_num);
                }
            }
        }
    }
    s.snapshot()
}

#[tauri::command]
async fn update_issue(
    state: State<'_, AppState>,
    issue_id: String,
    title: String,
    description: String,
    estimate_hours: u32,
) -> Result<AppSnapshot, String> {
    let shared = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let gh_sync = {
            let s = shared.lock().unwrap();
            if let Some(mut iss) = s
                .storage
                .list_issues(&s.active_project_id)
                .unwrap_or_default()
                .into_iter()
                .find(|i| i.id == issue_id)
            {
                if !title.trim().is_empty() {
                    iss.title = title.trim().to_string();
                }
                iss.description = description;
                iss.estimate_hours = estimate_hours.max(1);
                let _ = s.storage.upsert_issue(&iss);
                iss.github_issue_number
                    .zip(s.active_repo_path())
                    .map(|(gh_num, repo)| {
                        let gh_title = if iss.title.starts_with('[') {
                            iss.title.clone()
                        } else {
                            format!("[{}] {}", iss.id, iss.title)
                        };
                        (repo, gh_num, gh_title, iss.description.clone())
                    })
            } else {
                None
            }
        };

        if let Some((repo, gh_num, gh_title, gh_body)) = gh_sync {
            let _ = GitService::update_github_issue(&repo, gh_num, &gh_title, &gh_body);
        }

        Ok(shared.lock().unwrap().snapshot())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn delete_issue(
    state: State<'_, AppState>,
    issue_id: String,
    delete_on_github: Option<bool>,
) -> Result<(AppSnapshot, String), String> {
    let shared = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (repo, gh_num) = {
            let mut s = shared.lock().unwrap();
            let gh_num = s
                .storage
                .list_issues(&s.active_project_id)
                .unwrap_or_default()
                .into_iter()
                .find(|i| i.id == issue_id)
                .and_then(|i| i.github_issue_number);
            let repo = s.active_repo_path();
            let _ = s.storage.delete_issue(&issue_id);
            if let Some(n) = gh_num {
                s.dismissed_gh.insert(n);
                save_dismissed_gh(&s.dismissed_gh);
            }
            (repo, gh_num)
        };

        let mut msg = format!("Deleted {issue_id}");
        if delete_on_github.unwrap_or(true) {
            if let (Some(r), Some(n)) = (repo, gh_num) {
                match GitService::delete_github_issue(&r, n) {
                    Ok(gh_msg) => msg = format!("Deleted {issue_id} · {gh_msg}"),
                    Err(e) => msg = format!("Deleted {issue_id} locally (GitHub: {e})"),
                }
            }
        }
        let snap = shared.lock().unwrap().snapshot();
        Ok((snap, msg))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn move_file_to_issue_branch(
    state: State<'_, AppState>,
    file_path: String,
    issue_id: String,
) -> Result<(AppSnapshot, String), String> {
    let shared = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (repo, branch) = {
            let s = shared.lock().unwrap();
            let Some(repo) = s.active_repo_path() else {
                return Err("No Git repository linked to this project.".into());
            };
            let mut issue = s
                .storage
                .list_issues(&s.active_project_id)
                .unwrap_or_default()
                .into_iter()
                .find(|i| i.id == issue_id)
                .ok_or_else(|| format!("Issue {issue_id} not found"))?;
            let branch = match issue.branch.clone() {
                Some(b) if !b.trim().is_empty() => b,
                _ => {
                    let key = issue
                        .github_issue_number
                        .map(|n| n.to_string())
                        .unwrap_or_else(|| issue.id.clone());
                    let b = slugify_branch(&key, &issue.title);
                    issue.branch = Some(b.clone());
                    let _ = s.storage.upsert_issue(&issue);
                    b
                }
            };
            (repo, branch)
        };

        if GitService::switch_branch(&repo, &branch).is_err() {
            GitService::create_branch(&repo, &branch).map_err(|e| e.to_string())?;
        }
        GitService::stage_file(&repo, &file_path).map_err(|e| e.to_string())?;
        let mut s = shared.lock().unwrap();
        s.selected_diff_file = Some(file_path.clone());
        let snap = s.snapshot();
        Ok((
            snap,
            format!("Moved {file_path} onto {branch} and staged it"),
        ))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn stage_code_blocks(
    state: State<'_, AppState>,
    file_path: String,
    selected_new_lines: Vec<u32>,
    selected_old_lines: Vec<u32>,
) -> Result<(AppSnapshot, String), String> {
    let shared = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let repo = {
            let s = shared.lock().unwrap();
            s.active_repo_path()
                .ok_or_else(|| "No Git repository linked to this project.".to_string())?
        };
        let count = GitService::stage_selected_lines(
            &repo,
            &file_path,
            &selected_new_lines,
            &selected_old_lines,
        )
        .map_err(|e| e.to_string())?;
        let mut s = shared.lock().unwrap();
        s.selected_diff_file = Some(file_path.clone());
        let snap = s.snapshot();
        Ok((
            snap,
            format!("Staged {count} selected line(s) from {file_path}"),
        ))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn move_blocks_to_issue_branch(
    state: State<'_, AppState>,
    file_path: String,
    issue_id: String,
    selected_new_lines: Vec<u32>,
    selected_old_lines: Vec<u32>,
) -> Result<(AppSnapshot, String), String> {
    let shared = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (repo, branch) = {
            let s = shared.lock().unwrap();
            let Some(repo) = s.active_repo_path() else {
                return Err("No Git repository linked to this project.".into());
            };
            let mut issue = s
                .storage
                .list_issues(&s.active_project_id)
                .unwrap_or_default()
                .into_iter()
                .find(|i| i.id == issue_id)
                .ok_or_else(|| format!("Issue {issue_id} not found"))?;
            let branch = match issue.branch.clone() {
                Some(b) if !b.trim().is_empty() => b,
                _ => {
                    let key = issue
                        .github_issue_number
                        .map(|n| n.to_string())
                        .unwrap_or_else(|| issue.id.clone());
                    let b = slugify_branch(&key, &issue.title);
                    issue.branch = Some(b.clone());
                    let _ = s.storage.upsert_issue(&issue);
                    b
                }
            };
            (repo, branch)
        };

        if GitService::switch_branch(&repo, &branch).is_err() {
            GitService::create_branch(&repo, &branch).map_err(|e| e.to_string())?;
        }
        let count = GitService::stage_selected_lines(
            &repo,
            &file_path,
            &selected_new_lines,
            &selected_old_lines,
        )
        .map_err(|e| e.to_string())?;
        let mut s = shared.lock().unwrap();
        s.selected_diff_file = Some(file_path.clone());
        let snap = s.snapshot();
        Ok((
            snap,
            format!("Staged {count} line(s) from {file_path} onto {branch}"),
        ))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn ship_issue_pr(
    state: State<'_, AppState>,
    issue_id: String,
) -> Result<(AppSnapshot, String), String> {
    let shared = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (repo, issue, base_branch, checks) = {
            let s = shared.lock().unwrap();
            let Some(repo) = s.active_repo_path() else {
                return Err("No Git repository linked to this project.".into());
            };
            let issue = s
                .storage
                .list_issues(&s.active_project_id)
                .unwrap_or_default()
                .into_iter()
                .find(|i| i.id == issue_id)
                .ok_or_else(|| format!("Issue {issue_id} not found"))?;
            let base_branch = s
                .storage
                .list_projects(None)
                .unwrap_or_default()
                .into_iter()
                .find(|p| p.id == s.active_project_id)
                .map(|p| p.default_branch)
                .unwrap_or_else(|| "main".into());
            let checks = s
                .storage
                .list_checks(&s.active_project_id)
                .unwrap_or_default();
            (repo, issue, base_branch, checks)
        };

        for mut chk in checks {
            if chk.enabled && chk.required_before_push {
                let revision=GitService::check_revision(&repo);
                let (ok, out) = GitService::run_shell_check(&repo, &chk.command);
                let out=format!("[Naxios revision {revision}]\n{out}");
                chk.last_status = if ok {
                    CheckStatus::Passed
                } else {
                    CheckStatus::Failed
                };
                chk.last_output = out;
                let _ = shared.lock().unwrap().storage.upsert_check(&chk);
                if !ok {
                    return Err(format!("Ship blocked: check '{}' failed.", chk.name));
                }
            }
        }

        let current_branch = GitService::status(&repo)
            .map(|st| st.branch)
            .unwrap_or_else(|_| issue.branch.clone().unwrap_or_else(|| "main".into()));
        // C7: Never ship & close an issue using a different checked-out branch.
        if let Some(expected_branch) = issue.branch.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            if current_branch != expected_branch {
                return Err(format!(
                    "Branch mismatch: checked out on '{current_branch}', but {} belongs to '{expected_branch}'. Switch branches first.",
                    issue.id
                ));
            }
        }
        let pr_title = format!("feat: {} ({})", issue.title, issue.id);
        let pr_body = if let Some(gh_num) = issue.github_issue_number {
            format!("Closes #{gh_num}\n\nShipped directly from Naxios ({}).", issue.id)
        } else {
            format!("Shipped directly from Naxios ({}).", issue.id)
        };

        let pr_url = GitService::ship_pr_and_merge(
            &repo,
            &current_branch,
            &pr_title,
            &pr_body,
            &base_branch,
        )
        .map_err(|e| e.to_string())?;

        if let Some(gh_num) = issue.github_issue_number {
            let _ = GitService::close_github_issue(&repo, gh_num);
        }

        let snap = {
            let mut s = shared.lock().unwrap();
            let _ = s.storage.move_issue(&issue.id, IssueStatus::Done);
            let _ = s.storage.record_activity(
                &s.active_project_id,
                ActivityKind::Git,
                format!("Shipped & merged PR for {}: {}", issue.id, issue.title),
                &issue.id,
            );
            s.snapshot()
        };
        Ok((snap, format!("Merged PR & marked {} Done ({pr_url})", issue.id)))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn assign_issue_sprint(
    state: State<'_, AppState>,
    issue_id: String,
    sprint_id: Option<String>,
) -> AppSnapshot {
    let mut s = state.0.lock().unwrap();
    if let Some(mut iss) = s
        .storage
        .list_issues(&s.active_project_id)
        .unwrap_or_default()
        .into_iter()
        .find(|i| i.id == issue_id)
    {
        iss.sprint_id = sprint_id;
        let _ = s.storage.upsert_issue(&iss);
    }
    s.snapshot()
}

#[tauri::command]
fn toggle_criterion(
    state: State<'_, AppState>,
    issue_id: String,
    criterion_id: String,
) -> AppSnapshot {
    let mut s = state.0.lock().unwrap();
    let _ = s.storage.toggle_criterion(&issue_id, &criterion_id);
    s.snapshot()
}

#[tauri::command]
fn add_criterion(state: State<'_, AppState>, issue_id: String, text: String) -> AppSnapshot {
    let mut s = state.0.lock().unwrap();
    let t = text.trim().to_string();
    if !t.is_empty() {
        if let Some(mut iss) = s
            .storage
            .list_issues(&s.active_project_id)
            .unwrap_or_default()
            .into_iter()
            .find(|i| i.id == issue_id)
        {
            iss.criteria.push(AcceptanceCriterion {
                id: format!("c-{}", &uuid::Uuid::new_v4().to_string()[..8]),
                text: t,
                completed: false,
            });
            let _ = s.storage.upsert_issue(&iss);
        }
    }
    s.snapshot()
}

#[tauri::command]
fn add_label(state: State<'_, AppState>, issue_id: String, label: String) -> AppSnapshot {
    let mut s = state.0.lock().unwrap();
    let l = label.trim().to_string();
    if !l.is_empty() {
        if let Some(mut iss) = s
            .storage
            .list_issues(&s.active_project_id)
            .unwrap_or_default()
            .into_iter()
            .find(|i| i.id == issue_id)
        {
            if !iss.labels.iter().any(|x| x.eq_ignore_ascii_case(&l)) {
                iss.labels.push(l);
                let _ = s.storage.upsert_issue(&iss);
            }
        }
    }
    s.snapshot()
}

#[tauri::command]
fn remove_label(state: State<'_, AppState>, issue_id: String, label: String) -> AppSnapshot {
    let mut s = state.0.lock().unwrap();
    if let Some(mut iss) = s
        .storage
        .list_issues(&s.active_project_id)
        .unwrap_or_default()
        .into_iter()
        .find(|i| i.id == issue_id)
    {
        iss.labels.retain(|x| x != &label);
        let _ = s.storage.upsert_issue(&iss);
    }
    s.snapshot()
}

#[tauri::command]
fn list_comments(state: State<'_, AppState>, issue_id: String) -> Vec<IssueComment> {
    state
        .0
        .lock()
        .unwrap()
        .storage
        .list_comments(&issue_id)
        .unwrap_or_default()
}

#[tauri::command]
fn add_comment(state: State<'_, AppState>, issue_id: String, body: String) -> Vec<IssueComment> {
    let s = state.0.lock().unwrap();
    if !body.trim().is_empty() {
        let _ = s.storage.add_comment(&issue_id, "You", body.trim());
    }
    s.storage.list_comments(&issue_id).unwrap_or_default()
}

#[tauri::command]
fn create_sprint(state: State<'_, AppState>, name: String, goal: String) -> AppSnapshot {
    let mut s = state.0.lock().unwrap();
    if !name.trim().is_empty() {
        let sp = Sprint {
            id: format!("sp-{}", &uuid::Uuid::new_v4().to_string()[..8]),
            project_id: s.active_project_id.clone(),
            name: name.trim().to_string(),
            date_range: "2 weeks".into(),
            goal: goal.trim().to_string(),
            active: false,
        };
        let _ = s.storage.upsert_sprint(&sp);
    }
    s.snapshot()
}

#[tauri::command]
fn activate_sprint(state: State<'_, AppState>, sprint_id: String) -> AppSnapshot {
    let mut s = state.0.lock().unwrap();
    let pid = s.active_project_id.clone();
    let _ = s.storage.set_active_sprint(&pid, &sprint_id);
    s.snapshot()
}

#[tauri::command]
async fn delete_sprint(
    state: State<'_, AppState>,
    sprint_id: String,
) -> Result<AppSnapshot, String> {
    let shared = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut s = shared.lock().unwrap();
        if !s
            .storage
            .list_sprints(&s.active_project_id)
            .unwrap_or_default()
            .iter()
            .any(|sp| sp.id == sprint_id)
        {
            return Err("Sprint does not belong to the active project.".into());
        }
        s.storage
            .delete_sprint(&sprint_id)
            .map_err(|e| e.to_string())?;
        Ok(s.snapshot())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn sync_github_issues(
    state: State<'_, AppState>,
) -> Result<(AppSnapshot, String), String> {
    let shared = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (target_pid, repo) = {
            let s = shared.lock().unwrap();
            let repo = s.active_repo_path().ok_or_else(|| {
                "Attach a local GitHub repository to this project first (Git tab).".to_string()
            })?;
            (s.active_project_id.clone(), repo)
        };
        let gh_issues = GitService::list_github_issues(&repo).map_err(|e| e.to_string())?;
        let mut s = shared.lock().unwrap();
        let existing = s
            .storage
            .list_issues(&target_pid)
            .unwrap_or_default();
        let projects = s.storage.list_projects(None).unwrap_or_default();
        let prefix = projects
            .iter()
            .find(|p| p.id == target_pid)
            .map(|p| p.key.clone())
            .unwrap_or_else(|| "NX".into());
        let active_sprint_id = s
            .storage
            .list_sprints(&target_pid)
            .unwrap_or_default()
            .into_iter()
            .find(|sp| sp.active)
            .map(|sp| sp.id);
        let mut imported = 0usize;
        for gh in gh_issues {
            if s.dismissed_gh.contains(&gh.number)
                || existing
                    .iter()
                    .any(|i| i.github_issue_number == Some(gh.number))
            {
                continue;
            }
            // Naxios is publishing this one: link it instead of importing a copy.
            if let Some(own) = existing
                .iter()
                .find(|i| i.github_issue_number.is_none() && i.github_title() == gh.title)
            {
                if let Ok(mut linked) = s.storage.get_issue(&own.id) {
                    linked.github_issue_number = Some(gh.number);
                    linked.github_url = Some(gh.url);
                    let _ = s.storage.upsert_issue(&linked);
                }
                continue;
            }
            let id = s
                .storage
                .next_issue_id(&target_pid, &prefix)
                .unwrap_or_else(|_| format!("{prefix}-{}", gh.number));
            let status = if gh.state.eq_ignore_ascii_case("CLOSED") {
                IssueStatus::Done
            } else {
                IssueStatus::Todo
            };
            let issue = Issue {
                id,
                project_id: target_pid.clone(),
                sprint_id: active_sprint_id.clone(),
                title: gh.title,
                description: String::new(),
                status,
                priority: Priority::Medium,
                difficulty: Difficulty::Medium,
                estimate_hours: 2,
                assignee: "You".into(),
                epic: None,
                branch: None,
                agent: None,
                labels: vec!["github".into()],
                criteria: vec![],
                github_issue_number: Some(gh.number),
                github_url: Some(gh.url),
            };
            if s.storage.upsert_issue(&issue).is_ok() {
                imported += 1;
            }
        }
        let snap = s.snapshot();
        Ok((snap, format!("Synced {imported} new GitHub issue(s).")))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Publishes the issues the user confirmed. Only ever started from the confirmation dialog.
#[tauri::command]
async fn publish_local_issues(
    state: State<'_, AppState>,
    project_id: String,
    issue_ids: Vec<String>,
) -> Result<(AppSnapshot, String), String> {
    let shared = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        // Own connection: the app stays usable while GitHub answers.
        let storage = Storage::open_default().map_err(|e| e.to_string())?;
        let repo = storage
            .list_projects(None)
            .map_err(|e| e.to_string())?
            .into_iter()
            .find(|p| p.id == project_id)
            .and_then(|p| p.repo_path)
            .map(|r| PathBuf::from(r.trim()))
            .filter(|r| GitService::has_github_remote(r))
            .ok_or("This project is not linked to a GitHub repository.")?;
        let (sent, result) = publish::publish(
            &storage,
            &project_id,
            &issue_ids,
            |title, body| GitService::create_github_issue(&repo, title, body),
            |number| GitService::close_github_issue(&repo, number),
        );
        if sent > 0 {
            let _ = storage.record_activity(
                &project_id,
                ActivityKind::Planning,
                format!("Sent {sent} issue(s) to GitHub"),
                "GitHub",
            );
        }
        let message = match result {
            Ok(()) => format!("Sent {sent} issue(s) to GitHub."),
            Err(e) => format!(
                "Sent {sent} issue(s), then stopped: {}. Click Sync GitHub to continue.",
                redact_sensitive(&e.to_string())
            ),
        };
        Ok((shared.lock().unwrap().snapshot(), message))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn attach_repo(state: State<'_, AppState>, path: String) -> Result<AppSnapshot, String> {
    let shared = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut s = shared.lock().unwrap();
        let _ = s
            .storage
            .attach_repository(&s.active_project_id, path.trim());
        s.selected_diff_file = None;
        s.snapshot()
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn select_diff_file(state: State<'_, AppState>, path: String) -> Result<AppSnapshot, String> {
    let shared = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut s = shared.lock().unwrap();
        s.selected_diff_file = Some(path);
        s.snapshot()
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn stage_file(state: State<'_, AppState>, path: String) -> Result<AppSnapshot, String> {
    let shared = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let repo = shared.lock().unwrap().active_repo_path();
        if let Some(repo) = repo {
            GitService::stage_file(&repo, &path).map_err(|e| e.to_string())?;
        }
        Ok(shared.lock().unwrap().snapshot())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn unstage_file(state: State<'_, AppState>, path: String) -> Result<AppSnapshot, String> {
    let shared = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let repo = shared.lock().unwrap().active_repo_path();
        if let Some(repo) = repo {
            GitService::unstage_file(&repo, &path).map_err(|e| e.to_string())?;
        }
        Ok(shared.lock().unwrap().snapshot())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn commit_changes(
    state: State<'_, AppState>,
    message: String,
) -> Result<(AppSnapshot, String), String> {
    let shared = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let repo = shared
            .lock()
            .unwrap()
            .active_repo_path()
            .ok_or_else(|| "No Git repository linked to this project.".to_string())?;
        let out = GitService::commit(&repo, message.trim()).map_err(|e| e.to_string())?;
        let snap = shared.lock().unwrap().snapshot();
        Ok((snap, out))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn task_action(state:State<'_,AppState>,project_id:String,action:String,payload:serde_json::Value)->Result<serde_json::Value,String>{
    let shared=state.0.clone();
    tauri::async_runtime::spawn_blocking(move ||{
        let s=shared.lock().unwrap();
        if s.active_project_id!=project_id{return Err("Project changed".into())}
        if action.starts_with("local_") {
            use naxios_mcp::local_ai;
            if action=="local_models" {
                drop(s);
                let port=payload["port"].as_u64().and_then(|n|u16::try_from(n).ok()).ok_or("Invalid port")?;
                return local_ai::models(payload["provider"].as_str().unwrap_or(""),port)
                    .map(|v|serde_json::json!(v)).map_err(|e|e.to_string());
            }
            if action=="local_run" {
                let request=local_ai::prepare(&s.storage,&project_id,&payload,false).map_err(|e|e.to_string())?;
                drop(s);
                return request.run().map_err(|e|e.to_string());
            }
            return local_ai::configure(&s.storage,&project_id,&action,&payload).map_err(|e|e.to_string());
        }
        if action.starts_with("focus_"){return focus::dispatch(&s,&action,&payload)}
        tasks::dispatch(&s,&action,payload,shared.clone())
    }).await.map_err(|e|e.to_string())?
}

#[tauri::command]
async fn git_workspace(
    state: State<'_, AppState>,
    project_id: String,
    repo_path: String,
    action: String,
    a: String,
    b: String,
) -> Result<serde_json::Value, String> {
    let repo = {
        let s = state.0.lock().unwrap();
        let repo = s.active_repo_path().ok_or("No linked repository")?;
        if project_id != s.active_project_id || repo != PathBuf::from(repo_path) {
            return Err("Project changed. Refresh the workspace.".into());
        }
        repo
    };
    tauri::async_runtime::spawn_blocking(move || {
        match action.as_str() {
            "groups" => GitService::group_plan(&repo,a=="include"),
            "draft_preview" => {
                let draft = serde_json::from_str(&b).map_err(|e|e.to_string())?;
                GitService::draft_checkout_preview(&repo,&a,&draft)
            }
            "prepare_draft" => {
                let review = serde_json::from_str(&a).map_err(|e|e.to_string())?;
                GitService::prepare_draft(&repo,&review)
            }
            "sequence_preview" => {
                let drafts = serde_json::from_str(&b).map_err(|e|e.to_string())?;
                GitService::sequence_preview(&repo,&a,&drafts)
            }
            "resume_sequence" => {
                let review=serde_json::from_str(&a).map_err(|e|e.to_string())?;
                GitService::resume_sequence(&repo,&review)
            }
            "commit_sequence" => {
                let review = serde_json::from_str(&a).map_err(|e|e.to_string())?;
                GitService::commit_sequence(&repo,&review)
            }
            "restore_reviewed" => {
                let review = serde_json::from_str(&a).map_err(|e|e.to_string())?;
                GitService::restore_reviewed(&repo,&review)
            }
            "abort_reviewed" => {
                let review = serde_json::from_str(&a).map_err(|e|e.to_string())?;
                GitService::abort_reviewed(&repo,&review).map(serde_json::Value::String)
            }
            "move_local_branch" | "apply_revert" => {
                let review = serde_json::from_str(&a).map_err(|e| e.to_string())?;
                if action == "apply_revert" {
                    GitService::apply_revert(&repo, &review)
                } else {
                    GitService::move_local_branch(&repo, &review, &b)
                }.map(serde_json::Value::String)
            }
            "stage_group" => {
                let ids: Vec<usize> = serde_json::from_str(&b).map_err(|e|e.to_string())?;
                GitService::stage_group(&repo, &a, &ids).map(serde_json::Value::from)
            }
            "restore_hunk" => {
                let preview = serde_json::from_str(&a).map_err(|e| e.to_string())?;
                let number = b.parse::<usize>().map_err(|e| e.to_string())?;
                GitService::restore_hunk(&repo, &preview, number).map(serde_json::Value::String)
            }
            "restore_index" => {
                let preview = serde_json::from_str(&a).map_err(|e| e.to_string())?;
                GitService::restore_index(&repo, &preview).map(serde_json::Value::String)
            }
            "merge_reviewed" => {
                let request = serde_json::from_str(&a).map_err(|e| e.to_string())?;
                GitService::merge_reviewed(&repo,&request).map(serde_json::Value::String)
            }
            "apply_preview" => {
                let preview = serde_json::from_str(&a).map_err(|e| e.to_string())?;
                GitService::apply_preview(&repo, &preview).map(serde_json::Value::String)
            }
            "checkpoint" => {
                let review = if a == "include" {
                    Some(serde_json::from_str(&b).map_err(|e|e.to_string())?)
                } else { None };
                GitService::capture_reviewed(&repo,"Manual",review.as_ref()).map(serde_json::Value::String)
            }
            "pin" | "unpin" => GitService::set_pin(&repo,&a,action=="pin").map(serde_json::Value::String),
            "archive" => {
                let ids:Vec<String> = serde_json::from_str(&b).map_err(|e|e.to_string())?;
                GitService::archive_points(&repo,&ids,a.parse().unwrap_or(0)).map(serde_json::Value::String)
            }
            "unarchive" => GitService::unarchive_point(&repo,&a).map(serde_json::Value::String),
            "recover" => GitService::recover(&repo, &a).map(serde_json::Value::String),
            "provision_worktree" => {
                let review=serde_json::from_str(&a).map_err(|e|e.to_string())?;
                GitService::provision_worktree(&repo,&review).map(serde_json::Value::String)
            }
            "retire_worktree" => {
                let review=serde_json::from_str(&a).map_err(|e|e.to_string())?;
                GitService::retire_worktree(&repo,&review).map(serde_json::Value::String)
            }
            "open_worktree" | "edit_worktree" => {
                let rows=GitService::inspect(&repo,"worktree_inventory","","").map_err(|e|e.to_string())?;
                if !rows.as_array().unwrap().iter().any(|row|row["path"]==a&&row["missing"]==false&&row["detail"].is_object()){
                    return Err("Worktree missing. Refresh the list.".to_owned())
                }
                let opener=if cfg!(windows){"explorer.exe"}else if cfg!(target_os="macos"){"open"}else{"xdg-open"};
                std::process::Command::new(if action=="edit_worktree"{tasks::editor()?}else{PathBuf::from(opener)}).arg(PathBuf::from(&a)).spawn().map_err(|e|e.to_string())?;
                Ok(serde_json::Value::String(format!("Opened {a}")))
            }
            "isolate" => GitService::isolated_checkout(&repo, &a, &b)
                .map(serde_json::Value::String),
            _ => GitService::inspect(&repo, &action, &a, &b),
        }.map_err(|e| e.to_string())
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn git_fetch(state: State<'_, AppState>) -> Result<(AppSnapshot, String), String> {
    let shared = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let repo = shared
            .lock()
            .unwrap()
            .active_repo_path()
            .ok_or_else(|| "No Git repository linked.".to_string())?;
        let out = GitService::fetch(&repo).map_err(|e| e.to_string())?;
        let snap = shared.lock().unwrap().snapshot();
        Ok((snap, out))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn git_push(state: State<'_, AppState>) -> Result<(AppSnapshot, String), String> {
    let shared = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (repo, checks) = {
            let s = shared.lock().unwrap();
            let repo = s
                .active_repo_path()
                .ok_or_else(|| "No Git repository linked.".to_string())?;
            let checks = s
                .storage
                .list_checks(&s.active_project_id)
                .unwrap_or_default();
            (repo, checks)
        };
        for mut chk in checks {
            if chk.enabled && chk.required_before_push {
                let revision=GitService::check_revision(&repo);
                let (ok, out) = GitService::run_shell_check(&repo, &chk.command);
                let out=format!("[Naxios revision {revision}]\n{out}");
                chk.last_status = if ok {
                    CheckStatus::Passed
                } else {
                    CheckStatus::Failed
                };
                chk.last_output = out;
                let _ = shared.lock().unwrap().storage.upsert_check(&chk);
                if !ok {
                    return Err(format!("Push blocked: check '{}' failed.", chk.name));
                }
            }
        }
        let out = GitService::push(&repo).map_err(|e| e.to_string())?;
        let snap = shared.lock().unwrap().snapshot();
        Ok((snap, out))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn switch_branch(
    state: State<'_, AppState>,
    branch: String,
) -> Result<(AppSnapshot, String), String> {
    let shared = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let repo = shared
            .lock()
            .unwrap()
            .active_repo_path()
            .ok_or_else(|| "No Git repository linked.".to_string())?;
        GitService::switch_branch(&repo, &branch).map_err(|e| e.to_string())?;
        let snap = shared.lock().unwrap().snapshot();
        Ok((snap, format!("Switched to {branch}")))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn create_branch(
    state: State<'_, AppState>,
    name: String,
) -> Result<(AppSnapshot, String), String> {
    let shared = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let repo = shared
            .lock()
            .unwrap()
            .active_repo_path()
            .ok_or_else(|| "No Git repository linked.".to_string())?;
        GitService::create_branch(&repo, name.trim()).map_err(|e| e.to_string())?;
        let snap = shared.lock().unwrap().snapshot();
        Ok((snap, format!("Created & switched to {name}")))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn merge_from_main(state: State<'_, AppState>) -> Result<(AppSnapshot, String), String> {
    let shared = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (repo, base_branch) = {
            let s = shared.lock().unwrap();
            let repo = s
                .active_repo_path()
                .ok_or_else(|| "No Git repository linked.".to_string())?;
            let base = s
                .storage
                .list_projects(None)
                .unwrap_or_default()
                .into_iter()
                .find(|p| p.id == s.active_project_id)
                .map(|p| p.default_branch)
                .unwrap_or_else(|| "main".into());
            (repo, base)
        };
        let (_conflicts, msg) =
            GitService::merge_from_base(&repo, &base_branch).map_err(|e| e.to_string())?;
        let snap = shared.lock().unwrap().snapshot();
        Ok((snap, msg))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn resolve_conflict(
    state: State<'_, AppState>,
    path: String,
    mode: String,
) -> Result<(AppSnapshot, String), String> {
    let shared = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let repo = shared
            .lock()
            .unwrap()
            .active_repo_path()
            .ok_or_else(|| "No Git repository linked.".to_string())?;
        let res = match mode.as_str() {
            "ours" => ConflictResolution::Ours,
            "theirs" => ConflictResolution::Theirs,
            "both" => ConflictResolution::Both,
            _ => return Err(format!("Invalid conflict resolution mode: {mode}")),
        };
        let rp_str = repo.to_string_lossy().into_owned();
        naxios_storage::with_repo_lock(&rp_str, || {
            GitService::resolve_conflict(&repo, &path, res)
        })
        .map_err(|e| e.to_string())?;
        let snap = shared.lock().unwrap().snapshot();
        Ok((snap, format!("Resolved {path}")))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn add_check(state: State<'_, AppState>, name: String, command: String) -> AppSnapshot {
    let mut s = state.0.lock().unwrap();
    if !name.trim().is_empty() && !command.trim().is_empty() {
        let chk = PrePushCheck {
            id: format!("chk-{}", &uuid::Uuid::new_v4().to_string()[..8]),
            project_id: s.active_project_id.clone(),
            name: name.trim().to_string(),
            command: command.trim().to_string(),
            enabled: true,
            required_before_push: true,
            last_status: CheckStatus::Idle,
            last_output: String::new(),
        };
        let _ = s.storage.upsert_check(&chk);
    }
    s.snapshot()
}

#[tauri::command]
fn toggle_check(state: State<'_, AppState>, id: String, field: String) -> AppSnapshot {
    let mut s = state.0.lock().unwrap();
    if let Some(mut chk) = s
        .storage
        .list_checks(&s.active_project_id)
        .unwrap_or_default()
        .into_iter()
        .find(|c| c.id == id)
    {
        if field == "enabled" {
            chk.enabled = !chk.enabled;
        } else {
            chk.required_before_push = !chk.required_before_push;
        }
        let _ = s.storage.upsert_check(&chk);
    }
    s.snapshot()
}

#[tauri::command]
fn delete_check(state: State<'_, AppState>, id: String) -> AppSnapshot {
    let mut s = state.0.lock().unwrap();
    if s.storage
        .list_checks(&s.active_project_id)
        .unwrap_or_default()
        .iter()
        .any(|c| c.id == id)
    {
        let _ = s.storage.delete_check(&id);
    }
    s.snapshot()
}

#[tauri::command]
async fn run_check(
    state: State<'_, AppState>,
    id: Option<String>,
) -> Result<AppSnapshot, String> {
    let shared = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (repo, checks) = {
            let s = shared.lock().unwrap();
            let repo = s
                .active_repo_path()
                .ok_or_else(|| "No Git repository linked to this project.".to_string())?;
            let checks = s
                .storage
                .list_checks(&s.active_project_id)
                .unwrap_or_default();
            (repo, checks)
        };
        for mut chk in checks {
            let should_run = match &id {
                Some(target) => &chk.id == target && chk.enabled,
                None => chk.enabled,
            };
            if should_run {
                let revision=GitService::check_revision(&repo);
                let (ok, out) = GitService::run_shell_check(&repo, &chk.command);
                let out=format!("[Naxios revision {revision}]\n{out}");
                chk.last_status = if ok {
                    CheckStatus::Passed
                } else {
                    CheckStatus::Failed
                };
                chk.last_output = out;
                let _ = shared.lock().unwrap().storage.upsert_check(&chk);
            }
        }
        Ok(shared.lock().unwrap().snapshot())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn cycle_permission(
    state: State<'_, AppState>,
    client_id: String,
    capability: Capability,
) -> AppSnapshot {
    let mut s = state.0.lock().unwrap();
    if let Ok(mut client) = s.storage.get_mcp_client(&client_id) {
        let cur = client
            .permissions
            .get(&capability)
            .copied()
            .unwrap_or(PermissionLevel::Blocked);
        client.permissions.insert(capability, cur.cycle());
        let _ = s.storage.upsert_mcp_client(&client);
    }
    s.snapshot()
}

#[tauri::command]
fn resolve_approval(
    state: State<'_, AppState>,
    approval_id: String,
    approved: bool,
) -> AppSnapshot {
    let mut s = state.0.lock().unwrap();
    let _ = s.storage.resolve_approval(&approval_id, approved);
    s.snapshot()
}

#[tauri::command]
fn storage_diagnose(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let s = state.0.lock().unwrap();
    let diag = s.storage.diagnose().map_err(|e| e.to_string())?;
    serde_json::to_value(diag).map_err(|e| e.to_string())
}

#[tauri::command]
fn reconcile_sprints(state: State<'_, AppState>) -> Result<(AppSnapshot, serde_json::Value), String> {
    let mut s = state.0.lock().unwrap();
    let rec = s.storage.reconcile_active_sprints().map_err(|e| e.to_string())?;
    let val = serde_json::to_value(rec).map_err(|e| e.to_string())?;
    Ok((s.snapshot(), val))
}

#[tauri::command]
fn storage_backup(state: State<'_, AppState>, dest_path: String) -> Result<String, String> {
    let s = state.0.lock().unwrap();
    let saved = s.storage.backup_to(dest_path.trim()).map_err(|e| e.to_string())?;
    Ok(saved.to_string_lossy().into_owned())
}

#[tauri::command]
fn storage_export_redacted(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let s = state.0.lock().unwrap();
    s.storage.export_redacted().map_err(|e| e.to_string())
}

#[tauri::command]
fn sprint_capacity(
    state: State<'_, AppState>,
    capacity_hours: u32,
    sprint_id: Option<String>,
) -> Result<serde_json::Value, String> {
    let s = state.0.lock().unwrap();
    let issues: Vec<Issue> = s
        .storage
        .list_issues(&s.active_project_id)
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter(|i| sprint_id.as_deref().is_none_or(|sid| i.sprint_id.as_deref() == Some(sid)))
        .collect();
    let report = SprintCapacityReport::compute(capacity_hours, &issues);
    serde_json::to_value(report).map_err(|e| e.to_string())
}

#[tauri::command]
fn compute_roadmap_schedule(tasks: Vec<ScheduleTask>) -> Result<serde_json::Value, String> {
    let report = compute_schedule(&tasks).map_err(|e| e.to_string())?;
    serde_json::to_value(report).map_err(|e| e.to_string())
}

#[tauri::command]
fn scan_pre_commit_secrets(
    staged: Vec<(String, String)>,
    working: Vec<(String, String)>,
) -> Result<serde_json::Value, String> {
    let s_refs: Vec<(&str, &str)> = staged.iter().map(|(p, c)| (p.as_str(), c.as_str())).collect();
    let w_refs: Vec<(&str, &str)> = working.iter().map(|(p, c)| (p.as_str(), c.as_str())).collect();
    let report = scan_pre_commit(&s_refs, &w_refs);
    serde_json::to_value(report).map_err(|e| e.to_string())
}

#[tauri::command]
fn validate_review_gate(
    author: String,
    reviewer: String,
    reviewed_sha: String,
    current_sha: String,
    tests_passed: bool,
) -> Result<String, String> {
    validate_independent_review(&author, &reviewer, &reviewed_sha, &current_sha, tests_passed)
        .map_err(|e| e.to_string())?;
    Ok("Independent review gate passed".into())
}

#[tauri::command]
fn recommend_release_version(
    base_tag: String,
    commits: Vec<String>,
) -> Result<serde_json::Value, String> {
    let refs: Vec<&str> = commits.iter().map(String::as_str).collect();
    let rec = recommend_semver(&base_tag, &refs).map_err(|e| e.to_string())?;
    serde_json::to_value(rec).map_err(|e| e.to_string())
}

#[tauri::command]
fn merge_changelog_notes(existing_md: String, entries: Vec<String>) -> String {
    let refs: Vec<&str> = entries.iter().map(String::as_str).collect();
    merge_changelog_draft(&existing_md, &refs)
}

#[tauri::command]
async fn mcp_registration(action:String,expected:String)->Result<serde_json::Value,String>{
    tauri::async_runtime::spawn_blocking(move ||registration::manage(&action,&expected)).await.map_err(|e|e.to_string())?
}

fn main() {
    if std::env::current_exe().ok().and_then(|p|p.file_stem().map(|n|n=="naxios-mcp"))==Some(true) {
        naxios_mcp::serve_stdio();
        return
    }
    tauri::Builder::default()
        .manage(AppState(Arc::new(Mutex::new(BackendState::new()))))
        .invoke_handler(tauri::generate_handler![
            get_state,
            planning_updates,
            select_project,
            refresh_pull_requests,
            create_project,
            delete_project,
            create_issue,
            move_issue,
            update_issue,
            delete_issue,
            move_file_to_issue_branch,
            stage_code_blocks,
            move_blocks_to_issue_branch,
            ship_issue_pr,
            assign_issue_sprint,
            toggle_criterion,
            add_criterion,
            add_label,
            remove_label,
            list_comments,
            add_comment,
            create_sprint,
            activate_sprint,
            delete_sprint,
            sync_github_issues,
            publish_local_issues,
            attach_repo,
            select_diff_file,
            stage_file,
            unstage_file,
            commit_changes,
            task_action,
            mcp_registration,
            git_workspace,
            git_fetch,
            git_push,
            switch_branch,
            create_branch,
            merge_from_main,
            resolve_conflict,
            add_check,
            toggle_check,
            delete_check,
            run_check,
            cycle_permission,
            resolve_approval,
            storage_diagnose,
            reconcile_sprints,
            storage_backup,
            storage_export_redacted,
            sprint_capacity,
            compute_roadmap_schedule,
            scan_pre_commit_secrets,
            validate_review_gate,
            recommend_release_version,
            merge_changelog_notes,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Naxios Tauri desktop app");
}
