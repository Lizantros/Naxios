mod workflows;
pub mod local_ai;
#[cfg(test)]
mod parity;
use std::path::Path;

use chrono::Local;
use naxios_core::*;
use naxios_git::{ConflictResolution, GitService};
use naxios_storage::Storage;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Deserialize)]
pub struct JsonRpcRequest {
    pub jsonrpc: Option<String>,
    pub id: Option<Value>,
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

#[derive(Debug, Serialize)]
pub struct JsonRpcResponse {
    pub jsonrpc: &'static str,
    pub id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<JsonRpcError>,
}

#[derive(Debug, Serialize)]
pub struct JsonRpcError {
    pub code: i32,
    pub message: String,
}

/// The GitHub calls the server may make for issues, replaceable in tests.
#[derive(Clone, Copy)]
pub struct GitHubIssues {
    /// Repository, title and body to issue number and URL.
    pub create: fn(&Path, &str, &str) -> CoreResult<(u64, String)>,
    pub close: fn(&Path, u64) -> CoreResult<()>,
    pub reopen: fn(&Path, u64) -> CoreResult<()>,
}

pub struct McpServer {
    storage: Storage,
    default_client_id: String,
    // Off unless enabled, so tests and throwaway databases never write to GitHub.
    github: Option<GitHubIssues>,
}

impl McpServer {
    pub fn new(storage: Storage, default_client_id: impl Into<String>) -> Self {
        Self {
            storage,
            default_client_id: default_client_id.into(),
            github: None,
        }
    }

    /// Keeps the project's GitHub issues in step with created and moved issues.
    pub fn with_github_issues(mut self, github: GitHubIssues) -> Self {
        self.github = Some(github);
        self
    }

    /// The project's repository folder, if it has a GitHub remote.
    fn github_repo(&self, project_id: &str) -> CoreResult<Option<std::path::PathBuf>> {
        Ok(self
            .storage
            .list_projects(None)?
            .into_iter()
            .find(|p| p.id == project_id)
            .and_then(|p| p.repo_path)
            .map(|r| std::path::PathBuf::from(r.trim()))
            .filter(|r| !r.as_os_str().is_empty() && GitService::has_github_remote(r)))
    }

    /// Closes or reopens the linked GitHub issue when an issue enters or leaves Done.
    fn sync_done_state(&self, issue: &Issue, was_done: bool) -> CoreResult<()> {
        let done = issue.status == IssueStatus::Done;
        let (Some(github), Some(number)) = (self.github, issue.github_issue_number) else {
            return Ok(());
        };
        if done == was_done {
            return Ok(());
        }
        match self.github_repo(&issue.project_id)? {
            Some(repo) if done => (github.close)(&repo, number),
            Some(repo) => (github.reopen)(&repo, number),
            None => Ok(()),
        }
    }

    /// Records a failed GitHub step in the project activity and returns the safe reason.
    fn github_failure(&self, issue: &Issue, error: &CoreError, client: &str) -> String {
        let reason = redact_sensitive(&error.to_string());
        let _ = self.storage.record_activity(
            &issue.project_id,
            ActivityKind::Mcp,
            format!("{} GitHub issue failed: {reason}", issue.id),
            client,
        );
        reason
    }

    /// Creates the GitHub issue for a saved issue and links both.
    /// Returns `None` when the project has no GitHub repository.
    fn publish_issue(&self, issue: &Issue) -> Option<CoreResult<Issue>> {
        let github = self.github?;
        let repo = match self.github_repo(&issue.project_id) {
            Ok(repo) => repo?,
            Err(e) => return Some(Err(e)),
        };
        Some((github.create)(&repo, &issue.github_title(), &issue.description).and_then(|(number, url)| {
            // Re-read: the desktop app may have edited the issue during the network call.
            let link = || {
                let mut linked = self.storage.get_issue(&issue.id)?;
                linked.github_issue_number = Some(number);
                linked.github_url = Some(url.clone());
                self.storage.upsert_issue(&linked)?;
                Ok(linked)
            };
            link().map_err(|e: CoreError| {
                CoreError::Git(format!("GitHub issue {url} was created but not linked: {e}"))
            })
        }))
    }

    pub fn handle_line(&self, line: &str) -> Option<String> {
        let req: JsonRpcRequest = match serde_json::from_str(line) {
            Ok(r) => r,
            Err(e) => {
                let err = JsonRpcResponse {
                    jsonrpc: "2.0",
                    id: Value::Null,
                    result: None,
                    error: Some(JsonRpcError {
                        code: -32700,
                        message: format!("Parse error: {e}"),
                    }),
                };
                return serde_json::to_string(&err).ok();
            }
        };

        // Notifications have no id and expect no response
        let id = req.id.clone()?;
        let resp = self.dispatch(id, &req.method, &req.params);
        serde_json::to_string(&resp).ok()
    }

    pub fn dispatch(&self, id: Value, method: &str, params: &Value) -> JsonRpcResponse {
        if matches!(
            method,
            "resources/list" | "resources/read" | "prompts/list" | "prompts/get"
        ) {
            if let Err(e) = self.enforce_permission_bound(
                &self.default_client_id,
                Capability::ReadProjectContext,
                method,
                "project resources",
                None,
                params,
                None,
            ) {
                return JsonRpcResponse {
                    jsonrpc: "2.0",
                    id,
                    result: None,
                    error: Some(JsonRpcError {
                        code: -32001,
                        message: e.to_string(),
                    }),
                };
            }
        }
        match method {
            "ping" => JsonRpcResponse{jsonrpc:"2.0",id,result:Some(json!({})),error:None},
            "initialize" => JsonRpcResponse {
                jsonrpc: "2.0",
                id,
                result: Some(json!({
                    "protocolVersion": "2024-11-05",
                    "capabilities": {
                        "tools": {},
                        "resources": {},
                        "prompts": {}
                    },
                    "serverInfo": {
                        "name": "naxios-mcp",
                        "version": env!("CARGO_PKG_VERSION")
                    }
                })),
                error: None,
            },
            "tools/list" => JsonRpcResponse {
                jsonrpc: "2.0",
                id,
                result: Some(json!({ "tools": Self::tool_definitions() })),
                error: None,
            },
            "tools/call" => {
                let name = params
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default();
                let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
                let client_id = &self.default_client_id;

                match self.call_tool(client_id, name, &args) {
                    Ok(value) => JsonRpcResponse {
                        jsonrpc: "2.0",
                        id,
                        result: Some(json!({
                            "content": [{
                                "type": "text",
                                "text": serde_json::to_string_pretty(&value).unwrap_or_default()
                            }]
                        })),
                        error: None,
                    },
                    Err(e) => JsonRpcResponse {
                        jsonrpc: "2.0",
                        id,
                        result: Some(json!({
                            "isError": true,
                            "content": [{
                                "type": "text",
                                "text": e.to_string()
                            }]
                        })),
                        error: None,
                    },
                }
            }
            "resources/list" => {
                let projects = self.storage.list_projects(None).unwrap_or_default();
                let all_resources: Vec<Value> = projects
                    .iter()
                    .flat_map(|p| {
                        vec![
                            json!({
                                "uri": format!("nexus://projects/{}", p.id),
                                "name": format!("{} overview", p.name),
                                "mimeType": "application/json"
                            }),
                            json!({
                                "uri": format!("nexus://projects/{}/issues", p.id),
                                "name": format!("{} issues", p.name),
                                "mimeType": "application/json"
                            }),
                            json!({
                                "uri": format!("nexus://projects/{}/sprints", p.id),
                                "name": format!("{} sprints", p.name),
                                "mimeType": "application/json"
                            }),
                            json!({
                                "uri": format!("nexus://projects/{}/documents", p.id),
                                "name": format!("{} documents", p.name),
                                "mimeType": "application/json"
                            }),
                            json!({
                                "uri": format!("nexus://projects/{}/activity", p.id),
                                "name": format!("{} activity", p.name),
                                "mimeType": "application/json"
                            }),
                        ]
                    })
                    .collect();
                let page_size: usize = 20;
                let offset: usize = params
                    .get("cursor")
                    .and_then(|v| v.as_str())
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(0);
                let end = (offset + page_size).min(all_resources.len());
                let slice = if offset < all_resources.len() {
                    all_resources[offset..end].to_vec()
                } else {
                    vec![]
                };
                let mut result = json!({ "resources": slice });
                if end < all_resources.len() {
                    result["nextCursor"] = json!(end.to_string());
                }
                JsonRpcResponse {
                    jsonrpc: "2.0",
                    id,
                    result: Some(result),
                    error: None,
                }
            }
            "resources/read" => {
                let uri = params
                    .get("uri")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default();
                let text = self.read_resource(uri);
                JsonRpcResponse {
                    jsonrpc: "2.0",
                    id,
                    result: Some(json!({
                        "contents": [{
                            "uri": uri,
                            "mimeType": "application/json",
                            "text": text
                        }]
                    })),
                    error: None,
                }
            }
            "prompts/list" => JsonRpcResponse {
                jsonrpc: "2.0",
                id,
                result: Some(json!({
                    "prompts": [
                        { "name": "plan_feature", "description": "Break down a feature description into estimated issues and a sprint plan.", "arguments": [{ "name": "prompt", "required": true }] },
                        { "name": "review_git_changes", "description": "Inspect local diff and suggest atomic conventional commits.", "arguments": [{ "name": "project_id", "required": true }] },
                        { "name": "plan_sprint", "description": "Review backlog items and propose a bounded sprint plan.", "arguments": [{ "name": "project_id", "required": true }] },
                        { "name": "project_summary", "description": "Summarize active sprint, open issues, and recent activity for a project.", "arguments": [{ "name": "project_id", "required": true }] }
                    ]
                })),
                error: None,
            },
            "prompts/get" => {
                let prompt_name = params
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default();
                let prompt_args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
                match self.get_prompt(prompt_name, &prompt_args) {
                    Ok(res) => JsonRpcResponse {
                        jsonrpc: "2.0",
                        id,
                        result: Some(res),
                        error: None,
                    },
                    Err(e) => JsonRpcResponse {
                        jsonrpc: "2.0",
                        id,
                        result: None,
                        error: Some(JsonRpcError {
                            code: -32602,
                            message: e.to_string(),
                        }),
                    },
                }
            }
            _ => JsonRpcResponse {
                jsonrpc: "2.0",
                id,
                result: None,
                error: Some(JsonRpcError {
                    code: -32601,
                    message: format!("Method not found: {method}"),
                }),
            },
        }
    }

    fn read_resource(&self, uri: &str) -> String {
        if let Some(rest) = uri.strip_prefix("nexus://projects/") {
            if let Some(proj_id) = rest.strip_suffix("/issues") {
                let issues = self.storage.list_issues(proj_id).unwrap_or_default();
                return serde_json::to_string_pretty(&issues).unwrap_or_default();
            }
            if let Some(proj_id) = rest.strip_suffix("/sprints") {
                let sprints = self.storage.list_sprints(proj_id).unwrap_or_default();
                return serde_json::to_string_pretty(&sprints).unwrap_or_default();
            }
            if let Some(proj_id) = rest.strip_suffix("/documents") {
                let docs = self.storage.list_documents(proj_id).unwrap_or_default();
                return serde_json::to_string_pretty(&docs).unwrap_or_default();
            }
            if let Some(proj_id) = rest.strip_suffix("/activity") {
                let events = self.storage.list_activity(proj_id, 50).unwrap_or_default();
                return serde_json::to_string_pretty(&events).unwrap_or_default();
            }
            let projects = self.storage.list_projects(None).unwrap_or_default();
            if let Some(p) = projects.into_iter().find(|p| p.id == rest) {
                return serde_json::to_string_pretty(&p).unwrap_or_default();
            }
        }
        json!({ "error": format!("Unknown resource URI: {uri}") }).to_string()
    }

    fn get_prompt(&self, name: &str, args: &Value) -> CoreResult<Value> {
        let project_id = args
            .get("project_id")
            .and_then(|v| v.as_str())
            .unwrap_or("proj-pf");
        match name {
            "plan_feature" => {
                let text = args
                    .get("prompt")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Describe the feature to plan");
                Ok(json!({
                    "description": "Break down a feature into estimated issues and a sprint plan.",
                    "messages": [{
                        "role": "user",
                        "content": { "type": "text", "text": format!("Plan the following feature for Naxios without auto-applying mutations until reviewed: {text}") }
                    }]
                }))
            }
            "review_git_changes" => Ok(json!({
                "description": "Inspect local diff and suggest atomic conventional commits.",
                "messages": [{
                    "role": "user",
                    "content": { "type": "text", "text": format!("Inspect git_groups and git_inspect for project {project_id}, then propose atomic conventional commits.") }
                }]
            })),
            "plan_sprint" => Ok(json!({
                "description": "Review backlog items and propose a bounded sprint plan.",
                "messages": [{
                    "role": "user",
                    "content": { "type": "text", "text": format!("Inspect list_sprints and list_issues for project {project_id}, then propose the next sprint scope without modifying active sprint.") }
                }]
            })),
            "project_summary" => Ok(json!({
                "description": "Summarize active sprint, open issues, and recent activity.",
                "messages": [{
                    "role": "user",
                    "content": { "type": "text", "text": format!("Read get_project_context for project {project_id} and summarize active sprint progress, blockers, and recent activity.") }
                }]
            })),
            _ => Err(CoreError::NotFound(format!("Unknown prompt: {name}"))),
        }
    }

