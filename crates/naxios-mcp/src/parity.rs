use super::*;
use std::collections::BTreeSet;

fn extract_tauri_commands(source: &str) -> BTreeSet<String> {
    source
        .split_once("generate_handler![")
        .unwrap()
        .1
        .split_once(']')
        .unwrap()
        .0
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect()
}

fn extract_git_workspace_subactions(source: &str) -> BTreeSet<String> {
    let body = source
        .split_once("match action.as_str() {")
        .expect("git_workspace match block missing")
        .1
        .split_once("_ => GitService::inspect")
        .expect("git_workspace fallback arm missing")
        .0;
    let mut actions = BTreeSet::new();
    for line in body.lines() {
        let trimmed = line.trim();
        if let Some((lhs, _)) = trimmed.split_once("=>") {
            for part in lhs.split('|') {
                let p = part.trim();
                if p.starts_with('"') && p.ends_with('"') && p.len() > 2 {
                    actions.insert(p[1..p.len() - 1].to_string());
                }
            }
        }
    }
    actions
}

fn extract_action_comparisons(source: &str) -> BTreeSet<String> {
    let mut actions = BTreeSet::new();
    let mut rest = source;
    while let Some(idx) = rest.find("action") {
        rest = &rest[idx + 6..];
        let trimmed = rest.trim_start();
        if let Some(after_eq) = trimmed.strip_prefix("==") {
            let after_ws = after_eq.trim_start();
            if let Some(after_q) = after_ws.strip_prefix('"') {
                if let Some(end) = after_q.find('"') {
                    let name = &after_q[..end];
                    if !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c == '_') {
                        actions.insert(name.to_string());
                    }
                }
            }
        }
    }
    actions
}

fn verify_desktop_commands(source: &str) -> Result<(), String> {
    let commands = extract_tauri_commands(source);
    let definitions = McpServer::tool_definitions();
    let mut names = BTreeSet::new();
    for tool in &definitions {
        let name = tool["name"].as_str().ok_or("Tool missing name")?;
        if !names.insert(name) {
            return Err(format!("Duplicate tool {name}"));
        }
        let desc = tool["description"].as_str().unwrap_or("").trim();
        if desc.is_empty() {
            return Err(format!("Tool {name} missing description"));
        }
        let schema = &tool["inputSchema"];
        if schema["type"] != "object" {
            return Err(format!("Tool {name} schema type must be object"));
        }
        if let Some(keys) = schema["required"].as_array() {
            for key in keys {
                let k = key.as_str().ok_or("Non-string required key")?;
                if schema["properties"].get(k).is_none() {
                    return Err(format!("Tool {name} required key {k} missing from properties"));
                }
            }
        }
    }
    let mut covered = BTreeSet::new();
    for name in [
        "create_project",
        "delete_project",
        "create_issue",
        "update_issue",
        "move_issue",
        "delete_issue",
        "assign_issue_sprint",
        "add_criterion",
        "list_comments",
        "add_comment",
        "create_sprint",
        "activate_sprint",
        "delete_sprint",
        "git_fetch",
        "git_push",
        "merge_from_main",
        "resolve_conflict",
        "move_file_to_issue_branch",
        "ship_issue_pr",
        "sync_github_issues",
        "add_check",
        "toggle_check",
        "delete_check",
        "run_check",
        "storage_diagnose",
        "sprint_capacity",
    ] {
        if !names.contains(name) {
            return Err(format!("Mapped MCP tool missing: {name}"));
        }
        covered.insert(name.to_string());
    }
    for (desktop, tool) in [
        ("toggle_criterion", "set_criterion"),
        ("add_label", "set_issue_label"),
        ("remove_label", "set_issue_label"),
        ("commit_changes", "git_commit"),
        ("stage_code_blocks", "git_stage_group"),
        ("get_state", "get_project_context"),
        ("planning_updates", "list_issues"),
        ("git_workspace", "git_inspect"),
        ("stage_file", "git_set_staged"),
        ("unstage_file", "git_set_staged"),
        ("switch_branch", "git_select_branch"),
        ("create_branch", "git_select_branch"),
        ("refresh_pull_requests", "list_pull_requests"),
        ("move_blocks_to_issue_branch", "git_prepare_draft"),
        ("task_action", "set_agent_budget"),
        ("storage_export_redacted", "storage_diagnose"),
    ] {
        if !names.contains(tool) {
            return Err(format!("Mapped MCP tool missing: {tool}"));
        }
        covered.insert(desktop.to_string());
    }
    // Documented human/desktop-only exceptions (no client may self-approve, self-elevate, or attach arbitrary paths):
    for (cmd, _rationale) in [
        ("select_project", "Desktop UI active view selection"),
        ("select_diff_file", "Desktop UI diff viewer selection"),
        ("publish_local_issues", "Human-confirmed bulk publication of local issues to GitHub"),
        ("attach_repo", "Human-only local filesystem repository attachment"),
        ("cycle_permission", "Human-only MCP client permission control"),
        ("resolve_approval", "Human-only approval decision gate"),
        ("mcp_registration", "Human-only client registration and config writer"),
        ("reconcile_sprints", "Human-triggered local sprint state reconciliation"),
        ("storage_backup", "Human-only local filesystem SQLite backup writer"),
        ("compute_roadmap_schedule", "Stateless desktop roadmap critical-path preview"),
        ("scan_pre_commit_secrets", "Stateless desktop pre-commit secret scanner preview"),
        ("validate_review_gate", "Human-only independent review approval gate"),
        ("recommend_release_version", "Stateless SemVer recommendation preview (mirrors git_inspect release_preview)"),
        ("merge_changelog_notes", "Stateless local changelog draft merger"),
    ] {
        covered.insert(cmd.to_string());
    }
    // All desktop Tauri commands are now mapped to MCP tools or documented human-only exceptions (0 open gaps!).
    let uncovered: Vec<_> = commands.difference(&covered).cloned().collect();
    let stale: Vec<_> = covered.difference(&commands).cloned().collect();
    if !uncovered.is_empty() || !stale.is_empty() {
        return Err(format!(
            "Command parity mismatch: uncovered={uncovered:?}, stale={stale:?}"
        ));
    }
    Ok(())
}

