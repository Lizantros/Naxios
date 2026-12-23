use super::*;

fn definitions() -> Vec<(&'static str, Capability, Value)> {
    use Capability::*;
    let mut tools = Vec::new();
    let mut define = |name: &'static str, cap: Capability, description: &str, fields: Value| {
        let mut props = fields;
        props["project_id"] = json!({"type":"string"});
        let required: Vec<_> = props.as_object().unwrap().keys().cloned().collect();
        props["approval_id"] = json!({"type":"string"});
        tools.push((name,cap,json!({"name":name,"description":format!("{} Requires {}.",description,cap.label()),"inputSchema":{"type":"object","properties":props,"required":required,"additionalProperties":false}})));
    };
    define(
        "list_comments",
        ReadProjectContext,
        "Read comments on one project issue",
        json!({"issue_id":{"type":"string"}}),
    );
    define(
        "assign_issue_sprint",
        CreateAndUpdateIssues,
        "Assign a local issue to a project sprint, or null for backlog",
        json!({"issue_id":{"type":"string"},"sprint_id":{"type":["string","null"]}}),
    );
    define(
        "set_issue_label",
        CreateAndUpdateIssues,
        "Add or remove a local label by desired state",
        json!({"issue_id":{"type":"string"},"label":{"type":"string"},"present":{"type":"boolean"}}),
    );
    define(
        "add_criterion",
        CreateAndUpdateIssues,
        "Append a local acceptance criterion once",
        json!({"issue_id":{"type":"string"},"text":{"type":"string"}}),
    );
    define(
        "edit_criterion",
        CreateAndUpdateIssues,
        "Reword one local acceptance criterion, keeping its ID, position and completion state",
        json!({"issue_id":{"type":"string"},"criterion_id":{"type":"string"},"text":{"type":"string"}}),
    );
    define(
        "git_apply_preview",
        MergeBranches,
        "Apply an exact simulate review to the current clean branch. For conflicts supply review containing preview (simulate result), choices and plan (conflict_plan result)",
        json!({"review":{"type":"object"}}),
    );
    define(
        "git_restore_index",
        CommitChanges,
        "Restore the entire index from an exact index_preview review",
        json!({"review":{"type":"object"}}),
    );
    define(
        "git_capture_reviewed",
        CommitChanges,
        "Capture tracked files and reviewed additions from capture_preview",
        json!({"review":{"type":"object"}}),
    );
    define(
        "git_pin",
        CommitChanges,
        "Pin or unpin an active checkpoint",
        json!({"checkpoint":{"type":"string"},"pinned":{"type":"boolean"}}),
    );
    define(
        "git_archive",
        CommitChanges,
        "Move selected old checkpoints to the reversible archive",
        json!({"ids":{"type":"array","items":{"type":"string"}},"days":{"type":"integer","minimum":1}}),
    );
    define(
        "git_unarchive",
        CommitChanges,
        "Return an archived checkpoint to the active catalog",
        json!({"checkpoint":{"type":"string"}}),
    );
    define(
        "git_file_review",
        ReadProjectContext,
        "Review the exact current version of a changed path",
        json!({"path":{"type":"string"}}),
    );
    define(
        "git_set_staged",
        CommitChanges,
        "Stage or unstage exactly one git_file_review result",
        json!({"review":{"type":"object"},"staged":{"type":"boolean"}}),
    );
    define(
        "git_select_branch",
        CreateBranches,
        "Switch to or create a local branch from a clean checkout with the expected HEAD SHA",
        json!({"branch":{"type":"string"},"head":{"type":"string"},"create":{"type":"boolean"}}),
    );
    define(
        "git_plan_groups",
        ReadProjectContext,
        "List changed blocks. Enable include_new only after reviewing untracked paths for secrets.",
        json!({"include_new":{"type":"boolean"}}),
    );
    define(
        "git_sequence_preview",
        ReadProjectContext,
        "Preview ordered commits from the plan version and disjoint block IDs without staging",
        json!({"version":{"type":"string"},"drafts":{"type":"array","items":{"type":"object","properties":{"ids":{"type":"array","items":{"type":"integer"}},"message":{"type":"string"}},"required":["ids","message"]}}}),
    );
    define(
        "git_commit_sequence",
        CommitChanges,
        "Commit exactly the reviewed local sequence. Stops at the first failure. Never pushes.",
        json!({"review":{"type":"object"}}),
    );
    define(
        "git_resume_sequence",
        CommitChanges,
        "Resume a previously interrupted reviewed commit sequence after verifying repository state",
        json!({"review":{"type":"object"}}),
    );
    define(
        "git_draft_preview",
        ReadProjectContext,
        "Preview one isolated branch, path and patch from a change plan",
        json!({"version":{"type":"string"},"draft":{"type":"object","required":["label","message","ids"],"properties":{"label":{"type":"string"},"message":{"type":"string"},"ids":{"type":"array","items":{"type":"integer"}}}}}),
    );
    define(
        "git_prepare_draft",
        CreateBranches,
        "Create the reviewed worktree and stage the approved draft without committing",
        json!({"review":{"type":"object"}}),
    );
    define(
        "git_provision_worktree",
        CreateBranches,
        "Create the exact reviewed worktree from git_inspect worktree_preview",
        json!({"review":{"type":"object"}}),
    );
    define(
        "git_retire_worktree",
        CreateBranches,
        "Safely retire a clean, unlocked, integrated worktree without touching the primary checkout",
        json!({"review":{"type":"object"}}),
    );
    tools
}