    fn resolve_registered_repo(
        &self,
        project_id: Option<&str>,
        raw_repo_path: Option<&str>,
    ) -> CoreResult<(Option<String>, String)> {
        let projects = self.storage.list_projects(None)?;
        if let Some(pid) = project_id.map(str::trim).filter(|s| !s.is_empty()) {
            let project = projects
                .into_iter()
                .find(|p| p.id == pid)
                .ok_or_else(|| CoreError::NotFound(pid.into()))?;
            let rp = project
                .repo_path
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| CoreError::InvalidInput("No linked repository".into()))?;
            return Ok((Some(project.id), rp));
        }
        if let Some(raw) = raw_repo_path.map(str::trim).filter(|s| !s.is_empty()) {
            let norm = normalize_repo_path(raw);
            if let Some(project) = projects.into_iter().find(|p| {
                p.repo_path
                    .as_deref()
                    .is_some_and(|rp| !rp.trim().is_empty() && normalize_repo_path(rp) == norm)
            }) {
                let rp = project.repo_path.unwrap();
                return Ok((Some(project.id), rp));
            }
            return Err(CoreError::PermissionDenied(
                "Repository path is not registered to any Naxios project".into(),
            ));
        }
        Err(CoreError::InvalidInput(
            "Provide a registered project_id with a linked repository".into(),
        ))
    }

    fn run_required_pre_push_checks(&self, project_id: &str, repo: &Path) -> CoreResult<()> {
        let checks = self.storage.list_checks(project_id)?;
        for mut chk in checks {
            if chk.enabled && chk.required_before_push {
                let revision = GitService::check_revision(repo);
                let (ok, out) = GitService::run_shell_check(repo, &chk.command);
                chk.last_status = if ok {
                    CheckStatus::Passed
                } else {
                    CheckStatus::Failed
                };
                chk.last_output = format!("[Naxios revision {revision}]\n{}", redact_sensitive(&out));
                self.storage.upsert_check(&chk)?;
                if !ok {
                    return Err(CoreError::InvalidInput(format!(
                        "Push blocked: required check '{}' failed",
                        chk.name
                    )));
                }
            }
        }
        Ok(())
    }

    fn enforce_permission(
        &self,
        client_id: &str,
        capability: Capability,
        action: &str,
        target: &str,
    ) -> CoreResult<McpClient> {
        self.enforce_permission_bound(client_id, capability, action, target, None, &json!({}), None)
    }