fn verify_desktop_subactions(main_src: &str, focus_src: &str, tasks_src: &str) -> Result<(), String> {
    let definitions = McpServer::tool_definitions();
    let tool_names: BTreeSet<&str> = definitions
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();

    // 1. git_workspace sub-actions
    let git_subactions = extract_git_workspace_subactions(main_src);
    let mut covered_git = BTreeSet::new();
    for (sub, tool) in [
        ("groups", "git_plan_groups"),
        ("draft_preview", "git_draft_preview"),
        ("prepare_draft", "git_prepare_draft"),
        ("sequence_preview", "git_sequence_preview"),
        ("commit_sequence", "git_commit_sequence"),
        ("resume_sequence", "git_resume_sequence"),
        ("restore_reviewed", "git_restore_reviewed"),
        ("abort_reviewed", "git_abort_merge"),
        ("move_local_branch", "git_move_branch"),
        ("apply_revert", "git_revert"),
        ("stage_group", "git_stage_group"),
        ("restore_hunk", "git_restore_hunk"),
        ("restore_index", "git_restore_index"),
        ("merge_reviewed", "git_apply_preview"),
        ("apply_preview", "git_apply_preview"),
        ("checkpoint", "git_capture_reviewed"),
        ("pin", "git_pin"),
        ("unpin", "git_pin"),
        ("archive", "git_archive"),
        ("unarchive", "git_unarchive"),
        ("recover", "git_recover"),
        ("provision_worktree", "git_provision_worktree"),
        ("retire_worktree", "git_retire_worktree"),
        ("isolate", "git_worktree"),
    ] {
        if !tool_names.contains(tool) {
            return Err(format!("Missing MCP tool {tool} for git_workspace::{sub}"));
        }
        covered_git.insert(sub.to_string());
    }
    // Documented desktop-only OS shell openers
    for desktop_only in ["open_worktree", "edit_worktree"] {
        covered_git.insert(desktop_only.to_string());
    }
    // All git_workspace sub-actions are mapped to MCP tools or documented desktop-only OS openers (0 open gaps!).
    let uncovered_git: Vec<_> = git_subactions.difference(&covered_git).cloned().collect();
    let stale_git: Vec<_> = covered_git.difference(&git_subactions).cloned().collect();
    if !uncovered_git.is_empty() || !stale_git.is_empty() {
        return Err(format!(
            "git_workspace sub-action parity mismatch: uncovered={uncovered_git:?}, stale={stale_git:?}"
        ));
    }

    // 2. task_action sub-actions (focus.rs + tasks.rs + main.rs local_*)
    let mut task_subactions = BTreeSet::new();
    task_subactions.extend(extract_action_comparisons(focus_src));
    task_subactions.extend(extract_action_comparisons(tasks_src));
    for main_local in ["local_models", "local_run"] {
        if main_src.contains(&format!("\"{main_local}\"")) {
            task_subactions.insert(main_local.to_string());
        }
    }
    let mut covered_tasks = BTreeSet::new();
    for (sub, tool) in [
        ("issue_times", "get_issue_activity"),
        ("budget", "get_agent_budget"),
        ("set_budget", "set_agent_budget"),
        ("history", "list_agent_runs"),
        ("local_run", "run_local_model"),
    ] {
        if !tool_names.contains(tool) {
            return Err(format!("Missing MCP tool {tool} for task_action::{sub}"));
        }
        covered_tasks.insert(sub.to_string());
    }
    // Documented desktop-only interactive Focus/Agent supervisor sub-actions
    for explicit in [
        "focus_poll",
        "focus_stop",
        "focus_review",
        "focus_merge",
        "providers",
        "plan",
        "read_link",
        "apply_edit",
        "poll",
        "stop",
        "local_models",
    ] {
        covered_tasks.insert(explicit.to_string());
    }
    let uncovered_tasks: Vec<_> = task_subactions.difference(&covered_tasks).cloned().collect();
    if !uncovered_tasks.is_empty() {
        return Err(format!(
            "task_action sub-action parity mismatch: uncovered={uncovered_tasks:?}"
        ));
    }
    Ok(())
}

