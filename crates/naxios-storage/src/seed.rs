use std::collections::BTreeMap;

use naxios_core::*;

use crate::Storage;

pub fn seed_initial_data(storage: &Storage) -> CoreResult<()> {
    // Workspace
    storage.upsert_workspace(&Workspace {
        id: "ws-personal".into(),
        name: "Personal".into(),
        avatar_letter: "L".into(),
        kind: WorkspaceKind::Personal,
    })?;

    // Project: Panier Futé
    let cwd = std::env::current_dir()
        .ok()
        .map(|p| p.to_string_lossy().to_string());

    storage.upsert_project(&Project {
        id: "proj-pf".into(),
        workspace_id: "ws-personal".into(),
        key: "PF".into(),
        name: "Panier Futé".into(),
        slug: "panier-fute".into(),
        description: "Compare prices across retailers with smart alerts and local-first history.".into(),
        repo_path: cwd,
        default_branch: "main".into(),
        active_sprint_id: Some("sprint-03".into()),
    })?;

    // Sprint 03
    storage.upsert_sprint(&Sprint {
        id: "sprint-03".into(),
        project_id: "proj-pf".into(),
        name: "Sprint 03".into(),
        date_range: "7–18 Dec".into(),
        goal: "Compare prices across retailers".into(),
        active: true,
    })?;

    // Issues matching Figma screens 01, 02, 05
    let issues = vec![
        Issue {
            id: "PF-024".into(),
            project_id: "proj-pf".into(),
            sprint_id: Some("sprint-03".into()),
            title: "Price comparison".into(),
            description: "Compare product prices across supported retailers. Sort the results by price and show when a retailer's prices are unavailable.".into(),
            status: IssueStatus::InProgress,
            priority: Priority::High,
            difficulty: Difficulty::Medium,
            estimate_hours: 8,
            assignee: "You".into(),
            epic: Some("Product comparison".into()),
            branch: Some("feature/PF-024".into()),
            agent: None,
            labels: vec!["core".into(), "pricing".into()],
            criteria: vec![
                AcceptanceCriterion {
                    id: "crit-1".into(),
                    text: "Fetch prices from the API".into(),
                    completed: true,
                },
                AcceptanceCriterion {
                    id: "crit-2".into(),
                    text: "Sort results by price".into(),
                    completed: true,
                },
                AcceptanceCriterion {
                    id: "crit-3".into(),
                    text: "Display errors and loading states".into(),
                    completed: false,
                },
                AcceptanceCriterion {
                    id: "crit-4".into(),
                    text: "Validate comparison accuracy".into(),
                    completed: false,
                },
            ],
            github_issue_number: None,
            github_url: None,
        },
        Issue {
            id: "PF-023".into(),
            project_id: "proj-pf".into(),
            sprint_id: Some("sprint-03".into()),
            title: "Filter system".into(),
            description: "Filter retailers, categories, and availability in real time.".into(),
            status: IssueStatus::InProgress,
            priority: Priority::High,
            difficulty: Difficulty::Medium,
            estimate_hours: 6,
            assignee: "You".into(),
            epic: Some("Product comparison".into()),
            branch: Some("feature/PF-023".into()),
            agent: None,
            labels: vec!["ui".into()],
            criteria: vec![],
            github_issue_number: None,
            github_url: None,
        },
        Issue {
            id: "PF-026".into(),
            project_id: "proj-pf".into(),
            sprint_id: Some("sprint-03".into()),
            title: "Error handling".into(),
            description: "Graceful fallback when retailer APIs time out or return malformed payloads.".into(),
            status: IssueStatus::Todo,
            priority: Priority::High,
            difficulty: Difficulty::Low,
            estimate_hours: 3,
            assignee: "You".into(),
            epic: Some("Reliability".into()),
            branch: None,
            agent: None,
            labels: vec!["api".into()],
            criteria: vec![],
            github_issue_number: None,
            github_url: None,
        },
        Issue {
            id: "PF-025".into(),
            project_id: "proj-pf".into(),
            sprint_id: Some("sprint-03".into()),
            title: "User favorites".into(),
            description: "Allow users to bookmark products and track historical price drops.".into(),
            status: IssueStatus::Todo,
            priority: Priority::Medium,
            difficulty: Difficulty::Low,
            estimate_hours: 4,
            assignee: "You".into(),
            epic: Some("Engagement".into()),
            branch: None,
            agent: None,
            labels: vec!["feature".into()],
            criteria: vec![],
            github_issue_number: None,
            github_url: None,
        },
        Issue {
            id: "PF-021".into(),
            project_id: "proj-pf".into(),
            sprint_id: Some("sprint-03".into()),
            title: "Navigation redesign".into(),
            description: "Unify sidebar navigation and top breadcrumb bar.".into(),
            status: IssueStatus::Done,
            priority: Priority::High,
            difficulty: Difficulty::Medium,
            estimate_hours: 4,
            assignee: "You".into(),
            epic: Some("Design system".into()),
            branch: Some("feature/PF-021".into()),
            agent: None,
            labels: vec!["ui".into()],
            criteria: vec![],
            github_issue_number: None,
            github_url: None,
        },
        Issue {
            id: "PF-022".into(),
            project_id: "proj-pf".into(),
            sprint_id: Some("sprint-03".into()),
            title: "API integration".into(),
            description: "Connect retailer pricing endpoints with typed deserialization.".into(),
            status: IssueStatus::Done,
            priority: Priority::High,
            difficulty: Difficulty::Medium,
            estimate_hours: 5,
            assignee: "You".into(),
            epic: Some("Product comparison".into()),
            branch: Some("feature/PF-022".into()),
            agent: None,
            labels: vec!["api".into()],
            criteria: vec![],
            github_issue_number: None,
            github_url: None,
        },
        Issue {
            id: "PF-027".into(),
            project_id: "proj-pf".into(),
            sprint_id: Some("sprint-03".into()),
            title: "Dark mode".into(),
            description: "Persist dark/light preference with accessible contrast tokens.".into(),
            status: IssueStatus::Backlog,
            priority: Priority::Low,
            difficulty: Difficulty::Low,
            estimate_hours: 3,
            assignee: "You".into(),
            epic: Some("Design system".into()),
            branch: None,
            agent: None,
            labels: vec!["ui".into()],
            criteria: vec![],
            github_issue_number: None,
            github_url: None,
        },
        Issue {
            id: "PF-028".into(),
            project_id: "proj-pf".into(),
            sprint_id: Some("sprint-03".into()),
            title: "Export results".into(),
            description: "Export comparison tables as CSV or JSON snapshots.".into(),
            status: IssueStatus::Backlog,
            priority: Priority::Low,
            difficulty: Difficulty::Low,
            estimate_hours: 5,
            assignee: "You".into(),
            epic: Some("Product comparison".into()),
            branch: None,
            agent: None,
            labels: vec!["export".into()],
            criteria: vec![],
            github_issue_number: None,
            github_url: None,
        },
    ];

    for issue in &issues {
        storage.upsert_issue(issue)?;
    }

    // Recent activity (inserted oldest -> newest so DESC order matches Figma)
    let activities = vec![
        ActivityEvent {
            id: "act-1".into(),
            project_id: "proj-pf".into(),
            time_label: "Yesterday".into(),
            kind: ActivityKind::Planning,
            summary: "Sprint 03 started".into(),
            source: "Planning".into(),
        },
        ActivityEvent {
            id: "act-2".into(),
            project_id: "proj-pf".into(),
            time_label: "11:08".into(),
            kind: ActivityKind::Done,
            summary: "API integration moved to Done".into(),
            source: "PF-022".into(),
        },
        ActivityEvent {
            id: "act-3".into(),
            project_id: "proj-pf".into(),
            time_label: "14:32".into(),
            kind: ActivityKind::Git,
            summary: "3 local changes linked to PF-024".into(),
            source: "Git watcher".into(),
        },
    ];
    for ev in &activities {
        storage.insert_activity(ev)?;
    }

    // Docs
    storage.upsert_document(&Document {
        id: "doc-arch".into(),
        project_id: "proj-pf".into(),
        title: "Architecture & Local-First Decisions".into(),
        category: "ADR".into(),
        content: "Naxios runs a single Rust core shared between the Iced desktop UI and the local MCP server. All mutations are logged to SQLite with per-client permissions.".into(),
        updated_at: "Today".into(),
    })?;
    storage.upsert_document(&Document {
        id: "doc-git".into(),
        project_id: "proj-pf".into(),
        title: "Git Branching & PR Conventions".into(),
        category: "Conventions".into(),
        content: "Every feature begins with an issue, a dedicated branch (feature/<ID>), atomic commits, and a pull request merged into main.".into(),
        updated_at: "Yesterday".into(),
    })?;

    // MCP Clients matching Figma screen 04
    let mut claude_perms = BTreeMap::new();
    claude_perms.insert(Capability::ReadProjectContext, PermissionLevel::Allowed);
    claude_perms.insert(Capability::CreateAndUpdateIssues, PermissionLevel::Allowed);
    claude_perms.insert(Capability::PlanSprints, PermissionLevel::Allowed);
    claude_perms.insert(Capability::CreateBranches, PermissionLevel::Allowed);
    claude_perms.insert(Capability::CommitChanges, PermissionLevel::Allowed);
    claude_perms.insert(Capability::PushToRemote, PermissionLevel::Approval);
    claude_perms.insert(Capability::MergeBranches, PermissionLevel::Blocked);
    claude_perms.insert(Capability::DeleteProject, PermissionLevel::Blocked);

    storage.upsert_mcp_client(&McpClient {
        id: "claude-code".into(),
        name: "Claude Code".into(),
        initials: "C".into(),
        mode_label: "Read / write".into(),
        connected: true,
        permissions: claude_perms.clone(),
    })?;

    storage.upsert_mcp_client(&McpClient {
        id: "codex".into(),
        name: "Codex".into(),
        initials: "CX".into(),
        mode_label: "Read / write".into(),
        connected: true,
        permissions: claude_perms,
    })?;

    let mut gemini_perms = BTreeMap::new();
    gemini_perms.insert(Capability::ReadProjectContext, PermissionLevel::Allowed);
    for cap in Capability::ALL {
        gemini_perms.entry(cap).or_insert(PermissionLevel::Blocked);
    }
    storage.upsert_mcp_client(&McpClient {
        id: "gemini-cli".into(),
        name: "Gemini CLI".into(),
        initials: "G".into(),
        mode_label: "Read only".into(),
        connected: true,
        permissions: gemini_perms,
    })?;

    // Pending approval
    storage.upsert_approval(&ApprovalRequest {
        id: "appr-1".into(),
        client_id: "claude-code".into(),
        client_name: "Claude Code".into(),
        action: "git_push".into(),
        target: "feature/PF-024".into(),
        reason: "Push 2 commits for Price comparison to origin".into(),
        created_at: "22:43:22".into(),
        status: ApprovalStatus::Pending,
        project_id: Some("proj-pf".into()),
        args_hash: None,
        revision: None,
        expires_at: None,
        consumed_at: None,
    })?;

    // Audit log (inserted oldest -> newest so DESC order shows latest or exact sequence)
    let audits = vec![
        AuditEntry {
            id: "aud-1".into(),
            time_label: "22:43:08".into(),
            action: "create_issue".into(),
            target: "PF-029".into(),
            client_name: "Claude Code".into(),
            result: AuditResult::Success,
        },
        AuditEntry {
            id: "aud-2".into(),
            time_label: "22:43:19".into(),
            action: "plan_sprint".into(),
            target: "04".into(),
            client_name: "Claude Code".into(),
            result: AuditResult::Success,
        },
        AuditEntry {
            id: "aud-3".into(),
            time_label: "22:43:22".into(),
            action: "git_push".into(),
            target: "feature/PF-024".into(),
            client_name: "Claude Code".into(),
            result: AuditResult::Pending,
        },
    ];
    for a in &audits {
        storage.insert_audit(a)?;
    }

    // Default pre-push verification checks
    let checks = vec![
        PrePushCheck {
            id: "chk-compile".into(),
            project_id: "proj-pf".into(),
            name: "Compile check (cargo check)".into(),
            command: "cargo check --workspace".into(),
            enabled: true,
            required_before_push: true,
            last_status: CheckStatus::Idle,
            last_output: String::new(),
        },
        PrePushCheck {
            id: "chk-tests".into(),
            project_id: "proj-pf".into(),
            name: "Unit tests (cargo test)".into(),
            command: "cargo test --workspace".into(),
            enabled: true,
            required_before_push: true,
            last_status: CheckStatus::Idle,
            last_output: String::new(),
        },
        PrePushCheck {
            id: "chk-boot".into(),
            project_id: "proj-pf".into(),
            name: "App boot smoke check".into(),
            command: "cargo build -p naxios-ui".into(),
            enabled: false,
            required_before_push: false,
            last_status: CheckStatus::Idle,
            last_output: String::new(),
        },
    ];
    for chk in &checks {
        storage.upsert_check(chk)?;
    }

    Ok(())
}