impl McpServer {
    pub(super) fn extra_definitions() -> Vec<Value> {
        definitions().into_iter().map(|(_, _, v)| v).collect()
    }
    pub(super) fn extra_call(&self, client: &str, name: &str, args: &Value) -> CoreResult<Value> {
        let (_, cap, tool) = definitions()
            .into_iter()
            .find(|(n, _, _)| *n == name)
            .ok_or_else(|| CoreError::NotFound(format!("Tool '{name}'")))?;
        let bad = || CoreError::InvalidInput("Missing or invalid tool arguments".into());
        let fields = tool["inputSchema"]["properties"].as_object().unwrap();
        let arg_map = args.as_object().ok_or_else(bad)?;
        let required_fields = tool["inputSchema"]["required"].as_array().unwrap();
        if arg_map.keys().any(|k| !fields.contains_key(k))
            || required_fields
                .iter()
                .filter_map(|v| v.as_str())
                .any(|k| args.get(k).is_none())
        {
            return Err(bad());
        }
        let required = |k: &str| {
            args[k]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(bad)
        };
        let project = required("project_id")?;
        let c = self.enforce_permission_bound(client, cap, name, project, Some(project), args, None)?;
        let linked = self
            .storage
            .list_projects(None)?
            .into_iter()
            .find(|p| p.id == project)
            .ok_or_else(|| CoreError::NotFound(project.into()))?;
        let result = if name.starts_with("git_") {
            let path = Path::new(
                linked
                    .repo_path
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .ok_or_else(bad)?,
            );
            let review = &args["review"];
            if name == "git_provision_worktree" {
                json!(GitService::provision_worktree(path, review)?)
            } else if name == "git_retire_worktree" {
                json!(GitService::retire_worktree(path, review)?)
            } else if name == "git_draft_preview" {
                GitService::draft_checkout_preview(path, required("version")?, &args["draft"])?
            } else if name == "git_prepare_draft" {
                GitService::prepare_draft(path, review)?
            } else if name == "git_plan_groups" {
                GitService::group_plan(path, args["include_new"].as_bool().ok_or_else(bad)?)?
            } else if name == "git_sequence_preview" {
                GitService::sequence_preview(path, required("version")?, &args["drafts"])?
            } else if name == "git_commit_sequence" {
                GitService::commit_sequence(path, review)?
            } else if name == "git_resume_sequence" {
                GitService::resume_sequence(path, review)?
            } else if name == "git_file_review" {
                GitService::file_review(path, args["path"].as_str().ok_or_else(bad)?)?
            } else {
                json!(match name {
                    "git_set_staged" => GitService::stage_reviewed_file(
                        path,
                        review,
                        args["staged"].as_bool().ok_or_else(bad)?
                    )?,
                    "git_select_branch" => GitService::reviewed_branch(
                        path,
                        required("branch")?,
                        required("head")?,
                        args["create"].as_bool().ok_or_else(bad)?
                    )?,
                    "git_apply_preview" if review.get("choices").is_some() => GitService::merge_reviewed(path,review)?,
                    "git_apply_preview" => GitService::apply_preview(path, review)?,
                    "git_restore_index" => GitService::restore_index(path, review)?,
                    "git_capture_reviewed" =>
                        GitService::capture_reviewed(path, "MCP reviewed", Some(review))?,
                    "git_pin" => GitService::set_pin(
                        path,
                        required("checkpoint")?,
                        args["pinned"].as_bool().ok_or_else(bad)?
                    )?,
                    "git_archive" => {
                        let ids: Vec<String> =
                            serde_json::from_value(args["ids"].clone()).map_err(|_| bad())?;
                        GitService::archive_points(
                            path,
                            &ids,
                            args["days"].as_u64().ok_or_else(bad)?,
                        )?
                    }
                    "git_unarchive" => GitService::unarchive_point(path, required("checkpoint")?)?,
                    _ => return Err(bad()),
                })
            }
        } else {
            let mut issue = self.storage.get_issue(required("issue_id")?)?;
            if issue.project_id != project {
                return Err(CoreError::InvalidInput("Wrong project".into()));
            }
            if name == "list_comments" {
                json!(self.storage.list_comments(&issue.id)?)
            } else {
                let original = issue.clone();
                match name {
                    "assign_issue_sprint" => {
                        issue.sprint_id = if args["sprint_id"].is_null() {
                            None
                        } else {
                            let id = required("sprint_id")?;
                            if !self
                                .storage
                                .list_sprints(project)?
                                .iter()
                                .any(|s| s.id == id)
                            {
                                return Err(bad());
                            }
                            Some(id.to_owned())
                        }
                    }
                    "set_issue_label" => {
                        let label = required("label")?;
                        let present = args["present"].as_bool().ok_or_else(bad)?;
                        if !present {
                            issue.labels.retain(|s| !s.eq_ignore_ascii_case(label))
                        } else if !issue.labels.iter().any(|s| s.eq_ignore_ascii_case(label)) {
                            issue.labels.push(label.into())
                        }
                    }
                    "add_criterion" => {
                        let text = required("text")?;
                        if !issue.criteria.iter().any(|item| item.text.trim() == text) {
                            issue.criteria.push(AcceptanceCriterion {
                                id: uuid::Uuid::new_v4().to_string(),
                                text: text.into(),
                                completed: false,
                            })
                        }
                    }
                    "edit_criterion" => {
                        let id = required("criterion_id")?;
                        let text = required("text")?;
                        issue
                            .criteria
                            .iter_mut()
                            .find(|item| item.id == id)
                            .ok_or_else(|| CoreError::NotFound(id.into()))?
                            .text = text.into();
                    }
                    _ => return Err(bad()),
                }
                if original != issue {
                    self.storage.upsert_issue(&issue)?
                }
                json!(issue)
            }
        };
        self.storage
            .record_audit(name, project, &c.name, AuditResult::Success)?;
        Ok(result)
    }
}