// Keep uncovered commands and sub-actions explicit so a new desktop action cannot silently
// disappear from the MCP backlog. A mapping is not an integration test.
#[test]
fn desktop_commands_are_accounted_for() {
    let main_src = include_str!("../../naxios-desktop/src/main.rs");
    let focus_src = include_str!("../../naxios-desktop/src/focus.rs");
    let tasks_src = include_str!("../../naxios-desktop/src/tasks.rs");
    verify_desktop_commands(main_src).unwrap();
    verify_desktop_subactions(main_src, focus_src, tasks_src).unwrap();
}

#[test]
fn uncovered_command_and_subaction_fail_parity_check() {
    let main_src = include_str!("../../naxios-desktop/src/main.rs");
    let focus_src = include_str!("../../naxios-desktop/src/focus.rs");
    let tasks_src = include_str!("../../naxios-desktop/src/tasks.rs");

    // Inject a synthetic uncovered Tauri command
    let with_fake_cmd = main_src.replacen(
        "resolve_approval,",
        "resolve_approval,\n            fake_uncovered_desktop_cmd,",
        1,
    );
    let cmd_err = verify_desktop_commands(&with_fake_cmd).unwrap_err();
    assert!(
        cmd_err.contains("fake_uncovered_desktop_cmd"),
        "Expected uncovered command error, got: {cmd_err}"
    );

    // Inject a synthetic uncovered git_workspace sub-action
    let with_fake_sub = main_src.replacen(
        "\"isolate\" =>",
        "\"fake_uncovered_subaction\" => Ok(serde_json::Value::Null),\n            \"isolate\" =>",
        1,
    );
    let sub_err = verify_desktop_subactions(&with_fake_sub, focus_src, tasks_src).unwrap_err();
    assert!(
        sub_err.contains("fake_uncovered_subaction"),
        "Expected uncovered sub-action error, got: {sub_err}"
    );

    // Inject a synthetic uncovered task_action sub-action
    let with_fake_task = format!("{tasks_src}\nfn _t(action: &str) {{ if action == \"fake_task_sub\" {{}} }}");
    let task_err = verify_desktop_subactions(main_src, focus_src, &with_fake_task).unwrap_err();
    assert!(
        task_err.contains("fake_task_sub"),
        "Expected uncovered task sub-action error, got: {task_err}"
    );
}

