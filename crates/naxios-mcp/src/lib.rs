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
                let client_id = args
                    .get("client_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or(&self.default_client_id);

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
                let _ = self.storage.upsert_approval(&ApprovalRequest {
                    id: uuid::Uuid::new_v4().to_string(),
                    client_id: client.id.clone(),
                    client_name: client.name.clone(),
                    action: action.into(),
                    target: target.into(),
                    reason: msg.clone(),
                    created_at: Local::now().format("%H:%M:%S").to_string(),
                    status: ApprovalStatus::Pending,
                });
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
                let c = self.enforce_permission(
                    client_id,
                    Capability::CreateAndUpdateIssues,
                    name,
                    proj_name,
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
                    title,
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
                    issue_id,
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
                    "feature_plan",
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
                    repo_path,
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
                    message,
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
                    branch,
                )?;
                let out = GitService::push(Path::new(repo_path))?;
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
                let c = self.enforce_permission(
                    client_id,
                    Capability::CreateAndUpdateIssues,
                    name,
                    issue_id,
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
                    issue_id,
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
                let c = self.enforce_permission(
                    client_id,
                    Capability::CreateAndUpdateIssues,
                    name,
                    check_name,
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
                    "audit_log",
                )?;
                let entries = self.storage.list_audit_log(50)?;
                let _ = self
                    .storage
                    .record_audit(name, "audit_log", &c.name, AuditResult::Success);
                Ok(json!(entries))
            }
            _ => Err(CoreError::NotFound(format!("Tool '{name}'"))),
        }
    }

    pub fn tool_definitions() -> Vec<Value> {
        vec![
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
        ]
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

        // Claude Code requires approval for git_push
        let push_res = server.call_tool("claude-code", "git_push", &json!({ "branch": "feature/PF-024" }));
        assert!(matches!(push_res, Err(CoreError::ApprovalRequired(_))));

        // Gemini CLI is read-only and blocked from creating issues
        let denied = server.call_tool("gemini-cli", "create_issue", &json!({ "title": "Blocked" }));
        assert!(matches!(denied, Err(CoreError::PermissionDenied(_))));

        // Claude Code can add and list custom pre-push verification checks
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
