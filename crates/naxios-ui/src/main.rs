mod views;

use std::path::PathBuf;

use iced::keyboard;
use iced::widget::{
    button, column, container, horizontal_space, row, scrollable, stack, text, text_input,
    vertical_space,
};
use iced::{Alignment, Element, Font, Length, Subscription, Task, Theme};
use naxios_core::*;
use naxios_design::{self as ds, palette};
use naxios_git::{FileDiff, GitService, RepoStatus};
use naxios_storage::Storage;

pub fn main() -> iced::Result {
    iced::application("Naxios", NaxiosApp::update, NaxiosApp::view)
        .theme(NaxiosApp::theme)
        .subscription(NaxiosApp::subscription)
        .window_size((1440.0, 900.0))
        .run_with(NaxiosApp::new)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarRoute {
    Projects,
    Inbox,
    Roadmap,
    McpAgents,
    ProjectDetail,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectTab {
    Overview,
    Board,
    Issues,
    Git,
    Roadmap,
    Sprints,
    Docs,
    Intelligence,
}

impl ProjectTab {
    pub const ALL: [ProjectTab; 8] = [
        ProjectTab::Overview,
        ProjectTab::Board,
        ProjectTab::Issues,
        ProjectTab::Git,
        ProjectTab::Roadmap,
        ProjectTab::Sprints,
        ProjectTab::Docs,
        ProjectTab::Intelligence,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            ProjectTab::Overview => "Overview",
            ProjectTab::Board => "Board",
            ProjectTab::Issues => "Issues",
            ProjectTab::Git => "Git",
            ProjectTab::Roadmap => "Roadmap",
            ProjectTab::Sprints => "Sprints",
            ProjectTab::Docs => "Docs",
            ProjectTab::Intelligence => "Intelligence",
        }
    }
}

pub struct NaxiosApp {
    pub storage: Storage,
    pub workspaces: Vec<Workspace>,
    pub projects: Vec<Project>,
    pub active_project_id: String,
    pub sprints: Vec<Sprint>,
    pub issues: Vec<Issue>,
    pub activity: Vec<ActivityEvent>,
    pub docs: Vec<Document>,
    pub mcp_clients: Vec<McpClient>,
    pub selected_mcp_client_id: String,
    pub approvals: Vec<ApprovalRequest>,
    pub audit_log: Vec<AuditEntry>,

    // Git state
    pub repo_status: RepoStatus,
    pub selected_diff_file: Option<String>,
    pub current_diff: FileDiff,
    pub using_real_repo: bool,
    pub repo_path_input: String,
    pub commit_message_input: String,
    pub git_toast: Option<String>,

    // Navigation & UI state
    pub route: SidebarRoute,
    pub project_tab: ProjectTab,
    pub selected_issue_id: Option<String>,
    pub board_list_mode: bool,

    // Feature planning state
    pub plan_prompt: String,
    pub proposed_plan: FeaturePlan,
    pub plan_toast: Option<String>,

    // Modals
    pub command_palette_open: bool,
    pub command_query: String,
    pub new_issue_open: bool,
    pub new_issue_title: String,
    pub new_issue_desc: String,
    pub new_issue_status: IssueStatus,
    pub new_issue_priority: Priority,
    pub new_issue_hours: String,
}

#[derive(Debug, Clone)]
pub enum Message {
    SelectRoute(SidebarRoute),
    SelectProject(String),
    SelectProjectTab(ProjectTab),
    OpenIssue(String),
    CloseIssueDetail,
    MoveIssue(String, IssueStatus),
    ToggleCriterion(String, String),
    ToggleBoardViewMode(bool),

    // New issue modal
    OpenNewIssue(IssueStatus),
    CloseModals,
    NewIssueTitleChanged(String),
    NewIssueDescChanged(String),
    NewIssuePrioritySelected(Priority),
    NewIssueHoursChanged(String),
    SubmitNewIssue,

    // Command palette
    ToggleCommandPalette,
    CommandQueryChanged(String),

    // Git actions
    SelectDiffFile(String, bool),
    StageFile(String),
    UnstageFile(String),
    CommitMessageChanged(String),
    CommitChanges,
    UseSuggestedCommit,
    GitFetch,
    GitPush,
    RefreshGit,
    RepoPathChanged(String),
    AttachRepoPath,

    // MCP actions
    SelectMcpClient(String),
    CyclePermission(String, Capability),
    ResolveApproval(String, bool),

    // Feature planning
    PlanPromptChanged(String),
    GeneratePlan,
    ApprovePlan,
}

impl NaxiosApp {
    fn new() -> (Self, Task<Message>) {
        let storage = Storage::open_default()
            .unwrap_or_else(|_| Storage::open_in_memory().expect("in-memory sqlite"));

        let workspaces = storage.list_workspaces().unwrap_or_default();
        let projects = storage.list_projects(None).unwrap_or_default();
        let active_project_id = projects
            .first()
            .map(|p| p.id.clone())
            .unwrap_or_else(|| "proj-pf".into());

        let sprints = storage.list_sprints(&active_project_id).unwrap_or_default();
        let issues = storage.list_issues(&active_project_id).unwrap_or_default();
        let activity = storage.list_activity(&active_project_id, 12).unwrap_or_default();
        let docs = storage.list_documents(&active_project_id).unwrap_or_default();
        let mcp_clients = storage.list_mcp_clients().unwrap_or_default();
        let selected_mcp_client_id = mcp_clients
            .first()
            .map(|c| c.id.clone())
            .unwrap_or_else(|| "claude-code".into());
        let approvals = storage.list_approvals().unwrap_or_default();
        let audit_log = storage.list_audit_log(30).unwrap_or_default();

        let (demo_status, demo_diff) = GitService::demo_status();
        let repo_path_input = projects
            .first()
            .and_then(|p| p.repo_path.clone())
            .unwrap_or_default();

        let default_prompt =
            "Add user authentication with secure sessions and login.".to_string();
        let proposed_plan = generate_feature_plan(&default_prompt);

        let app = Self {
            storage,
            workspaces,
            projects,
            active_project_id,
            sprints,
            issues,
            activity,
            docs,
            mcp_clients,
            selected_mcp_client_id,
            approvals,
            audit_log,
            selected_diff_file: demo_status.files.first().map(|f| f.path.clone()),
            commit_message_input: demo_status
                .suggestion
                .as_ref()
                .map(|s| s.message.clone())
                .unwrap_or_default(),
            repo_status: demo_status,
            current_diff: demo_diff,
            using_real_repo: false,
            repo_path_input,
            git_toast: None,
            route: SidebarRoute::ProjectDetail,
            project_tab: ProjectTab::Overview,
            selected_issue_id: None,
            board_list_mode: false,
            plan_prompt: default_prompt,
            proposed_plan,
            plan_toast: None,
            command_palette_open: false,
            command_query: String::new(),
            new_issue_open: false,
            new_issue_title: String::new(),
            new_issue_desc: String::new(),
            new_issue_status: IssueStatus::Backlog,
            new_issue_priority: Priority::Medium,
            new_issue_hours: "4".into(),
        };

        (app, Task::none())
    }

    pub fn active_project(&self) -> Option<&Project> {
        self.projects.iter().find(|p| p.id == self.active_project_id)
    }

    pub fn active_sprint(&self) -> Option<&Sprint> {
        self.sprints.iter().find(|s| s.active).or_else(|| self.sprints.first())
    }

    fn reload_project_data(&mut self) {
        self.sprints = self
            .storage
            .list_sprints(&self.active_project_id)
            .unwrap_or_default();
        self.issues = self
            .storage
            .list_issues(&self.active_project_id)
            .unwrap_or_default();
        self.activity = self
            .storage
            .list_activity(&self.active_project_id, 12)
            .unwrap_or_default();
        self.docs = self
            .storage
            .list_documents(&self.active_project_id)
            .unwrap_or_default();
        self.mcp_clients = self.storage.list_mcp_clients().unwrap_or_default();
        self.approvals = self.storage.list_approvals().unwrap_or_default();
        self.audit_log = self.storage.list_audit_log(30).unwrap_or_default();
    }

    fn refresh_real_git(&mut self) {
        let path = PathBuf::from(self.repo_path_input.trim());
        if !self.repo_path_input.trim().is_empty() && GitService::is_git_repo(&path) {
            if let Ok(st) = GitService::status(&path) {
                self.using_real_repo = true;
                if let Some(first) = st.files.first() {
                    self.selected_diff_file = Some(first.path.clone());
                    if let Ok(d) = GitService::diff_file(&path, &first.path, first.staged) {
                        self.current_diff = d;
                    }
                } else {
                    self.selected_diff_file = None;
                    self.current_diff = FileDiff {
                        path: "Working tree clean".into(),
                        additions: 0,
                        deletions: 0,
                        lines: vec![],
                    };
                }
                if let Some(s) = &st.suggestion {
                    self.commit_message_input = s.message.clone();
                }
                self.repo_status = st;
                return;
            }
        }
        let (st, diff) = GitService::demo_status();
        self.using_real_repo = false;
        self.selected_diff_file = st.files.first().map(|f| f.path.clone());
        self.repo_status = st;
        self.current_diff = diff;
    }

    fn theme(&self) -> Theme {
        ds::naxios_theme()
    }

    fn subscription(&self) -> Subscription<Message> {
        keyboard::on_key_press(|key, modifiers| match key.as_ref() {
            keyboard::Key::Character("k") | keyboard::Key::Character("K")
                if modifiers.command() || modifiers.control() =>
            {
                Some(Message::ToggleCommandPalette)
            }
            keyboard::Key::Named(keyboard::key::Named::Escape) => Some(Message::CloseModals),
            _ => None,
        })
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SelectRoute(r) => {
                self.route = r;
                self.selected_issue_id = None;
                self.command_palette_open = false;
                self.reload_project_data();
            }
            Message::SelectProject(id) => {
                self.active_project_id = id;
                self.route = SidebarRoute::ProjectDetail;
                self.selected_issue_id = None;
                self.reload_project_data();
            }
            Message::SelectProjectTab(tab) => {
                self.route = SidebarRoute::ProjectDetail;
                self.project_tab = tab;
                self.selected_issue_id = None;
                self.command_palette_open = false;
            }
            Message::OpenIssue(id) => {
                self.route = SidebarRoute::ProjectDetail;
                self.project_tab = ProjectTab::Issues;
                self.selected_issue_id = Some(id);
                self.command_palette_open = false;
            }
            Message::CloseIssueDetail => {
                self.selected_issue_id = None;
            }
            Message::MoveIssue(id, status) => {
                if self.storage.move_issue(&id, status).is_ok() {
                    let _ = self.storage.record_activity(
                        &self.active_project_id,
                        if status == IssueStatus::Done {
                            ActivityKind::Done
                        } else {
                            ActivityKind::Planning
                        },
                        format!("{id} moved to {}", status.label()),
                        &id,
                    );
                    self.reload_project_data();
                }
            }
            Message::ToggleCriterion(issue_id, crit_id) => {
                if self.storage.toggle_criterion(&issue_id, &crit_id).is_ok() {
                    self.reload_project_data();
                }
            }
            Message::ToggleBoardViewMode(list_mode) => {
                self.board_list_mode = list_mode;
            }
            Message::OpenNewIssue(status) => {
                self.new_issue_status = status;
                self.new_issue_title.clear();
                self.new_issue_desc.clear();
                self.new_issue_priority = Priority::Medium;
                self.new_issue_hours = "4".into();
                self.new_issue_open = true;
                self.command_palette_open = false;
            }
            Message::CloseModals => {
                self.command_palette_open = false;
                self.new_issue_open = false;
            }
            Message::NewIssueTitleChanged(v) => self.new_issue_title = v,
            Message::NewIssueDescChanged(v) => self.new_issue_desc = v,
            Message::NewIssuePrioritySelected(p) => self.new_issue_priority = p,
            Message::NewIssueHoursChanged(v) => self.new_issue_hours = v,
            Message::SubmitNewIssue => {
                let title = self.new_issue_title.trim().to_string();
                if !title.is_empty() {
                    let prefix = self
                        .active_project()
                        .map(|p| p.key.clone())
                        .unwrap_or_else(|| "PF".into());
                    let id = self
                        .storage
                        .next_issue_id(&self.active_project_id, &prefix)
                        .unwrap_or_else(|_| "PF-099".into());
                    let hours = self.new_issue_hours.trim().parse::<u32>().unwrap_or(4);
                    let sprint_id = self.active_sprint().map(|s| s.id.clone());
                    let issue = Issue {
                        id: id.clone(),
                        project_id: self.active_project_id.clone(),
                        sprint_id,
                        title: title.clone(),
                        description: self.new_issue_desc.trim().to_string(),
                        status: self.new_issue_status,
                        priority: self.new_issue_priority,
                        difficulty: Difficulty::Medium,
                        estimate_hours: hours,
                        assignee: "You".into(),
                        epic: None,
                        branch: None,
                        agent: None,
                        labels: vec![],
                        criteria: vec![],
                    };
                    if self.storage.upsert_issue(&issue).is_ok() {
                        let _ = self.storage.record_activity(
                            &self.active_project_id,
                            ActivityKind::Planning,
                            format!("Created {id}: {title}"),
                            &id,
                        );
                        self.new_issue_open = false;
                        self.reload_project_data();
                    }
                }
            }
            Message::ToggleCommandPalette => {
                self.command_palette_open = !self.command_palette_open;
                self.command_query.clear();
            }
            Message::CommandQueryChanged(q) => self.command_query = q,
            Message::SelectDiffFile(path, staged) => {
                self.selected_diff_file = Some(path.clone());
                if self.using_real_repo {
                    let repo = PathBuf::from(self.repo_path_input.trim());
                    if let Ok(d) = GitService::diff_file(&repo, &path, staged) {
                        self.current_diff = d;
                    }
                }
            }
            Message::StageFile(path) => {
                if self.using_real_repo {
                    let repo = PathBuf::from(self.repo_path_input.trim());
                    let _ = GitService::stage_file(&repo, &path);
                    self.refresh_real_git();
                } else {
                    for f in &mut self.repo_status.files {
                        if f.path == path {
                            f.staged = true;
                        }
                    }
                }
            }
            Message::UnstageFile(path) => {
                if self.using_real_repo {
                    let repo = PathBuf::from(self.repo_path_input.trim());
                    let _ = GitService::unstage_file(&repo, &path);
                    self.refresh_real_git();
                } else {
                    for f in &mut self.repo_status.files {
                        if f.path == path {
                            f.staged = false;
                        }
                    }
                }
            }
            Message::CommitMessageChanged(m) => self.commit_message_input = m,
            Message::UseSuggestedCommit => {
                if let Some(s) = &self.repo_status.suggestion {
                    self.commit_message_input = s.message.clone();
                }
            }
            Message::CommitChanges => {
                let msg = self.commit_message_input.trim().to_string();
                if msg.is_empty() {
                    self.git_toast = Some("Enter a commit message first.".into());
                } else if self.using_real_repo {
                    let repo = PathBuf::from(self.repo_path_input.trim());
                    let _ = GitService::stage_all(&repo);
                    match GitService::commit(&repo, &msg) {
                        Ok(_) => {
                            self.git_toast = Some(format!("Committed: {msg}"));
                            let _ = self.storage.record_activity(
                                &self.active_project_id,
                                ActivityKind::Git,
                                format!("Committed \"{msg}\""),
                                "Git",
                            );
                            self.refresh_real_git();
                            self.reload_project_data();
                        }
                        Err(e) => self.git_toast = Some(e.to_string()),
                    }
                } else {
                    self.repo_status.files.clear();
                    self.git_toast = Some(format!("Demo commit created: {msg}"));
                    let _ = self.storage.record_activity(
                        &self.active_project_id,
                        ActivityKind::Git,
                        format!("Committed \"{msg}\""),
                        "Git",
                    );
                    self.reload_project_data();
                }
            }
            Message::GitFetch => {
                if self.using_real_repo {
                    let repo = PathBuf::from(self.repo_path_input.trim());
                    match GitService::fetch(&repo) {
                        Ok(_) => self.git_toast = Some("Fetched remote refs.".into()),
                        Err(e) => self.git_toast = Some(e.to_string()),
                    }
                } else {
                    self.git_toast = Some("Fetched origin (demo mode — attach a local repo below).".into());
                }
            }
            Message::GitPush => {
                if self.using_real_repo {
                    let repo = PathBuf::from(self.repo_path_input.trim());
                    match GitService::push(&repo) {
                        Ok(_) => self.git_toast = Some("Pushed commits to remote.".into()),
                        Err(e) => self.git_toast = Some(e.to_string()),
                    }
                } else {
                    self.git_toast = Some("Pushed feature/PF-024 to origin (demo mode).".into());
                }
            }
            Message::RefreshGit => self.refresh_real_git(),
            Message::RepoPathChanged(p) => self.repo_path_input = p,
            Message::AttachRepoPath => {
                let p = self.repo_path_input.trim().to_string();
                let _ = self.storage.attach_repository(&self.active_project_id, &p);
                self.refresh_real_git();
                self.git_toast = Some(if self.using_real_repo {
                    format!("Connected live Git repo: {p}")
                } else {
                    "Not a Git repository — showing demo workspace.".into()
                });
            }
            Message::SelectMcpClient(id) => {
                self.selected_mcp_client_id = id;
            }
            Message::CyclePermission(client_id, cap) => {
                if let Ok(mut client) = self.storage.get_mcp_client(&client_id) {
                    let cur = client
                        .permissions
                        .get(&cap)
                        .copied()
                        .unwrap_or(PermissionLevel::Blocked);
                    client.permissions.insert(cap, cur.cycle());
                    let _ = self.storage.upsert_mcp_client(&client);
                    self.reload_project_data();
                }
            }
            Message::ResolveApproval(id, approved) => {
                let _ = self.storage.resolve_approval(&id, approved);
                self.reload_project_data();
            }
            Message::PlanPromptChanged(p) => {
                self.plan_prompt = p;
                self.plan_toast = None;
            }
            Message::GeneratePlan => {
                self.proposed_plan = generate_feature_plan(&self.plan_prompt);
                self.plan_toast = None;
            }
            Message::ApprovePlan => {
                let mut created = 0usize;
                for planned in &self.proposed_plan.issues {
                    let issue = Issue {
                        id: planned.id.clone(),
                        project_id: self.active_project_id.clone(),
                        sprint_id: None,
                        title: planned.title.clone(),
                        description: planned.description.clone(),
                        status: IssueStatus::Backlog,
                        priority: planned.priority,
                        difficulty: planned.difficulty,
                        estimate_hours: planned.estimate_hours,
                        assignee: "You".into(),
                        epic: Some(self.proposed_plan.epic_name.clone()),
                        branch: None,
                        agent: None,
                        labels: vec!["planned".into()],
                        criteria: vec![],
                    };
                    if self.storage.upsert_issue(&issue).is_ok() {
                        created += 1;
                    }
                }
                let _ = self.storage.record_activity(
                    &self.active_project_id,
                    ActivityKind::Planning,
                    format!(
                        "Approved epic {} ({created} issues added to backlog)",
                        self.proposed_plan.epic_name
                    ),
                    "Intelligence",
                );
                self.plan_toast = Some(format!(
                    "Created {created} issues in the backlog for {}.",
                    self.proposed_plan.epic_name
                ));
                self.reload_project_data();
            }
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let sidebar = self.view_sidebar();
        let topbar = self.view_topbar();

        let main_body: Element<'_, Message> = match self.route {
            SidebarRoute::ProjectDetail => {
                if let Some(issue_id) = &self.selected_issue_id {
                    self.view_project_frame(views::issue_detail::view_issue_detail(self, issue_id))
                } else {
                    match self.project_tab {
                        ProjectTab::Overview => {
                            self.view_project_frame(views::overview::view_overview(self))
                        }
                        ProjectTab::Board => {
                            self.view_project_frame(views::board::view_board(self))
                        }
                        ProjectTab::Issues => {
                            self.view_project_frame(views::board::view_issues_list(self))
                        }
                        ProjectTab::Git => {
                            self.view_project_frame(views::git_workspace::view_git_workspace(self))
                        }
                        ProjectTab::Roadmap => {
                            self.view_project_frame(views::secondary::view_roadmap(self))
                        }
                        ProjectTab::Sprints => {
                            self.view_project_frame(views::secondary::view_sprints(self))
                        }
                        ProjectTab::Docs => {
                            self.view_project_frame(views::secondary::view_docs(self))
                        }
                        ProjectTab::Intelligence => {
                            self.view_project_frame(views::planning::view_feature_planning(self))
                        }
                    }
                }
            }
            SidebarRoute::McpAgents => views::mcp_agents::view_mcp_agents(self),
            SidebarRoute::Projects => views::secondary::view_projects_directory(self),
            SidebarRoute::Inbox => views::secondary::view_inbox(self),
            SidebarRoute::Roadmap => container(views::secondary::view_roadmap(self))
                .padding([22, 0])
                .into(),
            SidebarRoute::Settings => views::secondary::view_settings(self),
        };

        let right_pane = column![
            topbar,
            container(scrollable(main_body).height(Length::Fill))
                .width(Length::Fill)
                .height(Length::Fill)
                .padding([0, 32]),
        ]
        .width(Length::Fill)
        .height(Length::Fill);

        let base = container(row![
            sidebar,
            container(vertical_space())
                .width(1)
                .height(Length::Fill)
                .style(ds::divider_style),
            right_pane,
        ])
        .width(Length::Fill)
        .height(Length::Fill)
        .style(ds::canvas_style);

        if self.command_palette_open {
            stack![base, self.view_command_palette()].into()
        } else if self.new_issue_open {
            stack![base, self.view_new_issue_modal()].into()
        } else {
            base.into()
        }
    }

    fn view_sidebar(&self) -> Element<'_, Message> {
        let brand = row![
            text("◉").size(19).color(palette::LIME),
            text("nexus")
                .size(21)
                .font(Font {
                    weight: iced::font::Weight::Bold,
                    ..Font::DEFAULT
                })
                .color(palette::TEXT_PRIMARY),
        ]
        .spacing(9)
        .align_y(Alignment::Center);

        let ws_name = self
            .workspaces
            .first()
            .map(|w| w.name.as_str())
            .unwrap_or("Personal");
        let ws_letter = self
            .workspaces
            .first()
            .map(|w| w.avatar_letter.as_str())
            .unwrap_or("L");

        let switcher = container(
            row![
                container(
                    text(ws_letter)
                        .size(12)
                        .font(Font {
                            weight: iced::font::Weight::Bold,
                            ..Font::DEFAULT
                        })
                        .color(palette::TEXT_PRIMARY)
                )
                .width(22)
                .height(22)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center)
                .style(ds::avatar_box_style),
                text(ws_name)
                    .size(13)
                    .font(Font {
                        weight: iced::font::Weight::Bold,
                        ..Font::DEFAULT
                    })
                    .color(palette::TEXT_PRIMARY),
                horizontal_space(),
                text("⌄").size(12).color(palette::TEXT_MUTED),
            ]
            .spacing(9)
            .align_y(Alignment::Center),
        )
        .padding([7, 9])
        .width(Length::Fill)
        .style(ds::elevated_box_style);

        let ws_nav = column![
            self.nav_btn("◫", "Projects", SidebarRoute::Projects),
            self.nav_btn("⌸", "Inbox", SidebarRoute::Inbox),
            self.nav_btn("⎇", "Roadmap", SidebarRoute::Roadmap),
            self.nav_btn("⚡", "MCP & Agents", SidebarRoute::McpAgents),
        ]
        .spacing(2);

        let mut proj_list = column![].spacing(4);
        for proj in &self.projects {
            let is_active = self.route == SidebarRoute::ProjectDetail
                && self.active_project_id == proj.id;
            let badge = container(
                text(&proj.key)
                    .size(10)
                    .font(Font {
                        weight: iced::font::Weight::Bold,
                        ..Font::DEFAULT
                    })
                    .color(palette::LIME),
            )
            .width(22)
            .height(22)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(ds::pf_badge_style);

            let btn = button(
                row![
                    badge,
                    text(&proj.name)
                        .size(13)
                        .font(Font {
                            weight: if is_active {
                                iced::font::Weight::Bold
                            } else {
                                iced::font::Weight::Normal
                            },
                            ..Font::DEFAULT
                        })
                        .color(if is_active {
                            palette::TEXT_PRIMARY
                        } else {
                            palette::TEXT_SECONDARY
                        }),
                ]
                .spacing(9)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([7, 9])
            .style(ds::nav_item_button(is_active))
            .on_press(Message::SelectProject(proj.id.clone()));

            proj_list = proj_list.push(btn);
        }

        let bottom = column![
            self.nav_btn("⚙", "Settings", SidebarRoute::Settings),
            container(horizontal_space())
                .height(1)
                .width(Length::Fill)
                .style(ds::divider_style),
            row![
                text("●").size(9).color(palette::SUCCESS),
                text("Local MCP online").size(12).color(palette::TEXT_MUTED),
            ]
            .spacing(8)
            .padding([8, 10])
            .align_y(Alignment::Center),
        ]
        .spacing(6);

        container(
            column![
                container(brand).padding([4, 6]),
                switcher,
                column![
                    container(text("Workspace").size(12).color(palette::TEXT_MUTED))
                        .padding([0, 8]),
                    ws_nav,
                ]
                .spacing(6),
                container(horizontal_space())
                    .height(1)
                    .width(Length::Fill)
                    .style(ds::divider_style),
                column![
                    row![
                        text("Projects").size(12).color(palette::TEXT_MUTED),
                        horizontal_space(),
                        text("+").size(14).color(palette::TEXT_MUTED),
                    ]
                    .padding([0, 8])
                    .align_y(Alignment::Center),
                    proj_list,
                ]
                .spacing(8),
                vertical_space(),
                bottom,
            ]
            .spacing(16),
        )
        .width(208)
        .height(Length::Fill)
        .padding([16, 12])
        .style(ds::sidebar_style)
        .into()
    }

    fn nav_btn<'a>(
        &self,
        icon: &'a str,
        label: &'a str,
        route: SidebarRoute,
    ) -> Element<'a, Message> {
        let active = self.route == route;
        button(
            row![
                text(icon)
                    .size(13)
                    .color(if active {
                        palette::LIME
                    } else {
                        palette::TEXT_MUTED
                    }),
                text(label).size(13).color(if active {
                    palette::TEXT_PRIMARY
                } else {
                    palette::TEXT_SECONDARY
                }),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([8, 10])
        .style(ds::nav_item_button(active))
        .on_press(Message::SelectRoute(route))
        .into()
    }

    fn view_topbar(&self) -> Element<'_, Message> {
        let (crumb_root, crumb_leaf) = match self.route {
            SidebarRoute::ProjectDetail => (
                "Projects",
                self.active_project()
                    .map(|p| p.name.as_str())
                    .unwrap_or("Panier Futé"),
            ),
            SidebarRoute::McpAgents => ("Workspace", "MCP & Agents"),
            SidebarRoute::Projects => ("Workspace", "Projects"),
            SidebarRoute::Inbox => ("Workspace", "Inbox"),
            SidebarRoute::Roadmap => ("Workspace", "Roadmap"),
            SidebarRoute::Settings => ("Workspace", "Settings"),
        };

        let breadcrumbs = row![
            text(crumb_root).size(13).color(palette::TEXT_MUTED),
            text("›").size(14).color(palette::TEXT_MUTED),
            text(crumb_leaf).size(13).color(palette::TEXT_SECONDARY),
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        let search_pill = button(
            container(
                row![
                    text("⌕").size(14).color(palette::TEXT_SECONDARY),
                    text("Search or command")
                        .size(13)
                        .color(palette::TEXT_PRIMARY),
                    horizontal_space(),
                    container(text("⌘ K").size(11).color(palette::TEXT_SECONDARY))
                        .padding([2, 6])
                        .style(ds::kbd_badge_style),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .width(244)
            .height(36)
            .padding([0, 12])
            .align_y(Alignment::Center)
            .style(ds::glass_pill_style),
        )
        .padding(0)
        .style(ds::ghost_button)
        .on_press(Message::ToggleCommandPalette);

        column![
            row![breadcrumbs, horizontal_space(), search_pill]
                .padding([12, 32])
                .align_y(Alignment::Center),
            container(horizontal_space())
                .height(1)
                .width(Length::Fill)
                .style(ds::divider_style),
        ]
        .into()
    }

    fn view_project_frame<'a>(&'a self, content: Element<'a, Message>) -> Element<'a, Message> {
        let project_name = self
            .active_project()
            .map(|p| p.name.as_str())
            .unwrap_or("Panier Futé");
        let project_slug = self
            .active_project()
            .map(|p| p.slug.as_str())
            .unwrap_or("panier-fute");
        let sprint_name = self
            .active_sprint()
            .map(|s| s.name.as_str())
            .unwrap_or("Sprint 03");

        let right_action: Element<'_, Message> = if self.project_tab == ProjectTab::Git {
            row![
                button(text("Fetch").size(13).font(bold_font()))
                    .padding([8, 16])
                    .style(ds::secondary_button)
                    .on_press(Message::GitFetch),
                button(text("Push").size(13).font(bold_font()))
                    .padding([8, 16])
                    .style(ds::secondary_button)
                    .on_press(Message::GitPush),
                button(text("Commit changes").size(13).font(bold_font()))
                    .padding([8, 16])
                    .style(ds::primary_button)
                    .on_press(Message::CommitChanges),
            ]
            .spacing(8)
            .into()
        } else if self.selected_issue_id.is_some() {
            button(text("Edit issue").size(13).font(bold_font()))
                .padding([8, 16])
                .style(ds::secondary_button)
                .on_press(Message::CloseIssueDetail)
                .into()
        } else {
            button(text("+ New issue").size(13).font(bold_font()))
                .padding([8, 16])
                .style(ds::primary_button)
                .on_press(Message::OpenNewIssue(IssueStatus::Backlog))
                .into()
        };

        let header = row![
            column![
                text(project_name)
                    .size(34)
                    .font(bold_font())
                    .color(palette::TEXT_PRIMARY),
                row![
                    text("⎇").size(13).color(palette::TEXT_MUTED),
                    text(project_slug)
                        .size(13)
                        .font(Font::MONOSPACE)
                        .color(palette::TEXT_MUTED),
                    text("·").size(13).color(palette::TEXT_MUTED),
                    text(sprint_name).size(13).color(palette::TEXT_MUTED),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            ]
            .spacing(4),
            horizontal_space(),
            right_action,
        ]
        .padding([22, 0])
        .align_y(Alignment::Center);

        let mut tabs_row = row![].spacing(24);
        for tab in ProjectTab::ALL {
            let active = self.project_tab == tab;
            let tab_item = button(
                column![
                    text(tab.label())
                        .size(13)
                        .font(if active { bold_font() } else { Font::DEFAULT })
                        .color(if active {
                            palette::TEXT_PRIMARY
                        } else {
                            palette::TEXT_MUTED
                        }),
                    container(horizontal_space())
                        .height(2)
                        .width(Length::Fill)
                        .style(if active {
                            ds::lime_underline_style
                        } else {
                            ds::canvas_style
                        }),
                ]
                .spacing(10),
            )
            .padding([4, 2])
            .style(ds::ghost_button)
            .on_press(Message::SelectProjectTab(tab));

            tabs_row = tabs_row.push(tab_item);
        }

        column![
            header,
            tabs_row,
            container(horizontal_space())
                .height(1)
                .width(Length::Fill)
                .style(ds::divider_style),
            container(content).padding([24, 0]),
        ]
        .into()
    }

    fn view_command_palette(&self) -> Element<'_, Message> {
        let q = self.command_query.to_lowercase();
        let mut results = column![].spacing(4);

        let commands: Vec<(&str, &str, Message)> = vec![
            ("Go to Overview", "Project", Message::SelectProjectTab(ProjectTab::Overview)),
            ("Go to Kanban Board", "Project", Message::SelectProjectTab(ProjectTab::Board)),
            ("Go to Git Workspace", "Git", Message::SelectProjectTab(ProjectTab::Git)),
            ("Go to MCP & Agents", "Workspace", Message::SelectRoute(SidebarRoute::McpAgents)),
            ("Go to Feature Planning (AI)", "Intelligence", Message::SelectProjectTab(ProjectTab::Intelligence)),
            ("Create new issue", "Action", Message::OpenNewIssue(IssueStatus::Backlog)),
        ];

        for (label, cat, msg) in commands {
            if q.is_empty() || label.to_lowercase().contains(&q) || cat.to_lowercase().contains(&q)
            {
                results = results.push(
                    button(
                        row![
                            text(label).size(13).color(palette::TEXT_PRIMARY),
                            horizontal_space(),
                            text(cat).size(12).color(palette::TEXT_MUTED),
                        ]
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding([8, 12])
                    .style(ds::row_button(false))
                    .on_press(msg),
                );
            }
        }

        for issue in &self.issues {
            if q.is_empty()
                || issue.title.to_lowercase().contains(&q)
                || issue.id.to_lowercase().contains(&q)
            {
                results = results.push(
                    button(
                        row![
                            text(&issue.id)
                                .size(12)
                                .font(Font::MONOSPACE)
                                .color(palette::TEXT_MUTED),
                            text(&issue.title).size(13).color(palette::TEXT_PRIMARY),
                            horizontal_space(),
                            text(issue.status.label())
                                .size(12)
                                .color(palette::TEXT_MUTED),
                        ]
                        .spacing(12)
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding([8, 12])
                    .style(ds::row_button(false))
                    .on_press(Message::OpenIssue(issue.id.clone())),
                );
            }
        }

        let modal = container(
            column![
                row![
                    text_input("Type a command or search issues...", &self.command_query)
                        .on_input(Message::CommandQueryChanged)
                        .padding(10)
                        .size(14)
                        .style(ds::input_style),
                    button(text("Esc").size(12).color(palette::TEXT_MUTED))
                        .padding([6, 10])
                        .style(ds::secondary_button)
                        .on_press(Message::CloseModals),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
                scrollable(results).height(Length::Fixed(300.0)),
            ]
            .spacing(12),
        )
        .width(560)
        .padding(16)
        .style(ds::glass_modal_style);

        container(modal)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .padding([96, 0])
            .style(|_| iced::widget::container::Style {
                background: Some(iced::Background::Color(palette::MODAL_BACKDROP)),
                ..Default::default()
            })
            .into()
    }

    fn view_new_issue_modal(&self) -> Element<'_, Message> {
        let mut prio_row = row![].spacing(8);
        for p in Priority::ALL {
            let active = self.new_issue_priority == p;
            prio_row = prio_row.push(
                button(text(p.label()).size(12))
                    .padding([6, 12])
                    .style(if active {
                        ds::primary_button
                    } else {
                        ds::secondary_button
                    })
                    .on_press(Message::NewIssuePrioritySelected(p)),
            );
        }

        let modal = container(
            column![
                row![
                    text("New issue")
                        .size(18)
                        .font(bold_font())
                        .color(palette::TEXT_PRIMARY),
                    horizontal_space(),
                    button(text("✕").size(13))
                        .padding([4, 8])
                        .style(ds::ghost_button)
                        .on_press(Message::CloseModals),
                ]
                .align_y(Alignment::Center),
                text_input("Issue title", &self.new_issue_title)
                    .on_input(Message::NewIssueTitleChanged)
                    .padding(10)
                    .size(14)
                    .style(ds::input_style),
                text_input("Description (optional)", &self.new_issue_desc)
                    .on_input(Message::NewIssueDescChanged)
                    .padding(10)
                    .size(13)
                    .style(ds::input_style),
                row![
                    column![
                        text("Priority").size(12).color(palette::TEXT_MUTED),
                        prio_row,
                    ]
                    .spacing(6),
                    horizontal_space(),
                    column![
                        text("Estimate (h)").size(12).color(palette::TEXT_MUTED),
                        text_input("4", &self.new_issue_hours)
                            .on_input(Message::NewIssueHoursChanged)
                            .width(72)
                            .padding(8)
                            .size(13)
                            .style(ds::input_style),
                    ]
                    .spacing(6),
                ]
                .align_y(Alignment::End),
                row![
                    horizontal_space(),
                    button(text("Cancel").size(13))
                        .padding([8, 16])
                        .style(ds::secondary_button)
                        .on_press(Message::CloseModals),
                    button(text("Create issue").size(13).font(bold_font()))
                        .padding([8, 18])
                        .style(ds::primary_button)
                        .on_press(Message::SubmitNewIssue),
                ]
                .spacing(10),
            ]
            .spacing(14),
        )
        .width(500)
        .padding(20)
        .style(ds::glass_modal_style);

        container(modal)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(|_| iced::widget::container::Style {
                background: Some(iced::Background::Color(palette::MODAL_BACKDROP)),
                ..Default::default()
            })
            .into()
    }
}

pub fn bold_font() -> Font {
    Font {
        weight: iced::font::Weight::Bold,
        ..Font::DEFAULT
    }
}