#[test]
fn inspect_historical_files_and_release_over_mcp() {
    let storage = Storage::open_in_memory().unwrap();
    let repo = std::env::current_exe().unwrap().parent().unwrap().join(uuid::Uuid::new_v4().to_string());
    std::fs::create_dir(&repo).unwrap();
    let git = |args: &[&str]| {
        let result = std::process::Command::new("git").current_dir(&repo)
            .args(["-c","user.name=Fixture","-c","user.email=test@example.invalid","-c","commit.gpgsign=false"])
            .args(args).output().unwrap();
        assert!(result.status.success(),"{:?}",result.stderr);
    };
    git(&["init","-b","main"]);
    git(&["commit","--allow-empty","-m","base"]);
    git(&["tag","v1.0.0"]);
    std::fs::write(repo.join("sample.rs"),"fn hello() {}\n").unwrap();
    git(&["add","sample.rs"]);
    git(&["commit","-m","feat: greeting"]);
    storage.attach_repository("proj-pf",repo.to_str().unwrap()).unwrap();
    let server=McpServer::new(storage,"claude-code");
    let inspect=|action:&str,a:&str,b:&str|{
        server.call_tool("claude-code","git_inspect",&json!({"project_id":"proj-pf","action":action,"a":a,"b":b})).unwrap()
    };
    let point=server.call_tool("claude-code","git_checkpoint",&json!({"project_id":"proj-pf"})).unwrap();
    for pin in [true,false] {
        server.call_tool("claude-code","git_pin",&json!({"project_id":"proj-pf","checkpoint":point,"pinned":pin})).unwrap();
        assert_eq!(inspect("catalog","","")[0]["pinned"],pin);
    }
    let index=inspect("index_preview",point.as_str().unwrap(),"");
    let file=repo.join("sample.rs");
    std::fs::write(&file,"staged").unwrap();
    git(&["add","sample.rs"]);
    let restore=|review:Value|server.call_tool("claude-code","git_restore_index",&json!({"project_id":"proj-pf","review":review}));
    assert!(restore(index).is_err());
    restore(inspect("index_preview",point.as_str().unwrap(),"")).unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(),"staged");
    git(&["restore","sample.rs"]);
    let tree=inspect("revision_tree","HEAD","");
    assert_eq!(tree["files"],json!(["sample.rs"]));
    assert_eq!(inspect("revision_file","HEAD","sample.rs")["text"],"fn hello() {}\n");
    let args=json!({"revision":"HEAD","before":"sample.rs","after":"sample.rs"});
    assert_eq!(inspect("revision_compare","HEAD",&args.to_string())["patch"],"");
    let symbol=json!({"path":"sample.rs","symbol":"hello"});
    assert!(inspect("symbol_history","HEAD",&symbol.to_string())["log"].as_str().unwrap().contains("greeting"));
    assert_eq!(inspect("release_preview","v1.0.0","HEAD")["suggested"],"v1.1.0");
    let file=repo.join("sample.rs");
    std::fs::write(&file,"fn hello() { changed(); }\n").unwrap();
    let review=inspect("restore_preview",&json!({"revision":"HEAD","path":"sample.rs","symbol":"hello"}).to_string(),"");
    let apply=|r:Value|server.call_tool("claude-code","git_restore_reviewed",&json!({"project_id":"proj-pf","review":r})).unwrap();
    let result=apply(review);
    assert_eq!(std::fs::read_to_string(&file).unwrap(),"fn hello() {}\n");
    apply(inspect("restore_preview",&json!({"undo":result["checkpoint"],"path":"sample.rs"}).to_string(),""));
    assert_eq!(std::fs::read_to_string(&file).unwrap(),"fn hello() { changed(); }\n");
    std::fs::remove_dir_all(repo).unwrap();
}