    #[allow(clippy::too_many_arguments)]
    fn enforce_permission_bound(
        &self,
        client_id: &str,
        capability: Capability,
        action: &str,
        target: &str,
        project_id: Option<&str>,
        args: &Value,
        revision: Option<&str>,
    ) -> CoreResult<McpClient> {
        let client = self.storage.get_mcp_client(client_id)?;
        let safe_target = redact_sensitive(target);
        let args_hash = canonical_args_hash(args);
        let now_unix = chrono::Utc::now().timestamp();
        match client.check(capability) {
            Ok(()) => Ok(client),
            Err(CoreError::ApprovalRequired(msg)) => {
                if let Some(approval_id) = args
                    .get("approval_id")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    self.storage.consume_approval(
                        approval_id,
                        &client.id,
                        project_id,
                        action,
                        &args_hash,
                        revision,
                        now_unix,
                    )?;
                    return Ok(client);
                }
                if let Some(existing_id) = self.storage.find_pending_approval(
                    &client.id,
                    project_id,
                    action,
                    &args_hash,
                    now_unix,
                )? {
                    return Err(CoreError::ApprovalRequired(format!(
                        "{msg} [approval_id={existing_id}]"
                    )));
                }
                let approval_id = uuid::Uuid::new_v4().to_string();
                self.storage.upsert_approval(&ApprovalRequest {
                    id: approval_id.clone(),
                    client_id: client.id.clone(),
                    client_name: client.name.clone(),
                    action: action.into(),
                    target: safe_target.clone(),
                    reason: msg.clone(),
                    created_at: Local::now().format("%H:%M:%S").to_string(),
                    status: ApprovalStatus::Pending,
                    project_id: project_id.map(String::from),
                    args_hash: Some(args_hash),
                    revision: revision.map(String::from),
                    expires_at: Some(now_unix + 300),
                    consumed_at: None,
                })?;
                let _ = self.storage.record_audit(
                    action,
                    &safe_target,
                    &client.name,
                    AuditResult::Pending,
                );
                Err(CoreError::ApprovalRequired(format!(
                    "{msg} [approval_id={approval_id}]"
                )))
            }
            Err(CoreError::PermissionDenied(msg)) => {
                let _ = self.storage.record_audit(
                    action,
                    &safe_target,
                    &client.name,
                    AuditResult::Denied,
                );
                Err(CoreError::PermissionDenied(msg))
            }
            Err(e) => Err(e),
        }
    }

    pub fn call_tool(&self, client_id: &str, name: &str, args: &Value) -> CoreResult<Value> {
        match name {
            "list_workspaces" => {
                let c = self.enforce_permission(
                    client_id,
                    Capability::ReadProjectContext,
                    name,
                    "workspaces",
                )?;
                let ws = self.storage.list_workspaces()?;
                let _ = self
                    .storage
                    .record_audit(name, "workspaces", &c.name, AuditResult::Success);
                Ok(json!(ws))
            }
            "list_projects" => {
                let c = self.enforce_permission(
                    client_id,
                    Capability::ReadProjectContext,
                    name,
                    "projects",
                )?;
                let projects = self.storage.list_projects(None)?;
                let _ = self
                    .storage
                    .record_audit(name, "projects", &c.name, AuditResult::Success);
                Ok(json!(projects))
            }
            "get_project_context" => {
                let project_id = args
                    .get("project_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("proj-pf");
                let c = self.enforce_permission(
                    client_id,
                    Capability::ReadProjectContext,
                    name,
                    project_id,
                )?;
                let projects = self.storage.list_projects(None)?;
                let project = projects
                    .into_iter()
                    .find(|p| p.id == project_id)
                    .ok_or_else(|| CoreError::NotFound(format!("Project {project_id}")))?;
                let sprints = self.storage.list_sprints(project_id)?;
                let issues = self.storage.list_issues(project_id)?;
                let docs = self.storage.list_documents(project_id)?;
                let _ = self
                    .storage
                    .record_audit(name, project_id, &c.name, AuditResult::Success);
                Ok(json!({
                    "project": project,
                    "sprints": sprints,
                    "issues": issues,
                    "documents": docs
                }))
            }
            "list_issues" => {
                let project_id = args
                    .get("project_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("proj-pf");
                let c = self.enforce_permission(
                    client_id,
                    Capability::ReadProjectContext,
                    name,
                    project_id,
                )?;
                let issues = self.storage.list_issues(project_id)?;
                let _ = self
                    .storage
                    .record_audit(name, project_id, &c.name, AuditResult::Success);
                Ok(json!(issues))
            }
            "create_project" => {
                let proj_name = args
                    .get("name")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'name'".into()))?;
                let c = self.enforce_permission_bound(
                    client_id,
                    Capability::CreateAndUpdateIssues,
                    name,
                    proj_name,
                    None,
                    args,
                    None,
                )?;
                let slug = proj_name
                    .to_lowercase()
                    .replace(|ch: char| !ch.is_alphanumeric(), "-");
                let derived_key = proj_name
                    .chars()
                    .filter(|ch| ch.is_alphabetic())
                    .take(3)
                    .collect::<String>()
                    .to_uppercase();
                let key = args
                    .get("key")
                    .and_then(|v| v.as_str())
                    .map(|s| s.trim().to_uppercase())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| {
                        if derived_key.is_empty() {
                            "PRJ".into()
                        } else {
                            derived_key
                        }
                    });
                // C2: Repository attachment is human-only via Desktop `attach_repo`.
                if args.get("repo_path").and_then(|v| v.as_str()).is_some_and(|s| !s.trim().is_empty()) {
                    return Err(CoreError::PermissionDenied(
                        "Attaching local filesystem repository paths is restricted to the Naxios desktop app".into(),
                    ));
                }
                let repo_path = None;
                let description = args
                    .get("description")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Managed via Naxios MCP")
                    .to_string();

                let existing = self.storage.list_projects(None)?;
                if let Some(found) = existing
                    .into_iter()
                    .find(|p| p.name.eq_ignore_ascii_case(proj_name))
                {
                    let _ = self.storage.record_audit(
                        name,
                        &found.id,
                        &c.name,
                        AuditResult::Success,
                    );
                    return Ok(json!({ "project": found, "already_existed": true }));
                }

                let workspace_id = self
                    .storage
                    .list_workspaces()
                    .ok()
                    .and_then(|ws| ws.into_iter().next().map(|w| w.id))
                    .unwrap_or_else(|| "ws-personal".into());
                let proj_id = format!("proj-{}", &uuid::Uuid::new_v4().to_string()[..8]);
                let sprint_id = format!("sp-{}", &uuid::Uuid::new_v4().to_string()[..8]);
                let project = Project {
                    id: proj_id.clone(),
                    workspace_id,
                    name: proj_name.into(),
                    slug,
                    key,
                    repo_path,
                    default_branch: "main".into(),
                    active_sprint_id: Some(sprint_id.clone()),
                    description,
                };
                self.storage.upsert_project(&project)?;
                let sprint = Sprint {
                    id: sprint_id,
                    project_id: proj_id.clone(),
                    name: "Sprint 01".into(),
                    date_range: "Active".into(),
                    goal: format!("Active development for {proj_name}"),
                    active: true,
                };
                self.storage.upsert_sprint(&sprint)?;
                let _ = self.storage.record_activity(
                    &proj_id,
                    ActivityKind::Planning,
                    format!("Created project {proj_name} via MCP ({})", c.name),
                    &c.name,
                );
                let _ = self
                    .storage
                    .record_audit(name, &proj_id, &c.name, AuditResult::Success);
                Ok(json!({ "project": project, "sprint": sprint }))
            }
            "create_sprint" | "list_sprints" | "set_criterion" | "git_inspect"
            | "git_checkpoint" | "git_recover" | "git_worktree" | "git_groups" | "git_stage_group" | "git_move_branch" | "git_revert" | "git_restore_hunk" | "git_restore_reviewed" | "git_abort_merge" => {
                let required = |key: &str| args[key].as_str().map(str::trim).filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput(format!("Missing {key}")));
                let project_id = required("project_id")?;
                let capability = match name {
                    "git_abort_merge" => Capability::MergeBranches,
                    "create_sprint" => Capability::PlanSprints,
                    "set_criterion" => Capability::CreateAndUpdateIssues,
                    "git_checkpoint" | "git_stage_group" | "git_revert" | "git_restore_hunk" | "git_restore_reviewed" => Capability::CommitChanges,
                    "git_recover" | "git_worktree" | "git_move_branch" => Capability::CreateBranches,
                    _ => Capability::ReadProjectContext,
                };
                let c = self.enforce_permission_bound(
                    client_id,
                    capability,
                    name,
                    project_id,
                    Some(project_id),
                    args,
                    None,
                )?;
                let project = self.storage.list_projects(None)?.into_iter().find(|p|p.id==project_id)
                    .ok_or_else(|| CoreError::NotFound(project_id.into()))?;
                let result = match name {
                    "create_sprint" => {
                        let idem_key = args
                            .get("idempotency_key")
                            .and_then(|v| v.as_str())
                            .map(str::trim)
                            .filter(|s| !s.is_empty());
                        let idem_scope = format!("create_sprint:{project_id}");
                        if let Some(key) = idem_key {
                            if let Some(cached) = self.storage.get_idempotent_response(&idem_scope, key)? {
                                return Ok(cached);
                            }
                        }
                        let title = required("name")?;
                        if self.storage.list_sprints(project_id)?.iter().any(|sp|sp.name.eq_ignore_ascii_case(title)) {
                            return Err(CoreError::InvalidInput("Sprint name already exists".into()));
                        }
                        let sp = Sprint {
                            id: format!("sp-{}",uuid::Uuid::new_v4()), project_id: project_id.into(),
                            name: title.into(), goal: args["goal"].as_str().unwrap_or_default().into(),
                            date_range: "Unscheduled".into(), active: false,
                        };
                        self.storage.upsert_sprint(&sp)?;
                        let val = json!(sp);
                        if let Some(key) = idem_key {
                            let _ = self.storage.save_idempotent_response(&idem_scope, key, &val);
                        }
                        val
                    }
                    "list_sprints" => json!(self.storage.list_sprints(project_id)?),
                    "set_criterion" => {
                        let mut issue = self.storage.get_issue(required("issue_id")?)?;
                        if issue.project_id != project_id { return Err(CoreError::InvalidInput("Wrong project".into())); }
                        let id = required("criterion_id")?;
                        let item = issue.criteria.iter_mut().find(|cr|cr.id==id)
                            .ok_or_else(||CoreError::NotFound(id.into()))?;
                        item.completed = args["completed"].as_bool().ok_or_else(||CoreError::InvalidInput("Expected boolean".into()))?;
                        self.storage.upsert_issue(&issue)?;
                        json!(issue)
                    }
                    _ => {
                        let path = Path::new(project.repo_path.as_deref().filter(|s| !s.trim().is_empty())
                            .ok_or_else(||CoreError::InvalidInput("No linked repository".into()))?);
                        match name {
                            "git_abort_merge" => json!(GitService::abort_reviewed(path,&args["review"])?),
                            "git_move_branch" => json!(GitService::move_local_branch(path,&args["review"],args["destination"].as_str().unwrap_or(""))?),
                            "git_revert" => json!(GitService::apply_revert(path,&args["review"])?),
                            "git_restore_reviewed" => GitService::restore_reviewed(path,&args["review"])?,
                            "git_restore_hunk" => {
                                let index = args["index"].as_u64().and_then(|n|usize::try_from(n).ok())
                                    .ok_or_else(||CoreError::InvalidInput("Invalid hunk index".into()))?;
                                json!(GitService::restore_hunk(path,&args["review"],index)?)
                            }
                            "git_groups" => GitService::group_preview(path)?,
                            "git_stage_group" => {
                                let ids:Vec<usize>=serde_json::from_value(args["ids"].clone())
                                    .map_err(|_| CoreError::InvalidInput("Expected block IDs".into()))?;
                                json!(GitService::stage_group(path,required("version")?,&ids)?)
                            }
                            "git_checkpoint" => json!(GitService::checkpoint(path,"MCP",false)?),
                            "git_recover" => json!(GitService::recover(path,required("checkpoint")?)?),
                            "git_worktree" => json!(GitService::isolated_checkout(path,required("base")?,required("label")?)?),
                            _ if args["action"]=="source_lines" => return Err(CoreError::InvalidInput("Source preview is desktop-only".into())),
                            _ => GitService::inspect(path,required("action")?,args["a"].as_str().unwrap_or(""),args["b"].as_str().unwrap_or(""))?,
                        }
                    }
                };
                self.storage.record_audit(name,project_id,&c.name,AuditResult::Success)?;
                Ok(result)
            }
            "create_issue" => {
                let project_id = args
                    .get("project_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("proj-pf");
                let title = args
                    .get("title")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'title'".into()))?;
                let c = self.enforce_permission_bound(
                    client_id,
                    Capability::CreateAndUpdateIssues,
                    name,
                    title,
                    Some(project_id),
                    args,
                    None,
                )?;
                let idem_key = args
                    .get("idempotency_key")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                let idem_scope = format!("create_issue:{project_id}");
                if let Some(key) = idem_key {
                    if let Some(cached) = self.storage.get_idempotent_response(&idem_scope, key)? {
                        return Ok(cached);
                    }
                }
                let prefix = self
                    .storage
                    .list_projects(None)
                    .unwrap_or_default()
                    .into_iter()
                    .find(|p| p.id == project_id)
                    .map(|p| p.key)
                    .ok_or_else(|| CoreError::NotFound(project_id.into()))?;
                if let Some(sp) = args["sprint_id"].as_str() {
                    if !self.storage.list_sprints(project_id)?.iter().any(|s|s.id==sp) {
                        return Err(CoreError::InvalidInput("Sprint does not belong to this project".into()));
                    }
                }
                let mut criteria = Vec::new();
                if let Some(items) = args.get("criteria") {
                    for value in items.as_array().ok_or_else(||CoreError::InvalidInput("Expected criteria list".into()))? {
                        let text = value.as_str().map(str::trim).filter(|s|!s.is_empty())
                            .ok_or_else(||CoreError::InvalidInput("Invalid criterion".into()))?;
                        criteria.push(AcceptanceCriterion { id: uuid::Uuid::new_v4().to_string(), text:text.into(), completed:false });
                    }
                }
                let id = self.storage.next_issue_id(project_id, &prefix)?;
                let default_sprint = self
                    .storage
                    .list_sprints(project_id)
                    .unwrap_or_default()
                    .into_iter()
                    .find(|sp| sp.active)
                    .map(|sp| sp.id);
                let mut issue = Issue {
                    id: id.clone(),
                    project_id: project_id.into(),
                    sprint_id: args
                        .get("sprint_id")
                        .and_then(|v| v.as_str())
                        .map(|s| s.into())
                        .or(default_sprint),
                    title: title.into(),
                    description: args
                        .get("description")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .into(),
                    status: IssueStatus::from_str_loose(
                        args.get("status").and_then(|v| v.as_str()).unwrap_or("backlog"),
                    ),
                    priority: Priority::from_str_loose(
                        args.get("priority")
                            .and_then(|v| v.as_str())
                            .unwrap_or("medium"),
                    ),
                    difficulty: Difficulty::from_str_loose(
                        args.get("difficulty")
                            .and_then(|v| v.as_str())
                            .unwrap_or("medium"),
                    ),
                    estimate_hours: args
                        .get("estimate_hours")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(3) as u32,
                    assignee: "You".into(),
                    epic: args.get("epic").and_then(|v| v.as_str()).map(|s| s.into()),
                    branch: None,
                    agent: Some(c.name.clone()),
                    labels: vec![],
                    criteria,
                    github_issue_number: None,
                    github_url: None,
                };
                self.storage.upsert_issue(&issue)?;
                let _ = self.storage.record_activity(
                    project_id,
                    ActivityKind::Mcp,
                    format!("{} created via {}", issue.id, c.name),
                    &c.name,
                );
                let mut github_error = None;
                match self.publish_issue(&issue) {
                    Some(Ok(linked)) => {
                        issue = linked;
                        if let Err(e) = self.sync_done_state(&issue, false) {
                            github_error = Some(self.github_failure(&issue, &e, &c.name));
                        }
                    }
                    Some(Err(e)) => github_error = Some(self.github_failure(&issue, &e, &c.name)),
                    None => {}
                }
                let mut val = json!(issue);
                if let Some(reason) = github_error {
                    val["github_error"] = json!(reason);
                }
                if let Some(key) = idem_key {
                    let _ = self.storage.save_idempotent_response(&idem_scope, key, &val);
                }
                let _ = self
                    .storage
                    .record_audit(name, &id, &c.name, AuditResult::Success);
                Ok(val)
            }
            "start_issues" => {
                #[derive(Deserialize)]
                struct Item { issue_id: String, title: String }
                let project = args["project_id"].as_str().filter(|s| !s.trim().is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("Missing project_id".into()))?;
                let items: Vec<Item> = serde_json::from_value(args["items"].clone())
                    .map_err(|_| CoreError::InvalidInput("Expected issue_id and title for each item".into()))?;
                if !(1..=100).contains(&items.len()) {
                    return Err(CoreError::InvalidInput("Select between 1 and 100 items".into()));
                }
                let client = self.enforce_permission(client_id, Capability::CreateAndUpdateIssues, name, project)?;
                let reviewed: Vec<_> = items.into_iter().map(|i| (i.issue_id, i.title)).collect();
                let changed = self.storage.start_issues(project, &reviewed, &client.name)?;
                Ok(json!({"project_id":project,"started":changed}))
            }
            "move_issue" => {
                let issue_id = args
                    .get("issue_id")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'issue_id'".into()))?;
                let status_str = args
                    .get("status")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'status'".into()))?;
                let expected_project = args.get("project_id").and_then(|v| v.as_str());
                let c = self.enforce_permission_bound(
                    client_id,
                    Capability::CreateAndUpdateIssues,
                    name,
                    issue_id,
                    expected_project,
                    args,
                    None,
                )?;
                let existing = self.storage.get_issue(issue_id)?;
                if expected_project.is_some_and(|pid| existing.project_id != pid) {
                    return Err(CoreError::InvalidInput("Wrong project".into()));
                }
                let updated = self
                    .storage
                    .move_issue(issue_id, IssueStatus::from_str_loose(status_str))?;
                let _ = self
                    .storage
                    .record_audit(name, issue_id, &c.name, AuditResult::Success);
                let mut val = json!(updated);
                if let Err(e) = self.sync_done_state(&updated, existing.status == IssueStatus::Done) {
                    val["github_error"] = json!(self.github_failure(&updated, &e, &c.name));
                }
                Ok(val)
            }
            "generate_feature_plan" => {
                let prompt = args
                    .get("prompt")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'prompt'".into()))?;
                let c = self.enforce_permission(
                    client_id,
                    Capability::PlanSprints,
                    name,
                    "feature_plan",
                )?;
                let plan = generate_feature_plan(prompt);
                let _ = self
                    .storage
                    .record_audit(name, &plan.epic_name, &c.name, AuditResult::Success);
                Ok(json!(plan))
            }
            "git_status" => {
                let project_id = args.get("project_id").and_then(|v| v.as_str());
                let raw_repo = args.get("repo_path").and_then(|v| v.as_str());
                let (resolved_pid, repo_path) = self.resolve_registered_repo(project_id, raw_repo)?;
                let c = self.enforce_permission_bound(
                    client_id,
                    Capability::ReadProjectContext,
                    name,
                    resolved_pid.as_deref().unwrap_or("repo"),
                    resolved_pid.as_deref(),
                    args,
                    None,
                )?;
                let st = GitService::status(Path::new(&repo_path))?;
                let _ = self
                    .storage
                    .record_audit(name, &st.branch, &c.name, AuditResult::Success);
                Ok(json!(st))
            }
            "git_commit" => {
                let message = args
                    .get("message")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'message'".into()))?;
                let project_id = args.get("project_id").and_then(|v| v.as_str());
                let raw_repo = args.get("repo_path").and_then(|v| v.as_str());
                let (resolved_pid, repo_path) = self.resolve_registered_repo(project_id, raw_repo)?;
                let rev = GitService::check_revision(Path::new(&repo_path));
                let c = self.enforce_permission_bound(
                    client_id,
                    Capability::CommitChanges,
                    name,
                    message,
                    resolved_pid.as_deref(),
                    args,
                    Some(&rev),
                )?;
                let out = naxios_storage::with_repo_lock(&repo_path, || {
                    GitService::commit(Path::new(&repo_path), message)
                })?;
                let _ = self
                    .storage
                    .record_audit(name, message, &c.name, AuditResult::Success);
                Ok(json!({ "output": out }))
            }
            "git_push" => {
                let branch = args
                    .get("branch")
                    .and_then(|v| v.as_str())
                    .unwrap_or("HEAD");
                let project_id = args.get("project_id").and_then(|v| v.as_str());
                let raw_repo = args.get("repo_path").and_then(|v| v.as_str());
                let resolved = self.resolve_registered_repo(project_id, raw_repo);
                let rev = resolved
                    .as_ref()
                    .ok()
                    .map(|(_, rp)| GitService::check_revision(Path::new(rp)));
                let c = self.enforce_permission_bound(
                    client_id,
                    Capability::PushToRemote,
                    name,
                    branch,
                    resolved.as_ref().ok().and_then(|(p, _)| p.as_deref()).or(project_id),
                    args,
                    rev.as_deref(),
                )?;
                let (resolved_pid, repo_path) = resolved?;
                // H2: Enforce required pre-push checks before pushing.
                if let Some(ref pid) = resolved_pid {
                    self.run_required_pre_push_checks(pid, Path::new(&repo_path))?;
                }
                let out = naxios_storage::with_repo_lock(&repo_path, || {
                    GitService::push_named_branch(Path::new(&repo_path), branch)
                })?;
                let _ = self
                    .storage
                    .record_audit(name, branch, &c.name, AuditResult::Success);
                Ok(json!({ "output": out }))
            }
            "add_comment" => {
                let issue_id = args
                    .get("issue_id")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'issue_id'".into()))?;
                let body = args
                    .get("body")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'body'".into()))?;
                let expected_project = args.get("project_id").and_then(|v| v.as_str());
                let c = self.enforce_permission_bound(
                    client_id,
                    Capability::CreateAndUpdateIssues,
                    name,
                    issue_id,
                    expected_project,
                    args,
                    None,
                )?;
                let existing = self.storage.get_issue(issue_id)?;
                if let Some(pid) = expected_project {
                    if existing.project_id != pid {
                        return Err(CoreError::InvalidInput("Wrong project".into()));
                    }
                }
                let comment = self.storage.add_comment(issue_id, &c.name, body)?;
                let _ = self
                    .storage
                    .record_audit(name, issue_id, &c.name, AuditResult::Success);
                Ok(json!(comment))
            }
            "delete_issue" => {
                let issue_id = args
                    .get("issue_id")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'issue_id'".into()))?;
                let expected_project = args.get("project_id").and_then(|v| v.as_str());
                let c = self.enforce_permission_bound(
                    client_id,
                    Capability::CreateAndUpdateIssues,
                    name,
                    issue_id,
                    expected_project,
                    args,
                    None,
                )?;
                if let Some(pid) = expected_project {
                    let existing = self.storage.get_issue(issue_id)?;
                    if existing.project_id != pid {
                        return Err(CoreError::InvalidInput("Wrong project".into()));
                    }
                }
                self.storage.delete_issue(issue_id)?;
                let _ = self
                    .storage
                    .record_audit(name, issue_id, &c.name, AuditResult::Success);
                Ok(json!({ "deleted": issue_id }))
            }
            "list_local_routes" | "run_local_model" => {
                let project = args["project_id"].as_str().ok_or_else(|| CoreError::InvalidInput("Missing project".into()))?;
                let client = self.enforce_permission(client_id, Capability::ReadProjectContext, name, project)?;
                if !self.storage.list_projects(None)?.iter().any(|p| p.id == project) {
                    return Err(CoreError::InvalidInput("Unknown project".into()));
                }
                let result = if name == "list_local_routes" {
                    json!(self.storage.local_routes(project)?.into_iter().filter(|r|r.allow_mcp).collect::<Vec<_>>())
                } else {
                    local_ai::prepare(&self.storage, project, args, true)?.run()?
                };
                self.storage.record_audit(name, project, &client.name, AuditResult::Success)?;
                Ok(result)
            }
            "list_agent_runs" | "get_agent_budget" | "get_issue_activity" => {
                let required = |key: &str| args[key].as_str().filter(|v| !v.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput(format!("Missing {key}")));
                let project = required("project_id")?;
                let client = self.enforce_permission(client_id, Capability::ReadProjectContext, name, project)?;
                if !self.storage.list_projects(None)?.iter().any(|p| p.id == project) {
                    return Err(CoreError::InvalidInput("Unknown project".into()));
                }
                let value = match name {
                    "list_agent_runs" => json!(self.storage.runs(project, args.get("issue_id").map(|_| required("issue_id")).transpose()?)?),
                    "get_agent_budget" => {
                        let id = required("issue_id")?;
                        if self.storage.get_issue(id)?.project_id != project {
                            return Err(CoreError::InvalidInput("Issue outside project".into()));
                        }
                        let (cap, used) = self.storage.budget(project, id)?;
                        json!({"configured":self.storage.has_budget(project,id)?,"cap_cents":cap,"used_or_reserved_cents":used})
                    }
                    _ => json!(self.storage.issue_times(project)?),
                };
                self.storage.record_audit(name, project, &client.name, AuditResult::Success)?;
                Ok(value)
            }
            "list_checks" => {
                let project_id = args
                    .get("project_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("proj-pf");
                let c = self.enforce_permission(
                    client_id,
                    Capability::ReadProjectContext,
                    name,
                    project_id,
                )?;
                let checks = self.storage.list_checks(project_id)?;
                let _ = self
                    .storage
                    .record_audit(name, project_id, &c.name, AuditResult::Success);
                Ok(json!(checks))
            }
            "add_check" => {
                let project_id = args
                    .get("project_id")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'project_id'".into()))?;
                let check_name = args
                    .get("name")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'name'".into()))?;
                let command = args
                    .get("command")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'command'".into()))?;
                let required_before_push = args
                    .get("required_before_push")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(true);
                if !self.storage.list_projects(None)?.iter().any(|p| p.id == project_id) {
                    return Err(CoreError::NotFound(project_id.into()));
                }
                // C1: Registering shell commands via MCP requires PushToRemote (Approval by default)
                // so a client cannot bypass permission gates by planting arbitrary shell commands.
                let c = self.enforce_permission_bound(
                    client_id,
                    Capability::PushToRemote,
                    name,
                    check_name,
                    Some(project_id),
                    args,
                    None,
                )?;
                let chk = PrePushCheck {
                    id: format!("chk-{}", &uuid::Uuid::new_v4().to_string()[..8]),
                    project_id: project_id.to_string(),
                    name: check_name.to_string(),
                    command: command.to_string(),
                    enabled: true,
                    required_before_push,
                    last_status: CheckStatus::Idle,
                    last_output: String::new(),
                };
                self.storage.upsert_check(&chk)?;
                let _ = self
                    .storage
                    .record_audit(name, &chk.name, &c.name, AuditResult::Success);
                Ok(json!(chk))
            }
            "update_issue" => {
                let project_id = args
                    .get("project_id")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'project_id'".into()))?;
                let issue_id = args
                    .get("issue_id")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'issue_id'".into()))?;
                let c = self.enforce_permission_bound(
                    client_id,
                    Capability::CreateAndUpdateIssues,
                    name,
                    issue_id,
                    Some(project_id),
                    args,
                    None,
                )?;
                let mut issue = self.storage.get_issue(issue_id)?;
                if issue.project_id != project_id {
                    return Err(CoreError::InvalidInput("Wrong project".into()));
                }
                if let Some(title) = args.get("title").and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty()) {
                    issue.title = title.to_string();
                }
                if let Some(desc) = args.get("description").and_then(|v| v.as_str()) {
                    issue.description = desc.to_string();
                }
                if let Some(est) = args.get("estimate_hours").and_then(|v| v.as_u64()) {
                    issue.estimate_hours = (est as u32).max(1);
                }
                if let Some(prio) = args.get("priority").and_then(|v| v.as_str()) {
                    issue.priority = Priority::from_str_loose(prio);
                }
                if let Some(diff) = args.get("difficulty").and_then(|v| v.as_str()) {
                    issue.difficulty = Difficulty::from_str_loose(diff);
                }
                self.storage.upsert_issue(&issue)?;
                let _ = self.storage.record_audit(name, issue_id, &c.name, AuditResult::Success);
                Ok(json!(issue))
            }
            "activate_sprint" => {
                let project_id = args
                    .get("project_id")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'project_id'".into()))?;
                let sprint_id = args
                    .get("sprint_id")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'sprint_id'".into()))?;
                let c = self.enforce_permission_bound(
                    client_id,
                    Capability::PlanSprints,
                    name,
                    sprint_id,
                    Some(project_id),
                    args,
                    None,
                )?;
                self.storage.set_active_sprint(project_id, sprint_id)?;
                let _ = self.storage.record_audit(name, sprint_id, &c.name, AuditResult::Success);
                Ok(json!({ "project_id": project_id, "active_sprint_id": sprint_id }))
            }
            "delete_sprint" => {
                let project_id = args
                    .get("project_id")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'project_id'".into()))?;
                let sprint_id = args
                    .get("sprint_id")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'sprint_id'".into()))?;
                let c = self.enforce_permission_bound(
                    client_id,
                    Capability::PlanSprints,
                    name,
                    sprint_id,
                    Some(project_id),
                    args,
                    None,
                )?;
                if !self.storage.list_sprints(project_id)?.iter().any(|s| s.id == sprint_id) {
                    return Err(CoreError::InvalidInput("Sprint does not belong to this project".into()));
                }
                self.storage.delete_sprint(sprint_id)?;
                let remaining = self.storage.list_sprints(project_id)?;
                let active_after = remaining.iter().find(|s| s.active).map(|s| s.id.clone());
                let _ = self.storage.record_audit(name, sprint_id, &c.name, AuditResult::Success);
                Ok(json!({ "deleted": sprint_id, "active_sprint_id": active_after }))
            }
            "delete_project" => {
                let project_id = args
                    .get("project_id")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'project_id'".into()))?;
                let confirm_name = args
                    .get("confirm_name")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'confirm_name'".into()))?;
                let c = self.enforce_permission_bound(
                    client_id,
                    Capability::DeleteProject,
                    name,
                    project_id,
                    Some(project_id),
                    args,
                    None,
                )?;
                let project = self
                    .storage
                    .list_projects(None)?
                    .into_iter()
                    .find(|p| p.id == project_id)
                    .ok_or_else(|| CoreError::NotFound(project_id.into()))?;
                if project.name != confirm_name {
                    return Err(CoreError::InvalidInput("confirm_name does not match project name".into()));
                }
                // Only removes metadata from SQLite; never deletes any repository directory on disk.
                self.storage.delete_project(project_id)?;
                let _ = self.storage.record_audit(name, project_id, &c.name, AuditResult::Success);
                Ok(json!({ "deleted_project_id": project_id, "repository_preserved": true }))
            }
            "list_documents" => {
                let project_id = args
                    .get("project_id")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'project_id'".into()))?;
                let c = self.enforce_permission_bound(
                    client_id,
                    Capability::ReadProjectContext,
                    name,
                    project_id,
                    Some(project_id),
                    args,
                    None,
                )?;
                let docs = self.storage.list_documents(project_id)?;
                let _ = self.storage.record_audit(name, project_id, &c.name, AuditResult::Success);
                Ok(json!(docs))
            }
            "upsert_document" => {
                let project_id = args
                    .get("project_id")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'project_id'".into()))?;
                let title = args
                    .get("title")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'title'".into()))?;
                let content = args
                    .get("content")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'content'".into()))?;
                let category = args
                    .get("category")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Architecture");
                let c = self.enforce_permission_bound(
                    client_id,
                    Capability::CreateAndUpdateIssues,
                    name,
                    title,
                    Some(project_id),
                    args,
                    None,
                )?;
                if !self.storage.list_projects(None)?.iter().any(|p| p.id == project_id) {
                    return Err(CoreError::NotFound(project_id.into()));
                }
                let doc = Document {
                    id: args
                        .get("id")
                        .and_then(|v| v.as_str())
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(String::from)
                        .unwrap_or_else(|| format!("doc-{}", &uuid::Uuid::new_v4().to_string()[..8])),
                    project_id: project_id.to_string(),
                    title: title.to_string(),
                    category: category.to_string(),
                    content: content.to_string(),
                    updated_at: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
                };
                self.storage.upsert_document(&doc)?;
                let _ = self.storage.record_audit(name, &doc.id, &c.name, AuditResult::Success);
                Ok(json!(doc))
            }
            "git_fetch" => {
                let project_id = args
                    .get("project_id")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'project_id'".into()))?;
                let c = self.enforce_permission_bound(
                    client_id,
                    Capability::ReadProjectContext,
                    name,
                    project_id,
                    Some(project_id),
                    args,
                    None,
                )?;
                let project = self
                    .storage
                    .list_projects(None)?
                    .into_iter()
                    .find(|p| p.id == project_id)
                    .ok_or_else(|| CoreError::NotFound(project_id.into()))?;
                let rp = project
                    .repo_path
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("No linked repository".into()))?;
                let out = naxios_storage::with_repo_lock(rp, || GitService::fetch(Path::new(rp)))?;
                let _ = self.storage.record_audit(name, project_id, &c.name, AuditResult::Success);
                Ok(json!({ "output": out }))
            }
            "resolve_conflict" => {
                let project_id = args
                    .get("project_id")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'project_id'".into()))?;
                let file_path = args
                    .get("path")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'path'".into()))?;
                let mode = args
                    .get("mode")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'mode'".into()))?;
                let res = match mode {
                    "ours" => ConflictResolution::Ours,
                    "theirs" => ConflictResolution::Theirs,
                    "both" => ConflictResolution::Both,
                    _ => return Err(CoreError::InvalidInput("mode must be ours, theirs, or both".into())),
                };
                let c = self.enforce_permission_bound(
                    client_id,
                    Capability::MergeBranches,
                    name,
                    file_path,
                    Some(project_id),
                    args,
                    None,
                )?;
                let project = self
                    .storage
                    .list_projects(None)?
                    .into_iter()
                    .find(|p| p.id == project_id)
                    .ok_or_else(|| CoreError::NotFound(project_id.into()))?;
                let rp = project
                    .repo_path
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("No linked repository".into()))?;
                naxios_storage::with_repo_lock(rp, || {
                    GitService::resolve_conflict(Path::new(rp), file_path, res)
                })?;
                let _ = self.storage.record_audit(name, file_path, &c.name, AuditResult::Success);
                Ok(json!({ "resolved": file_path, "mode": mode }))
            }
            "toggle_check" => {
                let project_id = args
                    .get("project_id")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'project_id'".into()))?;
                let check_id = args
                    .get("check_id")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'check_id'".into()))?;
                let field = args
                    .get("field")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'field'".into()))?;
                let c = self.enforce_permission_bound(
                    client_id,
                    Capability::CreateAndUpdateIssues,
                    name,
                    check_id,
                    Some(project_id),
                    args,
                    None,
                )?;
                let mut chk = self
                    .storage
                    .list_checks(project_id)?
                    .into_iter()
                    .find(|x| x.id == check_id)
                    .ok_or_else(|| CoreError::NotFound(check_id.into()))?;
                match field {
                    "enabled" => chk.enabled = !chk.enabled,
                    "required_before_push" => chk.required_before_push = !chk.required_before_push,
                    _ => return Err(CoreError::InvalidInput("field must be enabled or required_before_push".into())),
                }
                self.storage.upsert_check(&chk)?;
                let _ = self.storage.record_audit(name, check_id, &c.name, AuditResult::Success);
                Ok(json!(chk))
            }
            "delete_check" => {
                let project_id = args
                    .get("project_id")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'project_id'".into()))?;
                let check_id = args
                    .get("check_id")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'check_id'".into()))?;
                let c = self.enforce_permission_bound(
                    client_id,
                    Capability::CreateAndUpdateIssues,
                    name,
                    check_id,
                    Some(project_id),
                    args,
                    None,
                )?;
                if !self.storage.list_checks(project_id)?.iter().any(|x| x.id == check_id) {
                    return Err(CoreError::NotFound(check_id.into()));
                }
                self.storage.delete_check(check_id)?;
                let _ = self.storage.record_audit(name, check_id, &c.name, AuditResult::Success);
                Ok(json!({ "deleted": check_id }))
            }
            "run_check" => {
                let project_id = args
                    .get("project_id")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'project_id'".into()))?;
                let check_id = args
                    .get("check_id")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'check_id'".into()))?;
                let c = self.enforce_permission_bound(
                    client_id,
                    Capability::PushToRemote,
                    name,
                    check_id,
                    Some(project_id),
                    args,
                    None,
                )?;
                let mut chk = self
                    .storage
                    .list_checks(project_id)?
                    .into_iter()
                    .find(|x| x.id == check_id)
                    .ok_or_else(|| CoreError::NotFound(check_id.into()))?;
                if !chk.enabled {
                    return Err(CoreError::InvalidInput("Check is disabled and cannot be run".into()));
                }
                let project = self
                    .storage
                    .list_projects(None)?
                    .into_iter()
                    .find(|p| p.id == project_id)
                    .ok_or_else(|| CoreError::NotFound(project_id.into()))?;
                let rp = project
                    .repo_path
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("No linked repository".into()))?;
                let repo = Path::new(rp);
                let revision = GitService::check_revision(repo);
                let (ok, out) = GitService::run_shell_check(repo, &chk.command);
                chk.last_status = if ok { CheckStatus::Passed } else { CheckStatus::Failed };
                chk.last_output = format!("[Naxios revision {revision}]\n{}", redact_sensitive(&out));
                self.storage.upsert_check(&chk)?;
                let _ = self.storage.record_audit(name, &chk.name, &c.name, AuditResult::Success);
                Ok(json!(chk))
            }
            "list_pull_requests" => {
                let project_id = args
                    .get("project_id")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'project_id'".into()))?;
                let c = self.enforce_permission_bound(
                    client_id,
                    Capability::ReadProjectContext,
                    name,
                    project_id,
                    Some(project_id),
                    args,
                    None,
                )?;
                let project = self
                    .storage
                    .list_projects(None)?
                    .into_iter()
                    .find(|p| p.id == project_id)
                    .ok_or_else(|| CoreError::NotFound(project_id.into()))?;
                let rp = project
                    .repo_path
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("No linked repository".into()))?;
                let prs = GitService::list_pull_requests(Path::new(rp));
                let _ = self.storage.record_audit(name, project_id, &c.name, AuditResult::Success);
                Ok(json!(prs))
            }
            "sync_github_issues" => {
                let project_id = args
                    .get("project_id")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'project_id'".into()))?;
                let c = self.enforce_permission_bound(
                    client_id,
                    Capability::CreateAndUpdateIssues,
                    name,
                    project_id,
                    Some(project_id),
                    args,
                    None,
                )?;
                let project = self
                    .storage
                    .list_projects(None)?
                    .into_iter()
                    .find(|p| p.id == project_id)
                    .ok_or_else(|| CoreError::NotFound(project_id.into()))?;
                let rp = project
                    .repo_path
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("No linked repository".into()))?;
                let gh_issues = GitService::list_github_issues(Path::new(rp))?;
                let existing = self.storage.list_issues(project_id)?;
                let active_sprint = self
                    .storage
                    .list_sprints(project_id)?
                    .into_iter()
                    .find(|s| s.active)
                    .map(|s| s.id);
                let mut imported = 0usize;
                for gh in gh_issues {
                    if existing.iter().any(|i| i.github_issue_number == Some(gh.number)) {
                        continue;
                    }
                    // Naxios is publishing this one: link it instead of importing a copy.
                    if let Some(own) = existing
                        .iter()
                        .find(|i| i.github_issue_number.is_none() && i.github_title() == gh.title)
                    {
                        let mut linked = self.storage.get_issue(&own.id)?;
                        linked.github_issue_number = Some(gh.number);
                        linked.github_url = Some(gh.url);
                        self.storage.upsert_issue(&linked)?;
                        continue;
                    }
                    let id = self.storage.next_issue_id(project_id, &project.key)?;
                    let status = if gh.state.eq_ignore_ascii_case("CLOSED") {
                        IssueStatus::Done
                    } else {
                        IssueStatus::Todo
                    };
                    let issue = Issue {
                        id,
                        project_id: project_id.to_string(),
                        sprint_id: active_sprint.clone(),
                        title: gh.title,
                        description: String::new(),
                        status,
                        priority: Priority::Medium,
                        difficulty: Difficulty::Medium,
                        estimate_hours: 2,
                        assignee: "You".into(),
                        epic: None,
                        branch: None,
                        agent: Some(c.name.clone()),
                        labels: vec!["github".into()],
                        criteria: vec![],
                        github_issue_number: Some(gh.number),
                        github_url: Some(gh.url),
                    };
                    self.storage.upsert_issue(&issue)?;
                    imported += 1;
                }
                let _ = self.storage.record_audit(name, project_id, &c.name, AuditResult::Success);
                Ok(json!({ "project_id": project_id, "imported": imported }))
            }
            "merge_from_main" => {
                let project_id = args
                    .get("project_id")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'project_id'".into()))?;
                let c = self.enforce_permission_bound(
                    client_id,
                    Capability::MergeBranches,
                    name,
                    project_id,
                    Some(project_id),
                    args,
                    None,
                )?;
                let project = self
                    .storage
                    .list_projects(None)?
                    .into_iter()
                    .find(|p| p.id == project_id)
                    .ok_or_else(|| CoreError::NotFound(project_id.into()))?;
                let rp = project
                    .repo_path
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("No linked repository".into()))?;
                let base = args
                    .get("base_branch")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&project.default_branch);
                let (conflicts, msg) = naxios_storage::with_repo_lock(rp, || {
                    GitService::merge_from_base(Path::new(rp), base)
                })?;
                let _ = self.storage.record_audit(name, base, &c.name, AuditResult::Success);
                Ok(json!({ "conflicts": conflicts, "message": msg }))
            }
            "move_file_to_issue_branch" => {
                let project_id = args
                    .get("project_id")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'project_id'".into()))?;
                let issue_id = args
                    .get("issue_id")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'issue_id'".into()))?;
                let file_path = args
                    .get("file_path")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'file_path'".into()))?;
                let c = self.enforce_permission_bound(
                    client_id,
                    Capability::CreateBranches,
                    name,
                    file_path,
                    Some(project_id),
                    args,
                    None,
                )?;
                let mut issue = self.storage.get_issue(issue_id)?;
                if issue.project_id != project_id {
                    return Err(CoreError::InvalidInput("Wrong project".into()));
                }
                let project = self
                    .storage
                    .list_projects(None)?
                    .into_iter()
                    .find(|p| p.id == project_id)
                    .ok_or_else(|| CoreError::NotFound(project_id.into()))?;
                let rp = project
                    .repo_path
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("No linked repository".into()))?;
                let branch = issue
                    .branch
                    .clone()
                    .unwrap_or_else(|| format!("feat/{}", issue.id.to_lowercase()));
                naxios_storage::with_repo_lock(rp, || {
                    let repo = Path::new(rp);
                    let status = GitService::status(repo)?;
                    if status.branch != branch {
                        if status.branches.iter().any(|b| b == &branch) {
                            GitService::switch_branch(repo, &branch)?;
                        } else {
                            GitService::create_branch(repo, &branch)?;
                        }
                    }
                    GitService::stage_file(repo, file_path)
                })?;
                issue.branch = Some(branch.clone());
                self.storage.upsert_issue(&issue)?;
                let _ = self.storage.record_audit(name, file_path, &c.name, AuditResult::Success);
                Ok(json!({ "issue_id": issue.id, "branch": branch, "staged_file": file_path }))
            }
            "ship_issue_pr" => {
                let project_id = args
                    .get("project_id")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'project_id'".into()))?;
                let issue_id = args
                    .get("issue_id")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'issue_id'".into()))?;
                let dry_run = args.get("dry_run").and_then(|v| v.as_bool()).unwrap_or(true);
                let cap = if dry_run {
                    Capability::ReadProjectContext
                } else {
                    Capability::PushToRemote
                };
                let c = self.enforce_permission_bound(
                    client_id,
                    cap,
                    name,
                    issue_id,
                    Some(project_id),
                    args,
                    None,
                )?;
                let issue = self.storage.get_issue(issue_id)?;
                if issue.project_id != project_id {
                    return Err(CoreError::InvalidInput("Wrong project".into()));
                }
                let project = self
                    .storage
                    .list_projects(None)?
                    .into_iter()
                    .find(|p| p.id == project_id)
                    .ok_or_else(|| CoreError::NotFound(project_id.into()))?;
                let rp = project
                    .repo_path
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("No linked repository".into()))?;
                let branch = issue
                    .branch
                    .clone()
                    .ok_or_else(|| CoreError::InvalidInput("Issue has no linked branch".into()))?;
                let base = args
                    .get("base_branch")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&project.default_branch);
                if dry_run {
                    let _ = self.storage.record_audit(name, issue_id, &c.name, AuditResult::Success);
                    return Ok(json!({
                        "dry_run": true,
                        "issue_id": issue.id,
                        "branch": branch,
                        "base_branch": base,
                        "title": format!("[{}] {}", issue.id, issue.title)
                    }));
                }
                self.run_required_pre_push_checks(project_id, Path::new(rp))?;
                let push_out = naxios_storage::with_repo_lock(rp, || {
                    GitService::push_named_branch(Path::new(rp), &branch)
                })?;
                let _ = self.storage.record_audit(name, &branch, &c.name, AuditResult::Success);
                Ok(json!({
                    "dry_run": false,
                    "issue_id": issue.id,
                    "branch": branch,
                    "base_branch": base,
                    "push_output": push_out
                }))
            }
            "set_agent_budget" => {
                let project_id = args
                    .get("project_id")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'project_id'".into()))?;
                let issue_id = args
                    .get("issue_id")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'issue_id'".into()))?;
                let cap_cents = args
                    .get("cap_cents")
                    .and_then(|v| v.as_i64())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'cap_cents'".into()))?;
                let c = self.enforce_permission_bound(
                    client_id,
                    Capability::PlanSprints,
                    name,
                    issue_id,
                    Some(project_id),
                    args,
                    None,
                )?;
                let issue = self.storage.get_issue(issue_id)?;
                if issue.project_id != project_id {
                    return Err(CoreError::InvalidInput("Wrong project".into()));
                }
                self.storage.set_budget(project_id, issue_id, cap_cents)?;
                let (cap, used) = self.storage.budget(project_id, issue_id)?;
                let _ = self.storage.record_audit(name, issue_id, &c.name, AuditResult::Success);
                Ok(json!({ "project_id": project_id, "issue_id": issue_id, "cap_cents": cap, "used_or_reserved_cents": used }))
            }
            "storage_diagnose" => {
                let c = self.enforce_permission_bound(
                    client_id,
                    Capability::ReadProjectContext,
                    name,
                    "storage",
                    None,
                    args,
                    None,
                )?;
                let diag = self.storage.diagnose()?;
                let _ = self.storage.record_audit(name, "storage", &c.name, AuditResult::Success);
                Ok(json!(diag))
            }
            "sprint_capacity" => {
                let project_id = args
                    .get("project_id")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'project_id'".into()))?;
                let capacity_hours = args
                    .get("capacity_hours")
                    .and_then(|v| v.as_u64())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'capacity_hours'".into()))?
                    as u32;
                let sprint_id = args.get("sprint_id").and_then(|v| v.as_str());
                let c = self.enforce_permission_bound(
                    client_id,
                    Capability::ReadProjectContext,
                    name,
                    project_id,
                    Some(project_id),
                    args,
                    None,
                )?;
                let issues: Vec<Issue> = self
                    .storage
                    .list_issues(project_id)?
                    .into_iter()
                    .filter(|i| sprint_id.is_none_or(|sid| i.sprint_id.as_deref() == Some(sid)))
                    .collect();
                let report = SprintCapacityReport::compute(capacity_hours, &issues);
                let _ = self.storage.record_audit(name, project_id, &c.name, AuditResult::Success);
                Ok(json!(report))
            }
            "get_audit_log" => {
                let c = self.enforce_permission(
                    client_id,
                    Capability::ReadProjectContext,
                    name,
                    "audit_log",
                )?;
                let entries = self.storage.list_audit_log(50)?;
                let _ = self
                    .storage
                    .record_audit(name, "audit_log", &c.name, AuditResult::Success);
                Ok(json!(entries))
            }
            _ => self.extra_call(client_id,name,args),
        }
    }

    pub fn tool_definitions() -> Vec<Value> {
        let mut tools=vec![
            json!({"name":"list_local_routes","description":"List opted-in local AI models and operations for this project.","inputSchema":{"type":"object","required":["project_id"],"properties":{"project_id":{"type":"string"}}}}),
            json!({"name":"run_local_model","description":"Send only supplied text to the opted-in local model. Returns a suggestion without applying changes.","inputSchema":{"type":"object","required":["project_id","operation","input"],"properties":{"project_id":{"type":"string"},"operation":{"type":"string","enum":["commit","classification","review","docs","conflicts"]},"input":{"type":"string","maxLength":32768}}}}),
            json!({"name":"list_agent_runs","description":"Recent agent runs without prompts or output. Optionally filter by issue.","inputSchema":{"type":"object","required":["project_id"],"properties":{"project_id":{"type":"string"},"issue_id":{"type":"string"}}}}),
            json!({"name":"get_agent_budget","description":"Issue spending and outstanding reservations in US cents","inputSchema":{"type":"object","required":["project_id","issue_id"],"properties":{"project_id":{"type":"string"},"issue_id":{"type":"string"}}}}),
            json!({"name":"get_issue_activity","description":"Project issue time tracking","inputSchema":{"type":"object","required":["project_id"],"properties":{"project_id":{"type":"string"}}}}),
            json!({"name":"create_sprint","description":"Plan an inactive sprint without changing the active one","inputSchema":{"type":"object","required":["project_id","name"],"properties":{"project_id":{"type":"string"},"name":{"type":"string"},"goal":{"type":"string"},"idempotency_key":{"type":"string"},"approval_id":{"type":"string"}}}}),
            json!({"name":"list_sprints","description":"List project sprints","inputSchema":{"type":"object","required":["project_id"],"properties":{"project_id":{"type":"string"}}}}),
            json!({"name":"set_criterion","description":"Set the completion state of one acceptance criterion","inputSchema":{"type":"object","required":["project_id","issue_id","criterion_id","completed"],"properties":{"project_id":{"type":"string"},"issue_id":{"type":"string"},"criterion_id":{"type":"string"},"completed":{"type":"boolean"}}}}),
            json!({"name":"git_abort_merge","description":"Back up tracked edits and abort the exact reviewed pending_merge. Requires merge permission.","inputSchema":{"type":"object","required":["project_id","review"],"properties":{"project_id":{"type":"string"},"review":{"type":"object"}}}}),
            json!({"name":"git_move_branch","description":"Pass one branch_inventory row as review. Omit destination to retire a local branch, supply destination to restore a retired branch.","inputSchema":{"type":"object","required":["project_id","review"],"properties":{"project_id":{"type":"string"},"review":{"type":"object"},"destination":{"type":"string"}}}}),
            json!({"name":"git_revert","description":"Create a local revert commit from the exact revert_preview result. Never pushes.","inputSchema":{"type":"object","required":["project_id","review"],"properties":{"project_id":{"type":"string"},"review":{"type":"object"}}}}),
            json!({"name":"git_restore_reviewed","description":"Apply an exact restore_preview to the working file only after review. Saves a checkpoint. Pass its ID as undo with the same path for a reversal preview. Requires commit permission.","inputSchema":{"type":"object","required":["project_id","review"],"properties":{"project_id":{"type":"string"},"review":{"type":"object"}}}}),
            json!({"name":"git_restore_hunk","description":"Restore one zero-based hunk from an index_preview review.","inputSchema":{"type":"object","required":["project_id","review","index"],"properties":{"project_id":{"type":"string"},"review":{"type":"object"},"index":{"type":"integer","minimum":0}}}}),
            json!({"name":"git_inspect","description":"Read linked Git data. For schema_docs pass a repository-relative SQLite migrations directory as a. For restore_preview pass a as a JSON string with path and revision (optional symbol for top-level Rust body) or path and undo checkpoint. Missing source means deletion. release_preview takes base tag a and optional end revision b. For revision_tree, revision_file, revision_compare and symbol_history use a=HEAD, full ref or reachable SHA. b is a path filter, exact path, JSON string {revision,before,after} or JSON string {path,symbol} respectively. For since_tag pass the exact local tag as a. Health returns branch dates and source markers at HEAD. For conflict_file and conflict_plan pass serialized simulate result as a and path or serialized path-to-ours/theirs map as b. For simulate pass full source and target refs as a,b. For point, point_files and index_preview pass checkpoint SHA as a. For point_diff also pass file path as b. For history a is row count. For worktree_preview pass base SHA and issue key. For containing_refs pass commit SHA as a. For revert_preview or commit_diff pass SHA and parent SHA.","inputSchema":{"type":"object","required":["project_id","action"],"properties":{"project_id":{"type":"string"},"action":{"type":"string","enum":["health","schema_docs","restore_preview","release_preview","revision_tree","revision_file","revision_compare","symbol_history","since_tag","worktree_inventory","worktree_preview","worktree_overlaps","containing_refs","action_history","pending_merge","conflict_plan","conflict_file","branch_inventory","revert_preview","refs","simulate","points","point","catalog","point_files","point_diff","capture_preview","index_preview","worktrees","history","commit_diff"]},"a":{"type":"string"},"b":{"type":"string"}}}}),
            json!({"name":"git_groups","description":"Preview unstaged tracked blocks and their version for review","inputSchema":{"type":"object","required":["project_id"],"properties":{"project_id":{"type":"string"}}}}),
            json!({"name":"git_stage_group","description":"Stage only reviewed block IDs from a current git_groups preview","inputSchema":{"type":"object","required":["project_id","version","ids"],"properties":{"project_id":{"type":"string"},"version":{"type":"string"},"ids":{"type":"array","items":{"type":"integer","minimum":0}}}}}),
            json!({"name":"git_checkpoint","description":"Snapshot tracked work and index locally","inputSchema":{"type":"object","required":["project_id"],"properties":{"project_id":{"type":"string"}}}}),
            json!({"name":"git_recover","description":"Recover a checkpoint into a new sibling worktree","inputSchema":{"type":"object","required":["project_id","checkpoint"],"properties":{"project_id":{"type":"string"},"checkpoint":{"type":"string"}}}}),
            json!({"name":"git_worktree","description":"Create a sibling worktree and new branch from a full commit SHA","inputSchema":{"type":"object","required":["project_id","base","label"],"properties":{"project_id":{"type":"string"},"base":{"type":"string"},"label":{"type":"string"}}}}),
            json!({"name":"start_issues","description":"Atomically start matching Backlog issues, preserving other statuses. A wrong title or project cancels the batch.","inputSchema":{"type":"object","required":["project_id","items"],"properties":{"project_id":{"type":"string"},"items":{"type":"array","minItems":1,"maxItems":100,"items":{"type":"object","required":["issue_id","title"],"properties":{"issue_id":{"type":"string"},"title":{"type":"string"}}}}}}}),
            json!({ "name": "list_workspaces", "description": "List all Naxios workspaces", "inputSchema": { "type": "object", "properties": {} } }),
            json!({ "name": "list_projects", "description": "List all projects in the workspace", "inputSchema": { "type": "object", "properties": {} } }),
            json!({ "name": "create_project", "description": "Create a new project with an initial active sprint and optional local Git repo path", "inputSchema": { "type": "object", "required": ["name"], "properties": { "name": { "type": "string" }, "key": { "type": "string" }, "repo_path": { "type": "string" }, "description": { "type": "string" } } } }),
            json!({ "name": "get_project_context", "description": "Get full project context including sprints, issues, and docs", "inputSchema": { "type": "object", "properties": { "project_id": { "type": "string" } } } }),
            json!({ "name": "list_issues", "description": "List issues for a project", "inputSchema": { "type": "object", "properties": { "project_id": { "type": "string" } } } }),
            json!({ "name": "create_issue", "description": "Create a new issue in a project. If the project is linked to a GitHub repository, the title and description are also published there as a GitHub issue; github_error in the result means that step failed but the issue is saved in Naxios, so do not create it again", "inputSchema": { "type": "object", "required": ["title"], "properties": { "sprint_id":{"type":"string"}, "criteria":{"type":"array","items":{"type":"string"}}, "project_id": { "type": "string" }, "title": { "type": "string" }, "description": { "type": "string" }, "priority": { "type": "string" }, "estimate_hours": { "type": "integer" }, "idempotency_key": { "type": "string" }, "approval_id": { "type": "string" } } } }),
            json!({ "name": "move_issue", "description": "Move an issue to a new Kanban status. Its linked GitHub issue is closed when it enters Done and reopened when it leaves; github_error in the result means the move was saved in Naxios but GitHub was not updated", "inputSchema": { "type": "object", "required": ["issue_id", "status"], "properties": { "project_id": { "type": "string" }, "issue_id": { "type": "string" }, "status": { "type": "string" }, "approval_id": { "type": "string" } } } }),
            json!({ "name": "generate_feature_plan", "description": "Generate an epic and estimated issues from a feature description", "inputSchema": { "type": "object", "required": ["prompt"], "properties": { "prompt": { "type": "string" } } } }),
            json!({ "name": "git_status", "description": "Inspect local Git repository status and changed files", "inputSchema": { "type": "object", "properties": { "repo_path": { "type": "string" } } } }),
            json!({ "name": "git_commit", "description": "Create a Git commit in the repository", "inputSchema": { "type": "object", "required": ["message"], "properties": { "project_id": { "type": "string" }, "repo_path": { "type": "string" }, "message": { "type": "string" }, "approval_id": { "type": "string" } } } }),
            json!({ "name": "git_push", "description": "Push local commits to the remote (subject to approval policy)", "inputSchema": { "type": "object", "properties": { "project_id": { "type": "string" }, "repo_path": { "type": "string" }, "branch": { "type": "string" }, "approval_id": { "type": "string" } } } }),
            json!({ "name": "add_comment", "description": "Add a comment to an issue", "inputSchema": { "type": "object", "required": ["issue_id", "body"], "properties": { "project_id": { "type": "string" }, "issue_id": { "type": "string" }, "body": { "type": "string" }, "approval_id": { "type": "string" } } } }),
            json!({ "name": "delete_issue", "description": "Delete an issue and its comments", "inputSchema": { "type": "object", "required": ["issue_id"], "properties": { "project_id": { "type": "string" }, "issue_id": { "type": "string" }, "approval_id": { "type": "string" } } } }),
            json!({ "name": "list_checks", "description": "List custom pre-push verification checks for a project", "inputSchema": { "type": "object", "properties": { "project_id": { "type": "string" } } } }),
            json!({ "name": "add_check", "description": "Add a custom pre-push verification check (e.g. cargo test, npm run build) to a project", "inputSchema": { "type": "object", "required": ["project_id", "name", "command"], "properties": { "project_id": { "type": "string" }, "name": { "type": "string" }, "command": { "type": "string" }, "required_before_push": { "type": "boolean" } } } }),
            json!({ "name": "update_issue", "description": "Update an existing issue's title, description, estimate, priority, or difficulty within its project", "inputSchema": { "type": "object", "required": ["project_id", "issue_id"], "properties": { "project_id": { "type": "string" }, "issue_id": { "type": "string" }, "title": { "type": "string" }, "description": { "type": "string" }, "estimate_hours": { "type": "integer", "minimum": 1 }, "priority": { "type": "string" }, "difficulty": { "type": "string" }, "approval_id": { "type": "string" } } } }),
            json!({ "name": "activate_sprint", "description": "Atomically activate one sprint in a project and update active_sprint_id", "inputSchema": { "type": "object", "required": ["project_id", "sprint_id"], "properties": { "project_id": { "type": "string" }, "sprint_id": { "type": "string" }, "approval_id": { "type": "string" } } } }),
            json!({ "name": "delete_sprint", "description": "Delete a sprint within a project, moving its issues to backlog and updating active sprint", "inputSchema": { "type": "object", "required": ["project_id", "sprint_id"], "properties": { "project_id": { "type": "string" }, "sprint_id": { "type": "string" }, "approval_id": { "type": "string" } } } }),
            json!({ "name": "delete_project", "description": "Delete project metadata from SQLite after explicit name confirmation. Never deletes local Git repositories. Requires Delete project.", "inputSchema": { "type": "object", "required": ["project_id", "confirm_name"], "properties": { "project_id": { "type": "string" }, "confirm_name": { "type": "string" }, "approval_id": { "type": "string" } } } }),
            json!({ "name": "list_documents", "description": "List documentation pages for a project", "inputSchema": { "type": "object", "required": ["project_id"], "properties": { "project_id": { "type": "string" } } } }),
            json!({ "name": "upsert_document", "description": "Create or update a project documentation page", "inputSchema": { "type": "object", "required": ["project_id", "title", "content"], "properties": { "project_id": { "type": "string" }, "id": { "type": "string" }, "title": { "type": "string" }, "category": { "type": "string" }, "content": { "type": "string" }, "approval_id": { "type": "string" } } } }),
            json!({ "name": "git_fetch", "description": "Fetch remote refs for a project repository without mutating the working tree", "inputSchema": { "type": "object", "required": ["project_id"], "properties": { "project_id": { "type": "string" } } } }),
            json!({ "name": "resolve_conflict", "description": "Resolve a conflicted path using ours, theirs, or both. Requires Merge branches.", "inputSchema": { "type": "object", "required": ["project_id", "path", "mode"], "properties": { "project_id": { "type": "string" }, "path": { "type": "string" }, "mode": { "type": "string", "enum": ["ours", "theirs", "both"] }, "approval_id": { "type": "string" } } } }),
            json!({ "name": "toggle_check", "description": "Toggle enabled or required_before_push on a project pre-push check", "inputSchema": { "type": "object", "required": ["project_id", "check_id", "field"], "properties": { "project_id": { "type": "string" }, "check_id": { "type": "string" }, "field": { "type": "string", "enum": ["enabled", "required_before_push"] }, "approval_id": { "type": "string" } } } }),
            json!({ "name": "delete_check", "description": "Delete a project pre-push check by ID", "inputSchema": { "type": "object", "required": ["project_id", "check_id"], "properties": { "project_id": { "type": "string" }, "check_id": { "type": "string" }, "approval_id": { "type": "string" } } } }),
            json!({ "name": "run_check", "description": "Execute an enabled project pre-push check and record its revision-bound outcome", "inputSchema": { "type": "object", "required": ["project_id", "check_id"], "properties": { "project_id": { "type": "string" }, "check_id": { "type": "string" }, "approval_id": { "type": "string" } } } }),
            json!({ "name": "list_pull_requests", "description": "List open pull requests for a project's linked repository", "inputSchema": { "type": "object", "required": ["project_id"], "properties": { "project_id": { "type": "string" } } } }),
            json!({ "name": "sync_github_issues", "description": "Import unlinked GitHub issues into the project without creating duplicates", "inputSchema": { "type": "object", "required": ["project_id"], "properties": { "project_id": { "type": "string" }, "approval_id": { "type": "string" } } } }),
            json!({ "name": "merge_from_main", "description": "Merge the project default/base branch into the current branch. Requires Merge branches.", "inputSchema": { "type": "object", "required": ["project_id"], "properties": { "project_id": { "type": "string" }, "base_branch": { "type": "string" }, "approval_id": { "type": "string" } } } }),
            json!({ "name": "move_file_to_issue_branch", "description": "Switch to or create an issue branch and stage only the selected file", "inputSchema": { "type": "object", "required": ["project_id", "issue_id", "file_path"], "properties": { "project_id": { "type": "string" }, "issue_id": { "type": "string" }, "file_path": { "type": "string" }, "approval_id": { "type": "string" } } } }),
            json!({ "name": "ship_issue_pr", "description": "Preview (dry_run=true) or push an issue branch for PR delivery (requires Push to remote when dry_run=false)", "inputSchema": { "type": "object", "required": ["project_id", "issue_id"], "properties": { "project_id": { "type": "string" }, "issue_id": { "type": "string" }, "base_branch": { "type": "string" }, "dry_run": { "type": "boolean" }, "approval_id": { "type": "string" } } } }),
            json!({ "name": "set_agent_budget", "description": "Configure the spending cap in US cents for an issue", "inputSchema": { "type": "object", "required": ["project_id", "issue_id", "cap_cents"], "properties": { "project_id": { "type": "string" }, "issue_id": { "type": "string" }, "cap_cents": { "type": "integer", "minimum": 0 }, "approval_id": { "type": "string" } } } }),
            json!({ "name": "storage_diagnose", "description": "Inspect SQLite schema version, integrity check, active sprint consistency, and shared repo groups", "inputSchema": { "type": "object", "properties": {} } }),
            json!({ "name": "sprint_capacity", "description": "Compute committed vs capacity hours, excess hours, and unknown-estimate issues for a project/sprint", "inputSchema": { "type": "object", "required": ["project_id", "capacity_hours"], "properties": { "project_id": { "type": "string" }, "capacity_hours": { "type": "integer", "minimum": 0 }, "sprint_id": { "type": "string" } } } }),
            json!({ "name": "get_audit_log", "description": "Read recent MCP audit log entries", "inputSchema": { "type": "object", "properties": {} } }),
        ];
        tools.extend(Self::extra_definitions());
        tools
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_enforces_permissions_and_logs_audit() {
        let storage = Storage::open_in_memory().unwrap();
        let server = McpServer::new(storage, "claude-code");

        // Claude Code is allowed to create issues
        let created = server
            .call_tool("claude-code", "create_issue", &json!({ "title": "Add MCP tests" }))
            .unwrap();
        assert_eq!(created["id"], "PF-029");

        for name in ["git_move_branch","git_restore_hunk","git_restore_reviewed","git_revert","git_abort_merge","git_apply_preview","git_restore_index","git_pin"] {
            let args=if name=="git_pin"{json!({"project_id":"proj-pf","checkpoint":"test","pinned":true})}else{json!({"project_id":"proj-pf","review":{}})};
            let result=server.call_tool("gemini-cli",name,&args);
            assert!(matches!(result,Err(CoreError::PermissionDenied(_))),"{name}: {result:?}");
        }
        // Claude Code requires approval for git_push
        let push_res = server.call_tool("claude-code", "git_push", &json!({ "branch": "feature/PF-024" }));
        assert!(matches!(push_res, Err(CoreError::ApprovalRequired(_))));

        // Gemini CLI is read-only and blocked from creating issues
        let denied = server.call_tool("gemini-cli", "create_issue", &json!({ "title": "Blocked" }));
        assert!(matches!(denied, Err(CoreError::PermissionDenied(_))));

        // C1: add_check requires human approval (PushToRemote) by default so clients cannot plant shell RCE
        let chk_args = json!({
            "project_id": "proj-pf",
            "name": "Cargo Test",
            "command": "cargo test --workspace",
            "required_before_push": true
        });
        let chk_err = server
            .call_tool("claude-code", "add_check", &chk_args)
            .unwrap_err();
        assert!(matches!(chk_err, CoreError::ApprovalRequired(_)));
        let chk_appr = chk_err
            .to_string()
            .split("approval_id=")
            .nth(1)
            .unwrap()
            .trim_end_matches(']')
            .to_string();
        server.storage.resolve_approval(&chk_appr, true).unwrap();
        let mut approved_chk_args = chk_args.clone();
        approved_chk_args["approval_id"] = json!(chk_appr);
        let chk = server
            .call_tool("claude-code", "add_check", &approved_chk_args)
            .unwrap();
        assert_eq!(chk["name"], "Cargo Test");
        for tool in ["list_agent_runs", "get_agent_budget", "get_issue_activity"] {
            assert!(server.call_tool("claude-code",tool,&json!({"project_id":"proj-pf","issue_id":"PF-024"})).is_ok());
            assert!(server.call_tool("claude-code",tool,&json!({"project_id":"unknown"})).is_err());
        }
        let checks = server
            .call_tool("claude-code", "list_checks", &json!({ "project_id": "proj-pf" }))
            .unwrap();
        assert!(checks
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["name"] == "Cargo Test"));
    }

    #[test]
    fn create_issue_publishes_to_github_and_reports_failures() {
        let repo = std::env::temp_dir().join(format!("nx-gh-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&repo).unwrap();
        let git = |args: &[&str]| {
            assert!(std::process::Command::new("git").current_dir(&repo).args(args).status().unwrap().success());
        };
        git(&["init", "-q"]);
        let server = |create| {
            let storage = Storage::open_in_memory().unwrap();
            storage.attach_repository("proj-pf", repo.to_str().unwrap()).unwrap();
            McpServer::new(storage, "claude-code").with_github_issues(GitHubIssues {
                create,
                close: |_, n| Err(CoreError::Git(format!("closed {n}"))),
                reopen: |_, n| Err(CoreError::Git(format!("reopened {n}"))),
            })
        };
        let args = json!({"project_id":"proj-pf","title":"Publish me","description":"Body","idempotency_key":"gh-1"});
        let create = |s: &McpServer| s.call_tool("claude-code", "create_issue", &args).unwrap();

        // Without a GitHub remote, the issue stays local and nothing is reported.
        let local = create(&server(|_, _, _| panic!("no GitHub remote")));
        assert!(local["github_issue_number"].is_null() && local.get("github_error").is_none());

        git(&["remote", "add", "origin", "git@github.com:example/example.git"]);
        let ok = server(|_, title, body| {
            assert!(title == "[PF-029] Publish me" && body == "Body" || title == "[PF-030] Already done");
            Ok((7, "https://github.com/example/example/issues/7".into()))
        });
        let issue = create(&ok);
        assert_eq!(issue["github_issue_number"], 7);
        assert_eq!(ok.storage.get_issue("PF-029").unwrap().github_issue_number, Some(7));
        assert_eq!(create(&ok), issue);

        // Only entering or leaving Done reaches GitHub. The stubs fail to show which call ran.
        let moved = |status: &str| {
            let args = json!({"project_id":"proj-pf","issue_id":"PF-029","status":status});
            let val = ok.call_tool("claude-code", "move_issue", &args).unwrap();
            assert_eq!(json!(ok.storage.get_issue("PF-029").unwrap().status), val["status"]);
            val["github_error"].as_str().unwrap_or("").to_string()
        };
        assert_eq!(moved("in_review"), "");
        assert!(moved("done").contains("closed 7"));
        assert_eq!(moved("done"), "");
        assert!(moved("todo").contains("reopened 7"));
        let args = json!({"project_id":"proj-pf","title":"Already done","status":"done"});
        let done = ok.call_tool("claude-code", "create_issue", &args).unwrap();
        assert_eq!(done["github_issue_number"], 7);
        assert!(done["github_error"].as_str().unwrap().contains("closed 7"));

        // A GitHub failure keeps the local issue and tells the client why.
        let failing = server(|_, _, _| Err(CoreError::Git("not logged in".into())));
        let issue = create(&failing);
        assert!(issue["github_error"].as_str().unwrap().contains("not logged in"));
        assert_eq!(failing.storage.get_issue("PF-029").unwrap().github_issue_number, None);
        std::fs::remove_dir_all(&repo).unwrap();
    }

    #[test]
    fn sprint_criteria_round_trip_and_client_binding() {
        let server = McpServer::new(Storage::open_in_memory().unwrap(), "gemini-cli");
        let call = |name, args: Value| server.call_tool("claude-code", name, &args);
        let sprint = call("create_sprint", json!({"project_id":"proj-pf","name":"Test sprint"})).unwrap();
        assert_eq!(sprint["active"], false);
        assert!(call("create_issue", json!({"title":"Wrong","sprint_id":"other"})).is_err());
        let issue = call("create_issue",json!({"title":"Check","sprint_id":sprint["id"],"criteria":["Run tests"]})).unwrap();
        let args=json!({"project_id":"proj-pf","issue_id":issue["id"],"criterion_id":issue["criteria"][0]["id"],"completed":true});
        for _ in 0..2 {
            assert_eq!(call("set_criterion",args.clone()).unwrap()["criteria"][0]["completed"],true);
        }
        let spoof = json!({"name":"create_issue","arguments":{"title":"Spoof","client_id":"claude-code"}});
        server.dispatch(json!(1),"tools/call",&spoof);
        assert!(!server.storage.list_issues("proj-pf").unwrap().iter().any(|i| i.title=="Spoof"));
    }

    #[test]
    fn jsonrpc_initialize_and_tools_list() {
        let storage = Storage::open_in_memory().unwrap();
        let server = McpServer::new(storage, "claude-code");

        let resp_str = server
            .handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#)
            .unwrap();
        let v: Value = serde_json::from_str(&resp_str).unwrap();
        assert_eq!(v["result"]["serverInfo"]["name"], "naxios-mcp");

        let list_str = server
            .handle_line(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#)
            .unwrap();
        let lv: Value = serde_json::from_str(&list_str).unwrap();
        assert!(lv["result"]["tools"].as_array().unwrap().len() >= 10);
    }

    #[test]
    fn mcp_05_5_bound_approval_concurrency_tamper_expiry_revocation_and_redaction() {
        let dir = std::env::temp_dir().join(format!("nx-05-5-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("approvals.db");

        // Configure gemini-cli so CreateAndUpdateIssues requires human approval
        let storage = Storage::open(&db_path).unwrap();
        let mut gemini = storage.get_mcp_client("gemini-cli").unwrap();
        gemini
            .permissions
            .insert(Capability::CreateAndUpdateIssues, PermissionLevel::Approval);
        storage.upsert_mcp_client(&gemini).unwrap();

        let server = McpServer::new(storage, "gemini-cli");
        let args = json!({
            "project_id": "proj-pf",
            "title": "Rotate ghp_FAKESECRETTOKEN123 key"
        });

        // 1. Initial call creates a bound pending approval and redacts audit
        let err = server
            .call_tool("gemini-cli", "create_issue", &args)
            .unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("approval_id="), "Expected approval_id in {msg}");
        let approval_id = msg
            .split("approval_id=")
            .nth(1)
            .unwrap()
            .trim_end_matches(']')
            .to_string();

        // Audit log must never store the raw secret
        let audit = server.storage.list_audit_log(20).unwrap();
        assert!(!audit.iter().any(|a| a.target.contains("ghp_FAKESECRETTOKEN123")));

        // 2. Execution before human decision is denied
        let mut with_token = args.clone();
        with_token["approval_id"] = json!(approval_id);
        assert!(matches!(
            server.call_tool("gemini-cli", "create_issue", &with_token),
            Err(CoreError::PermissionDenied(_))
        ));

        // 3. Human approves decision
        server.storage.resolve_approval(&approval_id, true).unwrap();

        // 4. Tampering with any argument requires a fresh decision (and does not consume token)
        let tampered = json!({
            "project_id": "proj-pf",
            "title": "Tampered title",
            "approval_id": approval_id
        });
        assert!(matches!(
            server.call_tool("gemini-cli", "create_issue", &tampered),
            Err(CoreError::PermissionDenied(_))
        ));

        // 5. Concurrent execution with the same approval_id produces AT MOST ONE mutation
        let p1 = db_path.clone();
        let p2 = db_path.clone();
        let a1 = with_token.clone();
        let a2 = with_token.clone();
        let t1 = std::thread::spawn(move || {
            let s = McpServer::new(Storage::open(&p1).unwrap(), "gemini-cli");
            s.call_tool("gemini-cli", "create_issue", &a1).is_ok()
        });
        let t2 = std::thread::spawn(move || {
            let s = McpServer::new(Storage::open(&p2).unwrap(), "gemini-cli");
            s.call_tool("gemini-cli", "create_issue", &a2).is_ok()
        });
        let successes = usize::from(t1.join().unwrap()) + usize::from(t2.join().unwrap());
        assert_eq!(successes, 1, "Exactly one concurrent execution must succeed");

        // 6. Replaying the consumed token is rejected
        assert!(matches!(
            server.call_tool("gemini-cli", "create_issue", &with_token),
            Err(CoreError::PermissionDenied(_))
        ));

        // 7. Expiration rejects decision & execution
        let expired_id = "appr-expired-test".to_string();
        server
            .storage
            .upsert_approval(&ApprovalRequest {
                id: expired_id.clone(),
                client_id: "gemini-cli".into(),
                client_name: "Gemini CLI".into(),
                action: "create_issue".into(),
                target: "Expired test".into(),
                reason: "Expired".into(),
                created_at: "00:00:00".into(),
                status: ApprovalStatus::Pending,
                project_id: Some("proj-pf".into()),
                args_hash: Some(canonical_args_hash(&args)),
                revision: None,
                expires_at: Some(1),
                consumed_at: None,
            })
            .unwrap();
        assert!(matches!(
            server.storage.resolve_approval(&expired_id, true),
            Err(CoreError::PermissionDenied(_))
        ));

        // 8. Revocation after approval blocks execution
        let err2 = server
            .call_tool("gemini-cli", "create_issue", &json!({"project_id":"proj-pf","title":"Revoke test"}))
            .unwrap_err()
            .to_string();
        let rev_id = err2.split("approval_id=").nth(1).unwrap().trim_end_matches(']').to_string();
        server.storage.resolve_approval(&rev_id, true).unwrap();
        let mut revoked = server.storage.get_mcp_client("gemini-cli").unwrap();
        revoked
            .permissions
            .insert(Capability::CreateAndUpdateIssues, PermissionLevel::Blocked);
        server.storage.upsert_mcp_client(&revoked).unwrap();
        assert!(matches!(
            server.call_tool(
                "gemini-cli",
                "create_issue",
                &json!({"project_id":"proj-pf","title":"Revoke test","approval_id":rev_id})
            ),
            Err(CoreError::PermissionDenied(_))
        ));

        drop(server);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn x03_resources_pagination_prompts_and_revocation() {
        let storage = Storage::open_in_memory().unwrap();
        // Add 5 projects (5 * 5 = 25 resources > page size 20) to exercise pagination
        for i in 0..5 {
            storage
                .upsert_project(&Project {
                    id: format!("proj-pg-{i}"),
                    workspace_id: "ws-default".into(),
                    key: format!("P{i}"),
                    name: format!("Paged {i}"),
                    slug: format!("paged-{i}"),
                    description: "".into(),
                    repo_path: None,
                    default_branch: "main".into(),
                    active_sprint_id: None,
                })
                .unwrap();
        }
        let server = McpServer::new(storage, "gemini-cli");

        let page1 = server.dispatch(json!(1), "resources/list", &json!({}));
        let r1 = page1.result.unwrap();
        assert_eq!(r1["resources"].as_array().unwrap().len(), 20);
        let cursor = r1["nextCursor"].as_str().unwrap().to_string();

        let page2 = server.dispatch(json!(2), "resources/list", &json!({"cursor": cursor}));
        let r2 = page2.result.unwrap();
        assert!(!r2["resources"].as_array().unwrap().is_empty());
        assert!(r2.get("nextCursor").is_none());

        // Read sprints/documents/activity resources
        let sprints_res = server.dispatch(
            json!(3),
            "resources/read",
            &json!({"uri": "nexus://projects/proj-pf/sprints"}),
        );
        assert!(sprints_res.error.is_none());

        // Prompts list & get
        let plist = server.dispatch(json!(4), "prompts/list", &json!({}));
        assert_eq!(plist.result.unwrap()["prompts"].as_array().unwrap().len(), 4);
        let pget = server.dispatch(
            json!(5),
            "prompts/get",
            &json!({"name": "plan_sprint", "arguments": {"project_id": "proj-pf"}}),
        );
        assert!(pget.error.is_none());

        // Idempotent create_issue retry produces only one record
        let i1 = server
            .call_tool(
                "claude-code",
                "create_issue",
                &json!({"project_id":"proj-pf","title":"Idempotent task","idempotency_key":"idem-1"}),
            )
            .unwrap();
        let i2 = server
            .call_tool(
                "claude-code",
                "create_issue",
                &json!({"project_id":"proj-pf","title":"Idempotent task","idempotency_key":"idem-1"}),
            )
            .unwrap();
        assert_eq!(i1["id"], i2["id"]);

        // Revoking ReadProjectContext immediately blocks further pages and prompts
        let mut client = server.storage.get_mcp_client("gemini-cli").unwrap();
        client
            .permissions
            .insert(Capability::ReadProjectContext, PermissionLevel::Blocked);
        server.storage.upsert_mcp_client(&client).unwrap();
        assert!(server.dispatch(json!(6), "resources/list", &json!({})).error.is_some());
        assert!(server.dispatch(json!(7), "prompts/list", &json!({})).error.is_some());
        assert!(server.dispatch(json!(8), "prompts/get", &json!({"name":"plan_sprint"})).error.is_some());
    }

    #[test]
    fn audit_c1_c2_c4_c5_h1_security_and_integrity_regressions() {
        // H1: redact_sensitive must redact Bearer token value, PEM private key, and JSON token
        let bearer_redacted = redact_sensitive("Authorization: Bearer eyJhbGciOiJIUzI1NiJ9.secret");
        assert!(!bearer_redacted.contains("eyJhbGciOiJIUzI1NiJ9"));
        let pem_redacted = redact_sensitive("-----BEGIN PRIVATE KEY-----\nMIIEvQIBADANBgkqhkiG");
        assert!(!pem_redacted.contains("MIIEvQIBADANBgkqhkiG"));

        let storage = Storage::open_in_memory().unwrap();
        // C4: upsert_project must NOT trigger ON DELETE CASCADE on local_routes
        storage
            .save_local_route(
                "proj-pf",
                &naxios_storage::LocalRoute {
                    operation: "commit".into(),
                    provider: "ollama".into(),
                    port: 11434,
                    model: "llama3".into(),
                    allow_mcp: true,
                },
            )
            .unwrap();
        let mut proj = storage
            .list_projects(None)
            .unwrap()
            .into_iter()
            .find(|p| p.id == "proj-pf")
            .unwrap();
        proj.description = "Updated description".into();
        storage.upsert_project(&proj).unwrap();
        assert_eq!(storage.local_routes("proj-pf").unwrap().len(), 1);

        let server = McpServer::new(storage, "claude-code");
        // C2: create_project over MCP must reject arbitrary repo_path
        assert!(matches!(
            server.call_tool(
                "claude-code",
                "create_project",
                &json!({"name": "Evil", "repo_path": "C:\\Windows\\System32"})
            ),
            Err(CoreError::PermissionDenied(_))
        ));
        // C2: git_status over MCP must reject unregistered host directories
        assert!(matches!(
            server.call_tool(
                "claude-code",
                "git_status",
                &json!({"repo_path": "C:\\Windows\\System32"})
            ),
            Err(CoreError::PermissionDenied(_))
        ));
        // C5: repeated approval-gated calls deduplicate pending approval rows
        let e1 = server
            .call_tool("claude-code", "git_push", &json!({"branch": "feat/x"}))
            .unwrap_err()
            .to_string();
        let e2 = server
            .call_tool("claude-code", "git_push", &json!({"branch": "feat/x"}))
            .unwrap_err()
            .to_string();
        assert_eq!(e1, e2, "Identical pending approval must be deduplicated");
        // C3: resolve_conflict rejects path traversal outside repository
        assert!(naxios_git::GitService::resolve_conflict(
            Path::new("."),
            "../outside.txt",
            ConflictResolution::Both
        )
        .is_err());
    }
}

pub fn serve_stdio() {
    use std::io::{self, BufRead, Write};
    // Only the real database publishes to GitHub, never a test or custom one.
    let default_storage = std::env::args().len() <= 1
        && std::env::var("NAXIOS_DB_PATH").map_or(true, |p| p.trim().is_empty());
    let mut cli_args = std::env::args().skip(1);
    let storage = match cli_args.next().as_deref() {
        None => {
            if let Ok(db_path) = std::env::var("NAXIOS_DB_PATH") {
                if !db_path.trim().is_empty() {
                    Storage::open(db_path)
                } else {
                    Storage::open_default()
                }
            } else {
                Storage::open_default()
            }
        }
        Some("--in-memory") => Storage::open_in_memory(),
        Some("--db") => {
            let Some(path) = cli_args.next() else {
                eprintln!("Usage: naxios-mcp [--in-memory | --db <path>]");
                std::process::exit(2);
            };
            Storage::open(path)
        }
        Some(_) => {
            eprintln!("Usage: naxios-mcp [--in-memory | --db <path>]");
            std::process::exit(2);
        }
    }.unwrap_or_else(|error| {
        eprintln!("Naxios MCP could not open storage: {error}");
        std::process::exit(1);
    });
    let client_id = std::env::var("NAXIOS_MCP_CLIENT").unwrap_or_else(|_| "claude-code".into());
    let mut server = McpServer::new(storage, client_id);
    if default_storage {
        server = server.with_github_issues(GitHubIssues {
            create: GitService::create_github_issue,
            close: GitService::close_github_issue,
            reopen: GitService::reopen_github_issue,
        });
    }

    let stdin = io::stdin();
    let mut stdout = io::stdout();

    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = server.handle_line(&line) {
            let _ = writeln!(stdout, "{reply}");
            let _ = stdout.flush();
        }
    }
}
