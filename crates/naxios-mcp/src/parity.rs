use super::*;
use std::collections::BTreeSet;

// Keep uncovered commands explicit so a new desktop action cannot silently
// disappear from the MCP backlog. A mapping is not an integration test.
#[test]
fn desktop_commands_are_accounted_for() {
    let source = include_str!("../../naxios-desktop/src/main.rs");
    let commands: BTreeSet<_> = source
        .split_once("generate_handler![")
        .unwrap()
        .1
        .split_once(']')
        .unwrap()
        .0
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    let definitions = McpServer::tool_definitions();
    let mut names = BTreeSet::new();
    for tool in &definitions {
        assert!(names.insert(tool["name"].as_str().unwrap()), "Duplicate tool {}",tool["name"]);
        let schema = &tool["inputSchema"];
        assert_eq!(schema["type"], "object");
        if let Some(keys) = schema["required"].as_array() {
            for key in keys {
                assert!(schema["properties"].get(key.as_str().unwrap()).is_some())
            }
        }
    }
    let mut covered = BTreeSet::new();
    for name in [
        "create_project",
        "create_issue",
        "move_issue",
        "delete_issue",
        "assign_issue_sprint",
        "add_criterion",
        "list_comments",
        "add_comment",
        "create_sprint",
        "git_push",
        "add_check",
    ] {
        assert!(names.contains(name), "{name}");
        covered.insert(name);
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
    ] {
        assert!(names.contains(tool), "{tool}");
        covered.insert(desktop);
    }
    // User selection, repository attachment and access controls belong to the desktop.
    covered.extend([
        "select_project",
        "select_diff_file",
        "attach_repo",
        "cycle_permission",
        "resolve_approval",
        "mcp_registration",
    ]);
    // Open parity gaps. Move each command above when it has a counterpart.
    covered.extend([
        "task_action",
        "refresh_pull_requests",
        "delete_project",
        "update_issue",
        "move_file_to_issue_branch",
        "move_blocks_to_issue_branch",
        "ship_issue_pr",
        "activate_sprint",
        "delete_sprint",
        "sync_github_issues",
        "git_fetch",
        "merge_from_main",
        "resolve_conflict",
        "toggle_check",
        "delete_check",
        "run_check",
    ]);
    assert_eq!(commands, covered);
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