#[test]
fn retry_safe_issue_edits_and_scope() {
    let server = McpServer::new(Storage::open_in_memory().unwrap(), "claude-code");
    let call = |name, args: Value| server.call_tool("claude-code", name, &args);
    let issue = call("create_issue", json!({"title":"Test scope"})).unwrap();
    let id = &issue["id"];
    for _ in 0..2 {
        let r = call(
            "set_issue_label",
            json!({"issue_id":id,"project_id":"proj-pf","label":"review","present":true}),
        )
        .unwrap();
        assert_eq!(r["labels"], json!(["review"]));
        let r = call(
            "add_criterion",
            json!({"issue_id":id,"project_id":"proj-pf","text":"test once"}),
        )
        .unwrap();
        assert_eq!(r["criteria"].as_array().unwrap().len(), 1);
    }
    let before = server.storage.get_issue(id.as_str().unwrap()).unwrap().criteria.remove(0);
    call(
        "set_criterion",
        json!({"issue_id":id,"project_id":"proj-pf","criterion_id":before.id,"completed":true}),
    )
    .unwrap();
    let edit = |criterion: &str, text: &str| {
        call(
            "edit_criterion",
            json!({"issue_id":id,"project_id":"proj-pf","criterion_id":criterion,"text":text}),
        )
    };
    let r = edit(&before.id, " reworded ").unwrap();
    assert_eq!(
        r["criteria"],
        json!([{"id":before.id,"text":"reworded","completed":true}])
    );
    assert!(edit("missing", "text").is_err());
    assert!(edit(&before.id, " ").is_err());
    assert!(call("list_comments", json!({"issue_id":id,"project_id":"wrong"})).is_err());
    assert!(call(
        "assign_issue_sprint",
        json!({"issue_id":id,"project_id":"proj-pf","sprint_id":"wrong"})
    )
    .is_err());
    let r = call(
        "assign_issue_sprint",
        json!({"issue_id":id,"project_id":"proj-pf","sprint_id":null}),
    )
    .unwrap();
    assert!(r["sprint_id"].is_null());
    assert_eq!(
        call(
            "list_comments",
            json!({"issue_id":id,"project_id":"proj-pf"})
        )
        .unwrap(),
        json!([])
    );
}

