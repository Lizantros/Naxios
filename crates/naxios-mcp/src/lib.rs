mod workflows;
pub mod local_ai;
#[cfg(test)]
mod parity;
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
        if matches!(method,"resources/list"|"resources/read"){
            if let Err(e)=self.enforce_permission(&self.default_client_id,Capability::ReadProjectContext,method,"project resources"){
                return JsonRpcResponse{jsonrpc:"2.0",id,result:None,error:Some(JsonRpcError{code:-32001,message:e.to_string()})};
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
                let c = self.enforce_permission(client_id, capability, name, project_id)?;
                let project = self.storage.list_projects(None)?.into_iter().find(|p|p.id==project_id)
                    .ok_or_else(|| CoreError::NotFound(project_id.into()))?;
                let result = match name {
                    "create_sprint" => {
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
                        json!(sp)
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
                let _ = self
                    .storage
                    .record_audit(name, &id, &c.name, AuditResult::Success);
                Ok(json!(issue))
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
                let out = GitService::push_named_branch(Path::new(repo_path),branch)?;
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
            json!({"name":"create_sprint","description":"Plan an inactive sprint without changing the active one","inputSchema":{"type":"object","required":["project_id","name"],"properties":{"project_id":{"type":"string"},"name":{"type":"string"},"goal":{"type":"string"}}}}),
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
            json!({ "name": "create_issue", "description": "Create a new issue in a project", "inputSchema": { "type": "object", "required": ["title"], "properties": { "sprint_id":{"type":"string"}, "criteria":{"type":"array","items":{"type":"string"}}, "project_id": { "type": "string" }, "title": { "type": "string" }, "description": { "type": "string" }, "priority": { "type": "string" }, "estimate_hours": { "type": "integer" } } } }),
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
}

pub fn serve_stdio() {
    use std::io::{self, BufRead, Write};
    let storage = match std::env::args().nth(1).as_deref() {
        None => Storage::open_default(),
        Some("--in-memory") => Storage::open_in_memory(),
        Some(_) => {
            eprintln!("Usage: naxios-mcp [--in-memory]");
            std::process::exit(2);
        }
    }.unwrap_or_else(|error| {
        eprintln!("Naxios MCP could not open storage: {error}");
        std::process::exit(1);
    });
    let client_id = std::env::var("NAXIOS_MCP_CLIENT").unwrap_or_else(|_| "claude-code".into());
    let server = McpServer::new(storage, client_id);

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
