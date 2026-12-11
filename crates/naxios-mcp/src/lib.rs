use std::path::Path;

use chrono::Local;
use naxios_core::*;
use naxios_git::GitService;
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

pub struct McpServer {
    storage: Storage,
    default_client_id: String,
}

impl McpServer {
    pub fn new(storage: Storage, default_client_id: impl Into<String>) -> Self {
        Self {
            storage,
            default_client_id: default_client_id.into(),
        }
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
        if matches!(method, "resources/list" | "resources/read") {
            if let Err(e) = self.enforce_permission(&self.default_client_id,
                Capability::ReadProjectContext, method, &params.to_string()) {
                return JsonRpcResponse { jsonrpc: "2.0", id, result: None,
                    error: Some(JsonRpcError { code: -32001, message: e.to_string() }) };
            }
        }
        match method {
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
                // Only the process configuration identifies the connected client.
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
                let resources: Vec<Value> = projects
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
                        ]
                    })
                    .collect();
                JsonRpcResponse {
                    jsonrpc: "2.0",
                    id,
                    result: Some(json!({ "resources": resources })),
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
                        { "name": "plan_feature", "description": "Break down a feature description into estimated issues and a sprint plan." },
                        { "name": "review_git_changes", "description": "Inspect local diff and suggest atomic conventional commits." }
                    ]
                })),
                error: None,
            },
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
            let projects = self.storage.list_projects(None).unwrap_or_default();
            if let Some(p) = projects.into_iter().find(|p| p.id == rest) {
                return serde_json::to_string_pretty(&p).unwrap_or_default();
            }
        }
        json!({ "error": format!("Unknown resource URI: {uri}") }).to_string()
    }

    fn enforce_permission(
        &self,
        client_id: &str,
        capability: Capability,
        action: &str,
        target: &str,
    ) -> CoreResult<McpClient> {
        let client = self.storage.get_mcp_client(client_id)?;
        match client.check(capability) {
            Ok(()) => Ok(client),
            Err(CoreError::ApprovalRequired(msg)) => {
                if self.storage.take_approval(client_id, action, target)? {
                    return Ok(client);
                }
                if self.storage.list_approvals()?.iter().any(|r| r.client_id == client_id &&
                    r.action == action && r.target == target && r.status == ApprovalStatus::Pending) {
                    return Err(CoreError::ApprovalRequired(msg));
                }
                self.storage.upsert_approval(&ApprovalRequest {
                    id: uuid::Uuid::new_v4().to_string(),
                    client_id: client.id.clone(),
                    client_name: client.name.clone(),
                    action: action.into(),
                    target: target.into(),
                    reason: msg.clone(),
                    created_at: Local::now().format("%H:%M:%S").to_string(),
                    status: ApprovalStatus::Pending,
                })?;
                let _ = self
                    .storage
                    .record_audit(action, target, &client.name, AuditResult::Pending);
                Err(CoreError::ApprovalRequired(msg))
            }
            Err(CoreError::PermissionDenied(msg)) => {
                let _ = self
                    .storage
                    .record_audit(action, target, &client.name, AuditResult::Denied);
                Err(CoreError::PermissionDenied(msg))
            }
            Err(e) => Err(e),
        }
    }

    pub fn call_tool(&self, client_id: &str, name: &str, args: &Value) -> CoreResult<Value> {
        let request = if matches!(name, "git_push" | "git_commit") {
            let repo = Path::new(args["repo_path"].as_str().unwrap_or("."));
            json!({"arguments":args, "repository":GitService::root(repo).ok(),
                   "branch":GitService::status(repo).ok().map(|s| s.branch),
                   "head":GitService::head_oid(repo).ok()}).to_string()
        } else {
            args.to_string()
        };
        match name {
            "list_workspaces" => {
                let c = self.enforce_permission(
                    client_id,
                    Capability::ReadProjectContext,
                    name,
                    &request,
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
                    &request,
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
                    &request,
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
                    &request,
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
                let c = self.enforce_permission(
                    client_id,
                    Capability::CreateAndUpdateIssues,
                    name,
                    &request,
                )?;
                let slug = proj_name
                    .to_lowercase()
                    .replace(|ch: char| !ch.is_alphanumeric(), "-");
                let key = args
                    .get("key")
                    .and_then(|v| v.as_str())
                    .map(|s| s.trim().to_uppercase())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| {
                        proj_name
                            .chars()
                            .filter(|ch| ch.is_alphabetic())
                            .take(3)
                            .collect::<String>()
                            .to_uppercase()
                    });
                let repo_path = args
                    .get("repo_path")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(String::from);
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

                let proj_id = format!("proj-{}", &uuid::Uuid::new_v4().to_string()[..8]);
                let sprint_id = format!("sp-{}", &uuid::Uuid::new_v4().to_string()[..8]);
                let project = Project {
                    id: proj_id.clone(),
                    workspace_id: "ws-default".into(),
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
            "create_issue" => {
                let project_id = args
                    .get("project_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("proj-pf");
                let title = args
                    .get("title")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'title'".into()))?;
                let c = self.enforce_permission(
                    client_id,
                    Capability::CreateAndUpdateIssues,
                    name,
                    &request,
                )?;
                let prefix = self
                    .storage
                    .list_projects(None)
                    .unwrap_or_default()
                    .into_iter()
                    .find(|p| p.id == project_id)
                    .map(|p| p.key)
                    .unwrap_or_else(|| "NX".into());
                let id = self.storage.next_issue_id(project_id, &prefix)?;
                let default_sprint = self
                    .storage
                    .list_sprints(project_id)
                    .unwrap_or_default()
                    .into_iter()
                    .find(|sp| sp.active)
                    .map(|sp| sp.id);
                let issue = Issue {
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
                    criteria: vec![],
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
                let _ = self
                    .storage
                    .record_audit(name, &id, &c.name, AuditResult::Success);
                Ok(json!(issue))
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
                let c = self.enforce_permission(
                    client_id,
                    Capability::CreateAndUpdateIssues,
                    name,
                    &request,
                )?;
                let updated = self
                    .storage
                    .move_issue(issue_id, IssueStatus::from_str_loose(status_str))?;
                let _ = self
                    .storage
                    .record_audit(name, issue_id, &c.name, AuditResult::Success);
                Ok(json!(updated))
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
                    &request,
                )?;
                let plan = generate_feature_plan(prompt);
                let _ = self
                    .storage
                    .record_audit(name, &plan.epic_name, &c.name, AuditResult::Success);
                Ok(json!(plan))
            }
            "git_status" => {
                let repo_path = args
                    .get("repo_path")
                    .and_then(|v| v.as_str())
                    .unwrap_or(".");
                let c = self.enforce_permission(
                    client_id,
                    Capability::ReadProjectContext,
                    name,
                    &request,
                )?;
                let st = GitService::status(Path::new(repo_path))?;
                let _ = self
                    .storage
                    .record_audit(name, &st.branch, &c.name, AuditResult::Success);
                Ok(json!(st))
            }
            "git_commit" => {
                let repo_path = args
                    .get("repo_path")
                    .and_then(|v| v.as_str())
                    .unwrap_or(".");
                let message = args
                    .get("message")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| CoreError::InvalidInput("Missing 'message'".into()))?;
                let c = self.enforce_permission(
                    client_id,
                    Capability::CommitChanges,
                    name,
                    &request,
                )?;
                let out = GitService::commit(Path::new(repo_path), message)?;
                let _ = self
                    .storage
                    .record_audit(name, message, &c.name, AuditResult::Success);
                Ok(json!({ "output": out }))
            }
            "git_push" => {
                let repo_path = args
                    .get("repo_path")
                    .and_then(|v| v.as_str())
                    .unwrap_or(".");
                let branch = args
                    .get("branch")
                    .and_then(|v| v.as_str())
                    .unwrap_or("HEAD");
                let c = self.enforce_permission(
                    client_id,
                    Capability::PushToRemote,
                    name,
                    &request,
                )?;
                let repo = Path::new(repo_path);
                let current = GitService::status(repo)?.branch;
                if branch != "HEAD" && branch != current {
                    return Err(CoreError::InvalidInput(format!("Expected branch {branch}, currently on {current}")));
                }
                self.check_push(repo)?;
                if GitService::status(repo)?.branch != current {
                    return Err(CoreError::Git("Branch changed during pre-push checks".into()));
                }
                let out = GitService::push(repo)?;
                let _ = self
                    .storage
                    .record_audit(name, &current, &c.name, AuditResult::Success);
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
                let c = self.enforce_permission(
                    client_id,
                    Capability::CreateAndUpdateIssues,
                    name,
                    &request,
                )?;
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
                let c = self.enforce_permission(
                    client_id,
                    Capability::CreateAndUpdateIssues,
                    name,
                    &request,
                )?;
                self.storage.delete_issue(issue_id)?;
                let _ = self
                    .storage
                    .record_audit(name, issue_id, &c.name, AuditResult::Success);
                Ok(json!({ "deleted": issue_id }))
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
                    &request,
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
                let c = self.enforce_permission(
                    client_id,
                    Capability::ManageChecks,
                    name,
                    &request,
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
            "get_audit_log" => {
                let c = self.enforce_permission(
                    client_id,
                    Capability::ReadProjectContext,
                    name,
                    &request,
                )?;
                let entries = self.storage.list_audit_log(50)?;
                let _ = self
                    .storage
                    .record_audit(name, "audit_log", &c.name, AuditResult::Success);
                Ok(json!(entries))
            }
            _ => self.extended_tool(client_id, name, args),
        }
    }

    fn run_check(&self, repo: &Path, mut check: PrePushCheck) -> CoreResult<PrePushCheck> {
        if !GitService::is_git_repo(repo) {
            return Err(CoreError::InvalidInput("Invalid repository".into()));
        }
        let (passed, output) = GitService::run_shell_check(repo, &check.command);
        check.last_status = if passed { CheckStatus::Passed } else { CheckStatus::Failed };
        check.last_output = output;
        self.storage.upsert_check(&check)?;
        Ok(check)
    }

    fn check_push(&self, repo: &Path) -> CoreResult<()> {
        let root = GitService::root(repo)?;
        for project in self.storage.list_projects(None)? {
            let Some(path) = project.repo_path else { continue };
            if GitService::root(Path::new(&path)).ok().as_ref() != Some(&root) { continue; }
            for check in self.storage.list_checks(&project.id)? {
                if check.enabled && check.required_before_push {
                    let result = self.run_check(Path::new(&path), check)?;
                    if result.last_status != CheckStatus::Passed {
                        return Err(CoreError::Git(format!("Push blocked by {}", result.name)));
                    }
                }
            }
        }
        Ok(())
    }

    fn extended_tool(&self, client_id: &str, name: &str, args: &Value) -> CoreResult<Value> {
        let capability = match name {
            "attach_repo" => Capability::ManageRepository,
            "link_issue_branch" => Capability::CreateBranches,
            "run_check" | "update_check" | "delete_check" => Capability::ManageChecks,
            "ship_issue_pr" => {
                let client = self.storage.get_mcp_client(client_id)?;
                let required = [Capability::MergeBranches, Capability::PushToRemote,
                    Capability::CreateAndUpdateIssues];
                // Apply the most restrictive rule to the entire operation.
                required.into_iter().max_by_key(|cap| match client.check(*cap) {
                    Ok(()) => 0,
                    Err(CoreError::ApprovalRequired(_)) => 1,
                    Err(_) => 2,
                }).unwrap()
            }
            "git_diff" | "git_branches" | "git_log" | "git_conflicts" | "git_list_prs" | "git_list_issues" | "list_comments" | "get_issue" | "list_sprints" | "list_activity" => Capability::ReadProjectContext,
            "git_stage" | "git_unstage" | "git_stage_lines" => Capability::CommitChanges,
            "git_fetch" | "git_create_branch" | "git_switch_branch" => Capability::CreateBranches,
            "git_merge_from_base" | "git_resolve_conflict" => Capability::MergeBranches,
            "update_issue" | "add_criterion" | "toggle_criterion" => Capability::CreateAndUpdateIssues,
            "create_sprint" | "activate_sprint" | "assign_issue_sprint" | "delete_sprint" => Capability::PlanSprints,
            "delete_project" => Capability::DeleteProject,
            _ => return Err(CoreError::NotFound(format!("Tool '{name}'"))),
        };
        let target = args.to_string();
        let client = self.enforce_permission(client_id, capability, name, &target)?;
        let find_check = |project: &str, id: &str| -> CoreResult<PrePushCheck> {
            self.storage.list_checks(project)?.into_iter().find(|c| c.id == id)
                .ok_or_else(|| CoreError::NotFound(id.into()))
        };
        let required = |key: &str| args[key].as_str().filter(|s| !s.trim().is_empty())
            .ok_or_else(|| CoreError::InvalidInput(format!("Missing '{key}'")));
        let repo = Path::new(args["repo_path"].as_str().unwrap_or("."));
        let changed_path = || -> CoreResult<&str> {
            let file = required("file_path")?;
            if !GitService::status(repo)?.files.iter().any(|entry| entry.path == file) {
                return Err(CoreError::InvalidInput("Use a changed path from git_status".into()));
            }
            if std::fs::symlink_metadata(repo.join(file)).is_ok_and(|m| m.is_symlink()) {
                return Err(CoreError::InvalidInput("Symbolic links require manual review".into()));
            }
            Ok(file)
        };
        let validate_sprint = |project: &str, sprint: &str| -> CoreResult<()> {
            if !self.storage.list_sprints(project)?.iter().any(|s| s.id == sprint) {
                return Err(CoreError::NotFound(sprint.into()));
            }
            Ok(())
        };
        let result = match name {
            "attach_repo" => {
                let project = required("project_id")?;
                let path = Path::new(required("repo_path")?);
                if !path.is_absolute() || !GitService::is_git_repo(path) {
                    return Err(CoreError::InvalidInput("Expected an absolute repository path".into()));
                }
                if !self.storage.list_projects(None)?.iter().any(|p| p.id == project) {
                    return Err(CoreError::NotFound(project.into()));
                }
                self.storage.attach_repository(project, required("repo_path")?)?;
                json!({"linked": project})
            }
            "run_check" => {
                let project = required("project_id")?;
                let check = find_check(project, required("check_id")?)?;
                let path = self.storage.list_projects(None)?.into_iter().find(|p| p.id == project)
                    .and_then(|p| p.repo_path).ok_or_else(|| CoreError::InvalidInput("No linked repository".into()))?;
                json!(self.run_check(Path::new(&path), check)?)
            }
            "update_check" => {
                let mut check = find_check(required("project_id")?, required("check_id")?)?;
                if let Some(v) = args["enabled"].as_bool() { check.enabled = v; }
                if let Some(v) = args["required_before_push"].as_bool() { check.required_before_push = v; }
                self.storage.upsert_check(&check)?;
                json!(check)
            }
            "delete_check" => {
                let check = find_check(required("project_id")?, required("check_id")?)?;
                self.storage.delete_check(&check.id)?;
                json!({"deleted": check.id})
            }
            "ship_issue_pr" => {
                let issue = self.storage.get_issue(required("issue_id")?)?;
                let project = self.storage.list_projects(None)?.into_iter().find(|p| p.id == issue.project_id)
                    .ok_or_else(|| CoreError::NotFound(issue.project_id.clone()))?;
                let repo = Path::new(project.repo_path.as_deref().ok_or_else(|| CoreError::InvalidInput("No linked repository".into()))?);
                let branch = issue.branch.as_deref().ok_or_else(|| CoreError::InvalidInput("No linked issue branch".into()))?;
                self.check_push(repo)?;
                let body = issue.github_issue_number.map(|n| format!("Closes #{n}")).unwrap_or_default();
                let url = GitService::ship_pr_and_merge(repo, branch, &issue.title, &body, &project.default_branch)?;
                self.storage.move_issue(&issue.id, IssueStatus::Done)?;
                json!({"pr": url})
            }
            "link_issue_branch" => {
                let mut issue = self.storage.get_issue(required("issue_id")?)?;
                issue.branch = Some(required("branch")?.into());
                self.storage.upsert_issue(&issue)?;
                json!(issue)
            }
            "git_diff" => {
                let file = changed_path()?;
                json!(GitService::diff_file(repo, file, args["staged"].as_bool().unwrap_or(false))?)
            }
            "git_stage" => {
                GitService::stage_file(repo, changed_path()?)?;
                json!({"staged": true})
            }
            "git_unstage" => {
                GitService::unstage_file(repo, changed_path()?)?;
                json!({"staged": false})
            }
            "git_stage_lines" => {
                let file = changed_path()?;
                let lines = |key: &str| -> CoreResult<Vec<u32>> {
                    serde_json::from_value(args.get(key).cloned().unwrap_or(json!([])))
                        .map_err(|_| CoreError::InvalidInput(format!("Invalid {key} lines")))
                };
                json!({"count": GitService::stage_selected_lines(repo, file, &lines("added")?, &lines("removed")?)?})
            }
            "git_fetch" => {
                json!(GitService::fetch(repo)?)
            }
            "git_branches" => {
                json!(GitService::list_branches(repo)?)
            }
            "git_create_branch" => {
                json!(GitService::create_branch(repo, required("branch")?)?)
            }
            "git_switch_branch" => {
                json!(GitService::switch_branch(repo, required("branch")?)?)
            }
            "git_log" => {
                json!(GitService::recent_commits(repo, 50)?)
            }
            "git_merge_from_base" => {
                let (conflicts, message) = GitService::merge_from_base(repo, required("base_branch")?)?;
                json!({"conflicts": conflicts, "message": message})
            }
            "git_conflicts" => {
                json!(GitService::list_conflicts(repo))
            }
            "git_resolve_conflict" => {
                let file = changed_path()?;
                if !GitService::list_conflicts(repo).iter().any(|c| c.path == file) {
                    return Err(CoreError::InvalidInput("File is not conflicted".into()));
                }
                let strategy = match required("strategy")? {
                    "ours" => naxios_git::ConflictResolution::Ours,
                    "theirs" => naxios_git::ConflictResolution::Theirs,
                    "both" => naxios_git::ConflictResolution::Both,
                    _ => return Err(CoreError::InvalidInput("Expected ours, theirs or both".into())),
                };
                GitService::resolve_conflict(repo, file, strategy)?;
                json!({"resolved": file})
            }
            "git_list_prs" => {
                json!(GitService::list_pull_requests(repo))
            }
            "git_list_issues" => {
                json!(GitService::list_github_issues(repo)?)
            }
            "list_comments" => {
                json!(self.storage.list_comments(required("issue_id")?)?)
            }
            "get_issue" => {
                json!(self.storage.get_issue(required("issue_id")?)?)
            }
            "update_issue" => {
                let mut issue = self.storage.get_issue(required("issue_id")?)?;
                if args.get("title").is_some() { issue.title = required("title")?.into(); }
                if let Some(v) = args["description"].as_str() { issue.description = v.into(); }
                if let Some(v) = args["assignee"].as_str() { issue.assignee = v.into(); }
                if let Some(v) = args["priority"].as_str() { issue.priority = Priority::from_str_loose(v); }
                if let Some(v) = args.get("estimate_hours") {
                    issue.estimate_hours = serde_json::from_value(v.clone()).map_err(|_| CoreError::InvalidInput("Invalid estimate".into()))?;
                }
                if let Some(v) = args.get("labels") {
                    issue.labels = serde_json::from_value(v.clone()).map_err(|_| CoreError::InvalidInput("Invalid labels".into()))?;
                }
                self.storage.upsert_issue(&issue)?;
                json!(issue)
            }
            "add_criterion" => {
                let mut issue = self.storage.get_issue(required("issue_id")?)?;
                issue.criteria.push(AcceptanceCriterion { id: uuid::Uuid::new_v4().to_string(), text: required("text")?.into(), completed: false });
                self.storage.upsert_issue(&issue)?;
                json!(issue)
            }
            "toggle_criterion" => {
                json!(self.storage.toggle_criterion(required("issue_id")?, required("criterion_id")?)?)
            }
            "list_sprints" => {
                json!(self.storage.list_sprints(required("project_id")?)?)
            }
            "create_sprint" => {
                let project_id = required("project_id")?;
                if !self.storage.list_projects(None)?.iter().any(|p| p.id == project_id) {
                    return Err(CoreError::NotFound(project_id.into()));
                }
                let sprint = Sprint {
                    id: uuid::Uuid::new_v4().to_string(), project_id: project_id.into(),
                    name: required("name")?.into(), active: false,
                    goal: args["goal"].as_str().unwrap_or_default().into(),
                    date_range: args["date_range"].as_str().unwrap_or_default().into(),
                };
                self.storage.upsert_sprint(&sprint)?;
                json!(sprint)
            }
            "activate_sprint" => {
                let project = required("project_id")?;
                let sprint = required("sprint_id")?;
                validate_sprint(project, sprint)?;
                self.storage.set_active_sprint(project, sprint)?;
                json!({"active": sprint})
            }
            "assign_issue_sprint" => {
                let mut issue = self.storage.get_issue(required("issue_id")?)?;
                issue.sprint_id = if args.get("sprint_id").is_some() {
                    let sprint = required("sprint_id")?;
                    validate_sprint(&issue.project_id, sprint)?;
                    Some(sprint.into())
                } else { None };
                self.storage.upsert_issue(&issue)?;
                json!(issue)
            }
            "delete_sprint" => {
                let sprint = required("sprint_id")?;
                validate_sprint(required("project_id")?, sprint)?;
                self.storage.delete_sprint(sprint)?;
                json!({"deleted": sprint})
            }
            "delete_project" => {
                let id = required("project_id")?;
                self.storage.delete_project(id)?;
                json!({"deleted": id})
            }
            "list_activity" => {
                json!(self.storage.list_activity(required("project_id")?, 100)?)
            }
            _ => return Err(CoreError::NotFound(name.into())),
        };
        self.storage.record_audit(name, &target, &client.name, AuditResult::Success)?;
        Ok(result)
    }

    pub fn tool_definitions() -> Vec<Value> {
        vec![
            json!({"name":"attach_repo","description":"Link an existing repository to a project","inputSchema":{"type":"object","required":["project_id","repo_path"],"properties":{"project_id":{"type":"string"},"repo_path":{"type":"string"}}}}),
            json!({"name":"run_check","description":"Run one existing project check","inputSchema":{"type":"object","required":["project_id","check_id"],"properties":{"project_id":{"type":"string"},"check_id":{"type":"string"}}}}),
            json!({"name":"update_check","description":"Change check flags","inputSchema":{"type":"object","required":["project_id","check_id"],"properties":{"project_id":{"type":"string"},"check_id":{"type":"string"},"enabled":{"type":"boolean"},"required_before_push":{"type":"boolean"}}}}),
            json!({"name":"delete_check","description":"Delete a project check","inputSchema":{"type":"object","required":["project_id","check_id"],"properties":{"project_id":{"type":"string"},"check_id":{"type":"string"}}}}),
            json!({"name":"ship_issue_pr","description":"Push an issue branch, create a PR and squash merge it into the project base","inputSchema":{"type":"object","required":["issue_id"],"properties":{"issue_id":{"type":"string"}}}}),
            json!({"name":"link_issue_branch","description":"Associate a local issue with a named branch","inputSchema":{"type":"object","required":["issue_id","branch"],"properties":{"issue_id":{"type":"string"},"branch":{"type":"string"}}}}),
            json!({ "name": "list_workspaces", "description": "List all Naxios workspaces", "inputSchema": { "type": "object", "properties": {} } }),
            json!({ "name": "list_projects", "description": "List all projects in the workspace", "inputSchema": { "type": "object", "properties": {} } }),
            json!({ "name": "create_project", "description": "Create a new project with an initial active sprint and optional local Git repo path", "inputSchema": { "type": "object", "required": ["name"], "properties": { "name": { "type": "string" }, "key": { "type": "string" }, "repo_path": { "type": "string" }, "description": { "type": "string" } } } }),
            json!({ "name": "get_project_context", "description": "Get full project context including sprints, issues, and docs", "inputSchema": { "type": "object", "properties": { "project_id": { "type": "string" } } } }),
            json!({ "name": "list_issues", "description": "List issues for a project", "inputSchema": { "type": "object", "properties": { "project_id": { "type": "string" } } } }),
            json!({ "name": "create_issue", "description": "Create a new issue in a project", "inputSchema": { "type": "object", "required": ["title"], "properties": { "project_id": { "type": "string" }, "title": { "type": "string" }, "description": { "type": "string" }, "priority": { "type": "string" }, "estimate_hours": { "type": "integer" } } } }),
            json!({ "name": "move_issue", "description": "Move an issue to a new Kanban status", "inputSchema": { "type": "object", "required": ["issue_id", "status"], "properties": { "issue_id": { "type": "string" }, "status": { "type": "string" } } } }),
            json!({ "name": "generate_feature_plan", "description": "Generate an epic and estimated issues from a feature description", "inputSchema": { "type": "object", "required": ["prompt"], "properties": { "prompt": { "type": "string" } } } }),
            json!({ "name": "git_status", "description": "Inspect local Git repository status and changed files", "inputSchema": { "type": "object", "properties": { "repo_path": { "type": "string" } } } }),
            json!({ "name": "git_commit", "description": "Create a Git commit in the repository", "inputSchema": { "type": "object", "required": ["message"], "properties": { "repo_path": { "type": "string" }, "message": { "type": "string" } } } }),
            json!({ "name": "git_push", "description": "Push local commits to the remote (subject to approval policy)", "inputSchema": { "type": "object", "properties": { "repo_path": { "type": "string" }, "branch": { "type": "string" } } } }),
            json!({ "name": "add_comment", "description": "Add a comment to an issue", "inputSchema": { "type": "object", "required": ["issue_id", "body"], "properties": { "issue_id": { "type": "string" }, "body": { "type": "string" } } } }),
            json!({ "name": "delete_issue", "description": "Delete an issue and its comments", "inputSchema": { "type": "object", "required": ["issue_id"], "properties": { "issue_id": { "type": "string" } } } }),
            json!({ "name": "list_checks", "description": "List custom pre-push verification checks for a project", "inputSchema": { "type": "object", "properties": { "project_id": { "type": "string" } } } }),
            json!({ "name": "add_check", "description": "Add a custom pre-push verification check (e.g. cargo test, npm run build) to a project", "inputSchema": { "type": "object", "required": ["project_id", "name", "command"], "properties": { "project_id": { "type": "string" }, "name": { "type": "string" }, "command": { "type": "string" }, "required_before_push": { "type": "boolean" } } } }),
            json!({ "name": "get_audit_log", "description": "Read recent MCP audit log entries", "inputSchema": { "type": "object", "properties": {} } }),
            json!({"name":"git_diff","description":"Read a changed file diff","inputSchema":{"type":"object","required":["file_path"],"properties":{"file_path":{"type":"string"},"staged":{"type":"boolean"},"repo_path":{"type":"string"}}}}),
            json!({"name":"git_stage","description":"Stage a changed file","inputSchema":{"type":"object","required":["file_path"],"properties":{"file_path":{"type":"string"},"repo_path":{"type":"string"}}}}),
            json!({"name":"git_unstage","description":"Unstage a file without changing the working copy","inputSchema":{"type":"object","required":["file_path"],"properties":{"file_path":{"type":"string"},"repo_path":{"type":"string"}}}}),
            json!({"name":"git_stage_lines","description":"Stage selected added and removed line numbers","inputSchema":{"type":"object","required":["file_path"],"properties":{"file_path":{"type":"string"},"added":{"type":"array","items":{"type":"integer"}},"removed":{"type":"array","items":{"type":"integer"}},"repo_path":{"type":"string"}}}}),
            json!({"name":"git_fetch","description":"Fetch and prune remotes","inputSchema":{"type":"object","required":[],"properties":{"repo_path":{"type":"string"}}}}),
            json!({"name":"git_branches","description":"List local branches","inputSchema":{"type":"object","required":[],"properties":{"repo_path":{"type":"string"}}}}),
            json!({"name":"git_create_branch","description":"Create and switch to a branch","inputSchema":{"type":"object","required":["branch"],"properties":{"branch":{"type":"string"},"repo_path":{"type":"string"}}}}),
            json!({"name":"git_switch_branch","description":"Switch branches without auto-stashing","inputSchema":{"type":"object","required":["branch"],"properties":{"branch":{"type":"string"},"repo_path":{"type":"string"}}}}),
            json!({"name":"git_log","description":"Read the latest 50 commits","inputSchema":{"type":"object","required":[],"properties":{"repo_path":{"type":"string"}}}}),
            json!({"name":"git_merge_from_base","description":"Fetch and merge a base branch from origin","inputSchema":{"type":"object","required":["base_branch"],"properties":{"base_branch":{"type":"string"},"repo_path":{"type":"string"}}}}),
            json!({"name":"git_conflicts","description":"List unresolved files and conflict blocks","inputSchema":{"type":"object","required":[],"properties":{"repo_path":{"type":"string"}}}}),
            json!({"name":"git_resolve_conflict","description":"Resolve and stage one conflicted file using ours, theirs or both","inputSchema":{"type":"object","required":["file_path","strategy"],"properties":{"file_path":{"type":"string"},"strategy":{"type":"string"},"repo_path":{"type":"string"}}}}),
            json!({"name":"git_list_prs","description":"List pull requests","inputSchema":{"type":"object","required":[],"properties":{"repo_path":{"type":"string"}}}}),
            json!({"name":"git_list_issues","description":"List GitHub issues","inputSchema":{"type":"object","required":[],"properties":{"repo_path":{"type":"string"}}}}),
            json!({"name":"list_comments","description":"List issue comments","inputSchema":{"type":"object","required":["issue_id"],"properties":{"issue_id":{"type":"string"}}}}),
            json!({"name":"get_issue","description":"Read a single issue","inputSchema":{"type":"object","required":["issue_id"],"properties":{"issue_id":{"type":"string"}}}}),
            json!({"name":"update_issue","description":"Update issue content, estimate, assignee or labels","inputSchema":{"type":"object","required":["issue_id"],"properties":{"issue_id":{"type":"string"},"title":{"type":"string"},"description":{"type":"string"},"assignee":{"type":"string"},"estimate_hours":{"type":"integer"},"labels":{"type":"array","items":{"type":"string"}},"priority":{"type":"string"}}}}),
            json!({"name":"add_criterion","description":"Add acceptance criterion","inputSchema":{"type":"object","required":["issue_id","text"],"properties":{"issue_id":{"type":"string"},"text":{"type":"string"}}}}),
            json!({"name":"toggle_criterion","description":"Toggle an acceptance criterion","inputSchema":{"type":"object","required":["issue_id","criterion_id"],"properties":{"issue_id":{"type":"string"},"criterion_id":{"type":"string"}}}}),
            json!({"name":"list_sprints","description":"List project sprints","inputSchema":{"type":"object","required":["project_id"],"properties":{"project_id":{"type":"string"}}}}),
            json!({"name":"create_sprint","description":"Create an inactive sprint","inputSchema":{"type":"object","required":["project_id","name"],"properties":{"project_id":{"type":"string"},"name":{"type":"string"},"goal":{"type":"string"},"date_range":{"type":"string"}}}}),
            json!({"name":"activate_sprint","description":"Activate a project sprint","inputSchema":{"type":"object","required":["project_id","sprint_id"],"properties":{"project_id":{"type":"string"},"sprint_id":{"type":"string"}}}}),
            json!({"name":"assign_issue_sprint","description":"Assign an issue to a sprint, omit sprint_id to unassign","inputSchema":{"type":"object","required":["issue_id"],"properties":{"issue_id":{"type":"string"},"sprint_id":{"type":"string"}}}}),
            json!({"name":"delete_sprint","description":"Delete a sprint and return its issues to backlog","inputSchema":{"type":"object","required":["project_id","sprint_id"],"properties":{"project_id":{"type":"string"},"sprint_id":{"type":"string"}}}}),
            json!({"name":"delete_project","description":"Delete a local project and its records","inputSchema":{"type":"object","required":["project_id"],"properties":{"project_id":{"type":"string"}}}}),
            json!({"name":"list_activity","description":"List recent project activity","inputSchema":{"type":"object","required":["project_id"],"properties":{"project_id":{"type":"string"}}}}),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approval_is_bound_to_one_matching_retry() {
        let server = McpServer::new(Storage::open_in_memory().unwrap(), "claude-code");
        let request = || server.enforce_permission("claude-code", Capability::PushToRemote, "git_push", "a");
        assert!(request().is_err());
        assert!(request().is_err());
        let pending = server.storage.list_approvals().unwrap().into_iter()
            .filter(|r| r.target == "a").collect::<Vec<_>>();
        assert_eq!(pending.len(), 1);
        server.storage.resolve_approval(&pending[0].id, true).unwrap();
        assert!(server.enforce_permission("claude-code", Capability::PushToRemote, "git_push", "b").is_err());
        assert!(request().is_ok());
        assert!(request().is_err());
    }

    #[test]
    fn stdio_client_cannot_override_identity() {
        let server = McpServer::new(Storage::open_in_memory().unwrap(), "gemini-cli");
        let reply = server.dispatch(json!(1), "tools/call", &json!({
            "name":"create_issue", "arguments":{"client_id":"claude-code", "title":"Denied"}
        }));
        assert_eq!(reply.result.unwrap()["isError"], true);
        assert!(server.call_tool("gemini-cli", "git_stage", &json!({})).is_err());
        let names = McpServer::tool_definitions();
        for tool in &names {
            let name = tool["name"].as_str().unwrap();
            assert_eq!(names.iter().filter(|t| t["name"] == name).count(), 1);
        }
    }

    #[test]
    fn mcp_enforces_permissions_and_logs_audit() {
        let storage = Storage::open_in_memory().unwrap();
        let server = McpServer::new(storage, "claude-code");

        // Claude Code is allowed to create issues
        let created = server
            .call_tool("claude-code", "create_issue", &json!({ "title": "Add MCP tests" }))
            .unwrap();
        assert_eq!(created["id"], "PF-029");

        // Claude Code requires approval for git_push
        let push_res = server.call_tool("claude-code", "git_push", &json!({ "branch": "feature/PF-024" }));
        assert!(matches!(push_res, Err(CoreError::ApprovalRequired(_))));

        // Gemini CLI is read-only and blocked from creating issues
        let denied = server.call_tool("gemini-cli", "create_issue", &json!({ "title": "Blocked" }));
        assert!(matches!(denied, Err(CoreError::PermissionDenied(_))));

        // Issue permissions alone cannot install shell commands.
        let mut client = server.storage.get_mcp_client("claude-code").unwrap();
        assert!(client.check(Capability::ManageChecks).is_err());
        client.permissions.insert(Capability::ManageChecks, PermissionLevel::Allowed);
        server.storage.upsert_mcp_client(&client).unwrap();
        let chk = server
            .call_tool(
                "claude-code",
                "add_check",
                &json!({
                    "project_id": "proj-pf",
                    "name": "Cargo Test",
                    "command": "cargo test --workspace",
                    "required_before_push": true
                }),
            )
            .unwrap();
        assert_eq!(chk["name"], "Cargo Test");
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
}