#[test]
fn malformed_input_does_not_break_next_call() {
    let server = McpServer::new(Storage::open_in_memory().unwrap(), "missing-client");
    let response =
        |s: &str| serde_json::from_str::<Value>(&server.handle_line(s).unwrap()).unwrap();
    assert_eq!(response("{")["error"]["code"], -32700);
    assert_eq!(
        response(r#"{"jsonrpc":"2.0","id":2,"method":"ping"}"#)["result"],
        json!({})
    );
    for method in ["resources/read", "resources/list"] {
        assert!(server
            .dispatch(json!(3), method, &json!({}))
            .error
            .is_some());
    }
}

#[test]
fn lot1_planning_docs_and_checks_parity_over_mcp() {
    let storage = Storage::open_in_memory().unwrap();
    let repo = std::env::temp_dir().join(format!("nx-lot1-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&repo).unwrap();
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git")
            .current_dir(&repo)
            .args(["-c", "user.name=Fixture", "-c", "user.email=test@example.invalid", "-c", "commit.gpgsign=false"])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{:?}", out.stderr);
    };
    git(&["init", "-b", "main"]);
    git(&["commit", "--allow-empty", "-m", "init"]);
    storage.attach_repository("proj-pf", repo.to_str().unwrap()).unwrap();

    let server = McpServer::new(storage, "claude-code");
    let call = |name, args: Value| server.call_tool("claude-code", name, &args);

    // 1. update_issue + cross-project guard
    let updated = call(
        "update_issue",
        json!({"project_id":"proj-pf","issue_id":"PF-024","title":"Updated via MCP","estimate_hours":5}),
    )
    .unwrap();
    assert_eq!(updated["title"], "Updated via MCP");
    assert_eq!(updated["estimate_hours"], 5);
    assert!(call(
        "update_issue",
        json!({"project_id":"wrong-proj","issue_id":"PF-024","title":"Nope"})
    )
    .is_err());

    // 2. activate_sprint + delete_sprint
    let sp2 = call("create_sprint", json!({"project_id":"proj-pf","name":"Sprint Lot1"})).unwrap();
    let sp2_id = sp2["id"].as_str().unwrap().to_string();
    let act = call("activate_sprint", json!({"project_id":"proj-pf","sprint_id":sp2_id})).unwrap();
    assert_eq!(act["active_sprint_id"], sp2_id);
    let del = call("delete_sprint", json!({"project_id":"proj-pf","sprint_id":sp2_id})).unwrap();
    assert_eq!(del["deleted"], sp2_id);

    // 3. list_documents + upsert_document
    let doc = call(
        "upsert_document",
        json!({"project_id":"proj-pf","title":"Lot 1 Spec","category":"Architecture","content":"Verified over MCP"}),
    )
    .unwrap();
    let docs = call("list_documents", json!({"project_id":"proj-pf"})).unwrap();
    assert!(docs.as_array().unwrap().iter().any(|d| d["id"] == doc["id"]));

    // 4. add_check / run_check require approval (C1); approve both, then verify disabled check is refused
    let chk_args = json!({"project_id":"proj-pf","name":"Echo Check","command":"git status --short"});
    let add_err = call("add_check", chk_args.clone()).unwrap_err().to_string();
    let add_appr = add_err.split("approval_id=").nth(1).unwrap().trim_end_matches(']').to_string();
    server.storage.resolve_approval(&add_appr, true).unwrap();
    let mut chk_approved = chk_args.clone();
    chk_approved["approval_id"] = json!(add_appr);
    let chk = call("add_check", chk_approved).unwrap();
    let chk_id = chk["id"].as_str().unwrap().to_string();

    let run_args = json!({"project_id":"proj-pf","check_id":chk_id});
    let run_err = call("run_check", run_args.clone()).unwrap_err().to_string();
    let run_appr = run_err.split("approval_id=").nth(1).unwrap().trim_end_matches(']').to_string();
    server.storage.resolve_approval(&run_appr, true).unwrap();
    let mut run_approved = run_args.clone();
    run_approved["approval_id"] = json!(run_appr);
    let ran = call("run_check", run_approved).unwrap();
    assert_eq!(ran["last_status"], "Passed");

    // Disable check -> run_check MUST refuse (even after approval)
    let toggled = call("toggle_check", json!({"project_id":"proj-pf","check_id":chk_id,"field":"enabled"})).unwrap();
    assert_eq!(toggled["enabled"], false);
    let run_err2 = call("run_check", run_args.clone()).unwrap_err().to_string();
    let run_appr2 = run_err2.split("approval_id=").nth(1).unwrap().trim_end_matches(']').to_string();
    server.storage.resolve_approval(&run_appr2, true).unwrap();
    let mut run_approved2 = run_args.clone();
    run_approved2["approval_id"] = json!(run_appr2);
    assert!(call("run_check", run_approved2).is_err());
    call("delete_check", json!({"project_id":"proj-pf","check_id":chk_id})).unwrap();

    // 5. delete_project is blocked by default (Capability::DeleteProject) and never deletes repo on disk
    assert!(matches!(
        call("delete_project", json!({"project_id":"proj-pf","confirm_name":"Panier Futé"})),
        Err(CoreError::PermissionDenied(_))
    ));
    assert!(repo.exists());

    let _ = std::fs::remove_dir_all(&repo);
}
