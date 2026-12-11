mod media;
mod views;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use iced::keyboard;
use iced::time;
use iced::widget::{
    button, column, container, horizontal_space, image, mouse_area, row, scrollable, stack, text,
    text_input, vertical_space,
};
use iced::{Alignment, Color, ContentFit, Element, Font, Length, Subscription, Task, Theme};
use naxios_core::*;
use naxios_design::{self as ds, icons, palette};
use naxios_git::{
    CommitEntry, ConflictFile, ConflictResolution, FileDiff, GitService, PullRequestSummary,
    RepoStatus, RepoWatcher,
};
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
    Guide,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectTab {
    Overview,
    Board,
    Issues,
    Git,
    Sprints,
    Docs,
}

impl ProjectTab {
    pub const ALL: [ProjectTab; 6] = [
        ProjectTab::Overview,
        ProjectTab::Board,
        ProjectTab::Issues,
        ProjectTab::Git,
        ProjectTab::Sprints,
        ProjectTab::Docs,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            ProjectTab::Overview => "Overview",
            ProjectTab::Board => "Board",
            ProjectTab::Issues => "Issues",
            ProjectTab::Git => "Git",
            ProjectTab::Sprints => "Sprints",
            ProjectTab::Docs => "Docs",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitSubTab {
    Changes,
    Conflicts,
    Checks,
    History,
    Branches,
    PullRequests,
}

impl GitSubTab {
    pub const ALL: [GitSubTab; 6] = [
        GitSubTab::Changes,
        GitSubTab::Conflicts,
        GitSubTab::Checks,
        GitSubTab::History,
        GitSubTab::Branches,
        GitSubTab::PullRequests,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            GitSubTab::Changes => "Changes",
            GitSubTab::Conflicts => "Conflicts",
            GitSubTab::Checks => "Checks",
            GitSubTab::History => "History",
            GitSubTab::Branches => "Branches",
            GitSubTab::PullRequests => "Pull Requests",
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
    pub git_sub_tab: GitSubTab,
    pub recent_commits: Vec<CommitEntry>,
    pub pull_requests: Vec<PullRequestSummary>,
    pub conflicts: Vec<ConflictFile>,
    pub pre_push_checks: Vec<PrePushCheck>,
    pub new_check_name: String,
    pub new_check_cmd: String,
    pub new_branch_input: String,
    pub watcher: Option<RepoWatcher>,

    // Navigation & UI state
    pub route: SidebarRoute,
    pub project_tab: ProjectTab,
    pub selected_issue_id: Option<String>,
    pub board_list_mode: bool,
    pub dark_glass: bool,
    pub language: Language,
    pub focus_mode: bool,
    pub tutorial_step: Option<usize>,
    pub guide_chapter: usize,
    pub anim_t: f32,
    pub splash_t: f32,
    pub splash_started: Instant,
    pub splash_elapsed: f32,
    pub float_started: Instant,
    pub float_phase: f32,
    pub media: media::MediaAssets,
    pub project_menu_open: bool,
    pub menu_anim_t: f32,
    pub hovered_rail: Option<usize>,
    pub rail_hover_t: [f32; 5],
    pub dragging_issue_id: Option<String>,
    pub drag_origin_status: Option<IssueStatus>,
    pub drag_hover_status: Option<IssueStatus>,

    // Filters & inline issue editing
    pub issue_search: String,
    pub issue_priority_filter: Option<Priority>,
    pub editing_issue: bool,
    pub edit_title: String,
    pub edit_desc: String,
    pub edit_hours: String,
    pub new_criterion_input: String,
    pub issue_comments: Vec<IssueComment>,
    pub new_comment_input: String,
    pub new_label_input: String,
    pub new_sprint_name: String,
    pub new_sprint_goal: String,
    pub sync_toast: Option<String>,

    // New project modal
    pub new_project_open: bool,
    pub new_project_name: String,
    pub new_project_key: String,
    pub new_project_repo: String,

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
    StepNewIssueHours(i32),
    StepEditHours(i32),
    SubmitNewIssue,
    StartDragIssue(String, IssueStatus),
    DragHoverColumn(IssueStatus),
    DropIssue,

    // Command palette, theme, language & tutorial
    ToggleCommandPalette,
    CommandQueryChanged(String),
    ToggleProjectMenu,
    HoverRail(Option<usize>),
    ToggleTheme,
    SetLanguage(Language),
    OpenTutorial,
    TutorialNext,
    TutorialPrev,
    CloseTutorial,
    SelectGuideChapter(usize),
    ToggleFocusMode,

    // Filters & inline editing
    IssueSearchChanged(String),
    SetPriorityFilter(Option<Priority>),
    StartEditIssue,
    CancelEditIssue,
    EditTitleChanged(String),
    EditDescChanged(String),
    EditHoursChanged(String),
    SaveEditIssue,
    NewCriterionChanged(String),
    AddCriterion(String),
    NewCommentChanged(String),
    AddComment(String),
    NewLabelChanged(String),
    AddLabel(String),
    AddPresetLabel(String, &'static str),
    RemoveLabel(String, String),
    DeleteIssue(String),
    NewSprintNameChanged(String),
    NewSprintGoalChanged(String),
    CreateSprint,
    ActivateSprint(String),
    SyncGitHubIssues,

    // New project modal
    OpenNewProject,
    DeleteProject(String),
    DismissToasts,
    NewProjectNameChanged(String),
    NewProjectKeyChanged(String),
    NewProjectRepoChanged(String),
    SubmitNewProject,

    // Git actions
    SelectGitSubTab(GitSubTab),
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
    SwitchBranch(String),
    NewBranchChanged(String),
    CreateBranch,
    ResolveConflict(String, ConflictResolution),
    NewCheckNameChanged(String),
    NewCheckCmdChanged(String),
    AddCustomCheck,
    AddPresetCheck(&'static str, &'static str),
    ToggleCheckEnabled(String),
    ToggleCheckRequired(String),
    DeleteCheck(String),
    RunSingleCheck(String),
    RunAllChecks,
    LiveTick,
    AnimTick,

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
        let pre_push_checks = storage.list_checks(&active_project_id).unwrap_or_default();

        let (demo_status, demo_diff) = GitService::demo_status();
        let repo_path_input = projects
            .first()
            .and_then(|p| p.repo_path.clone())
            .unwrap_or_default();

        // Auto-load real git history if repo_path_input is a valid git repo, else demo commits
        let initial_commits = {
            let p = PathBuf::from(repo_path_input.trim());
            if !repo_path_input.trim().is_empty() && GitService::is_git_repo(&p) {
                GitService::recent_commits(&p, 20)
                    .ok()
                    .filter(|v| !v.is_empty())
                    .unwrap_or_else(GitService::demo_commits)
            } else {
                GitService::demo_commits()
            }
        };

        let default_prompt =
            "Add user authentication with secure sessions and login.".to_string();
        let proposed_plan = generate_feature_plan(&default_prompt);

        let dark_glass = media::load_dark_theme_pref();
        let media_assets = media::MediaAssets::load(dark_glass);
        let now = Instant::now();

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
            git_sub_tab: GitSubTab::Changes,
            recent_commits: initial_commits,
            pull_requests: vec![],
            conflicts: vec![],
            pre_push_checks,
            new_check_name: String::new(),
            new_check_cmd: String::new(),
            new_branch_input: String::new(),
            watcher: None,
            route: SidebarRoute::ProjectDetail,
            project_tab: ProjectTab::Overview,
            selected_issue_id: None,
            board_list_mode: false,
            dark_glass,
            language: Language::Fr,
            focus_mode: false,
            tutorial_step: None,
            guide_chapter: 0,
            anim_t: 0.0,
            splash_t: 0.0,
            splash_started: now,
            splash_elapsed: 0.0,
            float_started: now,
            float_phase: 0.0,
            media: media_assets,
            project_menu_open: false,
            menu_anim_t: 0.0,
            hovered_rail: None,
            rail_hover_t: [0.0; 5],
            dragging_issue_id: None,
            drag_origin_status: None,
            drag_hover_status: None,
            issue_search: String::new(),
            issue_priority_filter: None,
            editing_issue: false,
            edit_title: String::new(),
            edit_desc: String::new(),
            edit_hours: String::new(),
            new_criterion_input: String::new(),
            issue_comments: vec![],
            new_comment_input: String::new(),
            new_label_input: String::new(),
            new_sprint_name: String::new(),
            new_sprint_goal: String::new(),
            sync_toast: None,
            new_project_open: false,
            new_project_name: String::new(),
            new_project_key: String::new(),
            new_project_repo: String::new(),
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

    fn sync_tutorial_route(&mut self, step: usize) {
        self.focus_mode = false;
        self.editing_issue = false;
        self.anim_t = 0.0;
        match step {
            0 => {
                self.route = SidebarRoute::ProjectDetail;
                self.project_tab = ProjectTab::Overview;
                self.selected_issue_id = None;
            }
            1 => {
                self.route = SidebarRoute::Projects;
                self.selected_issue_id = None;
            }
            2 => {
                self.route = SidebarRoute::ProjectDetail;
                self.project_tab = ProjectTab::Overview;
                self.selected_issue_id = None;
            }
            3 => {
                self.route = SidebarRoute::ProjectDetail;
                self.project_tab = ProjectTab::Sprints;
                self.selected_issue_id = None;
            }
            4 => {
                self.route = SidebarRoute::ProjectDetail;
                self.project_tab = ProjectTab::Board;
                self.selected_issue_id = None;
            }
            5 => {
                self.route = SidebarRoute::ProjectDetail;
                self.project_tab = ProjectTab::Issues;
                let target = self
                    .issues
                    .first()
                    .map(|i| i.id.clone())
                    .unwrap_or_else(|| "PF-024".into());
                self.issue_comments = self.storage.list_comments(&target).unwrap_or_default();
                self.selected_issue_id = Some(target);
            }
            6 => {
                self.route = SidebarRoute::ProjectDetail;
                self.project_tab = ProjectTab::Issues;
                let target = self
                    .issues
                    .first()
                    .map(|i| i.id.clone())
                    .unwrap_or_else(|| "PF-024".into());
                self.selected_issue_id = Some(target);
            }
            7 => {
                self.route = SidebarRoute::ProjectDetail;
                self.project_tab = ProjectTab::Git;
                self.git_sub_tab = GitSubTab::Changes;
                self.selected_issue_id = None;
            }
            8 => {
                self.route = SidebarRoute::ProjectDetail;
                self.project_tab = ProjectTab::Git;
                self.git_sub_tab = GitSubTab::Checks;
                self.selected_issue_id = None;
            }
            _ => {
                self.route = SidebarRoute::McpAgents;
                self.selected_issue_id = None;
            }
        }
    }

    pub fn colors(&self) -> ds::Colors {
        ds::Colors::for_mode(self.dark_glass)
    }

    /// Strictly returns ONLY the active project's own Git repo path (never falls back to another project's path).
    fn active_repo_path(&self) -> Option<PathBuf> {
        let p = self
            .active_project()
            .and_then(|proj| proj.repo_path.as_deref())
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())?;
        let pb = PathBuf::from(p);
        if GitService::is_git_repo(&pb) {
            Some(pb)
        } else {
            None
        }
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
        self.pre_push_checks = self
            .storage
            .list_checks(&self.active_project_id)
            .unwrap_or_default();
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
                self.recent_commits = GitService::recent_commits(&path, 20).unwrap_or_default();
                self.pull_requests = GitService::list_pull_requests(&path);
                self.conflicts = GitService::list_conflicts(&path);
                if self.watcher.is_none() {
                    self.watcher = RepoWatcher::watch(&path).ok();
                }
                return;
            }
        }
        // Only show demo Panier Futé Git snapshot for the seeded demo project;
        // user-created projects without a linked repo show a clean empty Git state!
        if self.active_project_id == "proj-pf" {
            let (st, diff) = GitService::demo_status();
            self.using_real_repo = false;
            self.selected_diff_file = st.files.first().map(|f| f.path.clone());
            self.repo_status = st;
            self.current_diff = diff;
            self.recent_commits = GitService::demo_commits();
        } else {
            self.using_real_repo = false;
            self.selected_diff_file = None;
            self.repo_status = RepoStatus {
                branch: "main".into(),
                remote: "none".into(),
                ahead: 0,
                behind: 0,
                files: vec![],
                branches: vec!["main".into()],
                suggestion: None,
            };
            self.current_diff = FileDiff {
                path: "No Git repository linked".into(),
                additions: 0,
                deletions: 0,
                lines: vec![],
            };
            self.recent_commits = vec![];
            self.pull_requests = vec![];
            self.conflicts = vec![];
        }
    }

    fn theme(&self) -> Theme {
        if self.dark_glass {
            ds::naxios_dark_theme()
        } else {
            ds::naxios_theme()
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        let keys = keyboard::on_key_press(|key, modifiers| match key.as_ref() {
            keyboard::Key::Character("k") | keyboard::Key::Character("K")
                if modifiers.command() || modifiers.control() =>
            {
                Some(Message::ToggleCommandPalette)
            }
            keyboard::Key::Named(keyboard::key::Named::Escape) => Some(Message::CloseModals),
            _ => None,
        });
        let tick = time::every(Duration::from_secs(3)).map(|_| Message::LiveTick);
        let needs_fast_anim = self.splash_t < 1.0
            || self.anim_t < 1.0
            || (self.project_menu_open && self.menu_anim_t < 1.0)
            || self.rail_hover_t.iter().enumerate().any(|(i, &v)| {
                let target = if self.hovered_rail == Some(i) { 1.0 } else { 0.0 };
                (v - target).abs() > 0.01
            });
        // 60fps during splash video & transitions; smooth 30fps gentle float for the 3D cube logo
        let interval = if needs_fast_anim { 16 } else { 33 };
        let anim = time::every(Duration::from_millis(interval)).map(|_| Message::AnimTick);
        Subscription::batch([keys, tick, anim])
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SelectRoute(r) => {
                self.route = r;
                self.selected_issue_id = None;
                self.command_palette_open = false;
                self.project_menu_open = false;
                self.anim_t = 0.0;
                self.reload_project_data();
            }
            Message::SelectProject(id) => {
                self.active_project_id = id;
                self.route = SidebarRoute::ProjectDetail;
                self.selected_issue_id = None;
                self.project_menu_open = false;
                self.sync_toast = None;
                self.git_toast = None;
                self.watcher = None;
                self.repo_path_input = self
                    .active_project()
                    .and_then(|p| p.repo_path.clone())
                    .unwrap_or_default();
                self.refresh_real_git();
                self.anim_t = 0.0;
                self.reload_project_data();
            }
            Message::SelectProjectTab(tab) => {
                self.route = SidebarRoute::ProjectDetail;
                self.project_tab = tab;
                self.selected_issue_id = None;
                self.command_palette_open = false;
                self.project_menu_open = false;
                self.anim_t = 0.0;
            }
            Message::OpenIssue(id) => {
                self.route = SidebarRoute::ProjectDetail;
                self.project_tab = ProjectTab::Issues;
                self.issue_comments = self.storage.list_comments(&id).unwrap_or_default();
                self.selected_issue_id = Some(id);
                self.editing_issue = false;
                self.new_criterion_input.clear();
                self.new_comment_input.clear();
                self.new_label_input.clear();
                self.command_palette_open = false;
            }
            Message::CloseIssueDetail => {
                self.selected_issue_id = None;
                self.editing_issue = false;
                self.focus_mode = false;
            }
            Message::MoveIssue(id, status) => {
                let prev_issue = self.storage.get_issue(&id).ok();
                if self.storage.move_issue(&id, status).is_ok() {
                    if let (Some(prev), Some(repo)) = (prev_issue, self.active_repo_path()) {
                        if let Some(gh_num) = prev.github_issue_number {
                            if status == IssueStatus::Done && prev.status != IssueStatus::Done {
                                let _ = GitService::close_github_issue(&repo, gh_num);
                                self.sync_toast = Some(format!("Closed GitHub Issue #{gh_num}"));
                            } else if status != IssueStatus::Done && prev.status == IssueStatus::Done
                            {
                                let _ = GitService::reopen_github_issue(&repo, gh_num);
                                self.sync_toast = Some(format!("Reopened GitHub Issue #{gh_num}"));
                            }
                        }
                    }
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
                self.new_project_open = false;
                self.project_menu_open = false;
                self.tutorial_step = None;
            }
            Message::NewIssueTitleChanged(v) => self.new_issue_title = v,
            Message::NewIssueDescChanged(v) => self.new_issue_desc = v,
            Message::NewIssuePrioritySelected(p) => self.new_issue_priority = p,
            Message::NewIssueHoursChanged(v) => self.new_issue_hours = v,
            Message::StepNewIssueHours(delta) => {
                let cur = self.new_issue_hours.trim().parse::<i32>().unwrap_or(1);
                let next = (cur + delta).clamp(1, 999);
                self.new_issue_hours = next.to_string();
            }
            Message::StepEditHours(delta) => {
                let cur = self.edit_hours.trim().parse::<i32>().unwrap_or(1);
                let next = (cur + delta).clamp(1, 999);
                self.edit_hours = next.to_string();
            }
            Message::StartDragIssue(id, origin) => {
                self.dragging_issue_id = Some(id);
                self.drag_origin_status = Some(origin);
                self.drag_hover_status = Some(origin);
            }
            Message::DragHoverColumn(status) => {
                if self.dragging_issue_id.is_some() {
                    self.drag_hover_status = Some(status);
                }
            }
            Message::DropIssue => {
                if let Some(id) = self.dragging_issue_id.take() {
                    let origin = self.drag_origin_status.take();
                    let target = self.drag_hover_status.take();
                    match (origin, target) {
                        (Some(o), Some(t)) if o != t => {
                            let _ = self.update(Message::MoveIssue(id, t));
                        }
                        _ => {
                            let _ = self.update(Message::OpenIssue(id));
                        }
                    }
                }
            }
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
                    let desc = self.new_issue_desc.trim().to_string();
                    let (gh_num, gh_url) = if let Some(repo) = self.active_repo_path() {
                        if GitService::has_github_remote(&repo) {
                            match GitService::create_github_issue(&repo, &title, &desc) {
                                Ok((num, url)) => {
                                    self.sync_toast =
                                        Some(format!("Created {id} & synced to GitHub #{num}"));
                                    (Some(num), Some(url))
                                }
                                Err(e) => {
                                    self.sync_toast = Some(format!(
                                        "Created {id} locally (GitHub sync skipped: {e})"
                                    ));
                                    (None, None)
                                }
                            }
                        } else {
                            (None, None)
                        }
                    } else {
                        (None, None)
                    };

                    let issue = Issue {
                        id: id.clone(),
                        project_id: self.active_project_id.clone(),
                        sprint_id,
                        title: title.clone(),
                        description: desc,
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
                        github_issue_number: gh_num,
                        github_url: gh_url,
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
                self.project_menu_open = false;
                self.command_query.clear();
            }
            Message::CommandQueryChanged(q) => self.command_query = q,
            Message::ToggleProjectMenu => {
                self.project_menu_open = !self.project_menu_open;
                if self.project_menu_open {
                    self.menu_anim_t = 0.0;
                }
            }
            Message::HoverRail(idx) => {
                self.hovered_rail = idx;
            }
            Message::ToggleTheme => {
                self.dark_glass = !self.dark_glass;
                media::save_dark_theme_pref(self.dark_glass);
            }
            Message::SetLanguage(lang) => {
                self.language = lang;
            }
            Message::OpenTutorial => {
                self.tutorial_step = Some(0);
                self.command_palette_open = false;
                self.sync_tutorial_route(0);
            }
            Message::TutorialNext => {
                let total = tutorial_steps(self.language).len();
                if let Some(step) = self.tutorial_step {
                    if step + 1 >= total {
                        self.tutorial_step = None;
                        self.sync_tutorial_route(0);
                    } else {
                        let next = step + 1;
                        self.tutorial_step = Some(next);
                        self.sync_tutorial_route(next);
                    }
                }
            }
            Message::TutorialPrev => {
                if let Some(step) = self.tutorial_step {
                    let prev = step.saturating_sub(1);
                    self.tutorial_step = Some(prev);
                    self.sync_tutorial_route(prev);
                }
            }
            Message::CloseTutorial => {
                self.tutorial_step = None;
            }
            Message::SelectGuideChapter(idx) => {
                self.guide_chapter = idx;
            }
            Message::ToggleFocusMode => {
                self.focus_mode = !self.focus_mode;
            }
            Message::IssueSearchChanged(q) => self.issue_search = q,
            Message::SetPriorityFilter(p) => self.issue_priority_filter = p,
            Message::StartEditIssue => {
                if let Some(id) = &self.selected_issue_id {
                    if let Some(issue) = self.issues.iter().find(|i| &i.id == id) {
                        self.edit_title = issue.title.clone();
                        self.edit_desc = issue.description.clone();
                        self.edit_hours = issue.estimate_hours.to_string();
                        self.editing_issue = true;
                    }
                }
            }
            Message::CancelEditIssue => self.editing_issue = false,
            Message::EditTitleChanged(v) => self.edit_title = v,
            Message::EditDescChanged(v) => self.edit_desc = v,
            Message::EditHoursChanged(v) => self.edit_hours = v,
            Message::SaveEditIssue => {
                if let Some(id) = self.selected_issue_id.clone() {
                    if let Ok(mut issue) = self.storage.get_issue(&id) {
                        let t = self.edit_title.trim();
                        if !t.is_empty() {
                            issue.title = t.to_string();
                        }
                        issue.description = self.edit_desc.trim().to_string();
                        if let Ok(h) = self.edit_hours.trim().parse::<u32>() {
                            issue.estimate_hours = h;
                        }
                        if self.storage.upsert_issue(&issue).is_ok() {
                            self.editing_issue = false;
                            self.reload_project_data();
                        }
                    }
                }
            }
            Message::NewCriterionChanged(v) => self.new_criterion_input = v,
            Message::AddCriterion(issue_id) => {
                let text_val = self.new_criterion_input.trim().to_string();
                if !text_val.is_empty() {
                    if let Ok(mut issue) = self.storage.get_issue(&issue_id) {
                        issue.criteria.push(AcceptanceCriterion {
                            id: uuid::Uuid::new_v4().to_string(),
                            text: text_val,
                            completed: false,
                        });
                        if self.storage.upsert_issue(&issue).is_ok() {
                            self.new_criterion_input.clear();
                            self.reload_project_data();
                        }
                    }
                }
            }
            Message::NewCommentChanged(v) => self.new_comment_input = v,
            Message::AddComment(issue_id) => {
                let body = self.new_comment_input.trim().to_string();
                if !body.is_empty() && self.storage.add_comment(&issue_id, "You", body).is_ok() {
                    self.new_comment_input.clear();
                    self.issue_comments = self.storage.list_comments(&issue_id).unwrap_or_default();
                }
            }
            Message::NewLabelChanged(v) => self.new_label_input = v,
            Message::AddLabel(issue_id) => {
                let lbl = self.new_label_input.trim().to_string();
                if !lbl.is_empty() {
                    if let Ok(mut issue) = self.storage.get_issue(&issue_id) {
                        if !issue.labels.contains(&lbl) {
                            issue.labels.push(lbl);
                            let _ = self.storage.upsert_issue(&issue);
                            self.reload_project_data();
                        }
                        self.new_label_input.clear();
                    }
                }
            }
            Message::AddPresetLabel(issue_id, label) => {
                if let Ok(mut issue) = self.storage.get_issue(&issue_id) {
                    let lbl = label.to_string();
                    if !issue.labels.contains(&lbl) {
                        issue.labels.push(lbl);
                        let _ = self.storage.upsert_issue(&issue);
                        self.reload_project_data();
                    }
                }
            }
            Message::RemoveLabel(issue_id, label) => {
                if let Ok(mut issue) = self.storage.get_issue(&issue_id) {
                    issue.labels.retain(|l| l != &label);
                    let _ = self.storage.upsert_issue(&issue);
                    self.reload_project_data();
                }
            }
            Message::DeleteIssue(issue_id) => {
                if self.storage.delete_issue(&issue_id).is_ok() {
                    self.selected_issue_id = None;
                    self.focus_mode = false;
                    self.editing_issue = false;
                    self.reload_project_data();
                }
            }
            Message::NewSprintNameChanged(v) => self.new_sprint_name = v,
            Message::NewSprintGoalChanged(v) => self.new_sprint_goal = v,
            Message::CreateSprint => {
                let name = self.new_sprint_name.trim().to_string();
                if !name.is_empty() {
                    let sprint = Sprint {
                        id: format!("sprint-{}", uuid::Uuid::new_v4()),
                        project_id: self.active_project_id.clone(),
                        name,
                        date_range: "2 weeks".into(),
                        goal: self.new_sprint_goal.trim().to_string(),
                        active: false,
                    };
                    if self.storage.upsert_sprint(&sprint).is_ok() {
                        self.new_sprint_name.clear();
                        self.new_sprint_goal.clear();
                        self.reload_project_data();
                    }
                }
            }
            Message::ActivateSprint(sprint_id) => {
                if self
                    .storage
                    .set_active_sprint(&self.active_project_id, &sprint_id)
                    .is_ok()
                {
                    self.reload_project_data();
                }
            }
            Message::SyncGitHubIssues => {
                if let Some(repo) = self.active_repo_path() {
                    match GitService::list_github_issues(&repo) {
                        Ok(gh_issues) => {
                            let existing_nums: std::collections::HashSet<u64> = self
                                .issues
                                .iter()
                                .filter_map(|i| i.github_issue_number)
                                .collect();
                            let prefix = self
                                .active_project()
                                .map(|p| p.key.clone())
                                .unwrap_or_else(|| "GH".into());
                            let mut imported = 0usize;
                            for gi in gh_issues {
                                if existing_nums.contains(&gi.number) {
                                    continue;
                                }
                                let id = format!("{prefix}-GH{}", gi.number);
                                let status = if gi.state.eq_ignore_ascii_case("CLOSED") {
                                    IssueStatus::Done
                                } else {
                                    IssueStatus::Todo
                                };
                                let issue = Issue {
                                    id,
                                    project_id: self.active_project_id.clone(),
                                    sprint_id: self.active_sprint().map(|s| s.id.clone()),
                                    title: gi.title,
                                    description: gi.body,
                                    status,
                                    priority: Priority::Medium,
                                    difficulty: Difficulty::Medium,
                                    estimate_hours: 3,
                                    assignee: "You".into(),
                                    epic: None,
                                    branch: None,
                                    agent: None,
                                    labels: gi.labels,
                                    criteria: vec![],
                                    github_issue_number: Some(gi.number),
                                    github_url: Some(gi.url),
                                };
                                if self.storage.upsert_issue(&issue).is_ok() {
                                    imported += 1;
                                }
                            }
                            self.sync_toast = Some(format!(
                                "GitHub sync complete: {imported} new issue(s) imported."
                            ));
                            self.reload_project_data();
                        }
                        Err(e) => {
                            self.sync_toast = Some(format!("GitHub sync failed: {e}"));
                        }
                    }
                } else {
                    self.sync_toast =
                        Some("Attach a local GitHub repository in Git > Changes first.".into());
                }
            }
            Message::OpenNewProject => {
                self.new_project_name.clear();
                self.new_project_key.clear();
                self.new_project_repo.clear();
                self.new_project_open = true;
                self.project_menu_open = false;
                self.command_palette_open = false;
            }
            Message::DeleteProject(id) => {
                if self.projects.len() > 1 && self.storage.delete_project(&id).is_ok() {
                    self.projects = self.storage.list_projects(None).unwrap_or_default();
                    if self.active_project_id == id {
                        if let Some(first) = self.projects.first() {
                            self.active_project_id = first.id.clone();
                        }
                    }
                    self.watcher = None;
                    self.sync_toast = None;
                    self.git_toast = None;
                    self.repo_path_input = self
                        .active_project()
                        .and_then(|p| p.repo_path.clone())
                        .unwrap_or_default();
                    self.refresh_real_git();
                    self.reload_project_data();
                }
            }
            Message::DismissToasts => {
                self.sync_toast = None;
                self.git_toast = None;
            }
            Message::NewProjectNameChanged(v) => self.new_project_name = v,
            Message::NewProjectKeyChanged(v) => self.new_project_key = v,
            Message::NewProjectRepoChanged(v) => self.new_project_repo = v,
            Message::SubmitNewProject => {
                let name = self.new_project_name.trim().to_string();
                if !name.is_empty() {
                    let key = if self.new_project_key.trim().is_empty() {
                        name.chars()
                            .filter(|c| c.is_ascii_alphabetic())
                            .take(3)
                            .collect::<String>()
                            .to_uppercase()
                    } else {
                        self.new_project_key.trim().to_uppercase()
                    };
                    let slug = name.to_lowercase().replace(' ', "-");
                    let id = format!("proj-{}", uuid::Uuid::new_v4());
                    let repo_path = if self.new_project_repo.trim().is_empty() {
                        None
                    } else {
                        Some(self.new_project_repo.trim().to_string())
                    };
                    let project = Project {
                        id: id.clone(),
                        workspace_id: self
                            .workspaces
                            .first()
                            .map(|w| w.id.clone())
                            .unwrap_or_else(|| "ws-personal".into()),
                        key: if key.is_empty() { "PRJ".into() } else { key },
                        name: name.clone(),
                        slug,
                        description: format!("Local project workspace for {name}."),
                        repo_path: repo_path.clone(),
                        default_branch: "main".into(),
                        active_sprint_id: None,
                    };
                    if self.storage.upsert_project(&project).is_ok() {
                        self.projects = self.storage.list_projects(None).unwrap_or_default();
                        self.active_project_id = id;
                        self.watcher = None;
                        self.sync_toast = None;
                        self.git_toast = None;
                        self.repo_path_input = repo_path.unwrap_or_default();
                        self.refresh_real_git();
                        self.new_project_open = false;
                        self.route = SidebarRoute::ProjectDetail;
                        self.project_tab = ProjectTab::Overview;
                        self.reload_project_data();
                    }
                }
            }
            Message::SelectGitSubTab(t) => {
                self.git_sub_tab = t;
                if self.using_real_repo && t == GitSubTab::PullRequests {
                    let path = PathBuf::from(self.repo_path_input.trim());
                    self.pull_requests = GitService::list_pull_requests(&path);
                }
            }
            Message::SwitchBranch(b) => {
                if self.using_real_repo {
                    let repo = PathBuf::from(self.repo_path_input.trim());
                    match GitService::switch_branch(&repo, &b) {
                        Ok(_) => {
                            self.git_toast = Some(format!("Switched to branch {b}"));
                            self.refresh_real_git();
                        }
                        Err(e) => self.git_toast = Some(e.to_string()),
                    }
                } else {
                    self.repo_status.branch = b.clone();
                    self.git_toast = Some(format!("Switched to {b} (demo mode)"));
                }
            }
            Message::NewBranchChanged(v) => self.new_branch_input = v,
            Message::CreateBranch => {
                let name = self.new_branch_input.trim().to_string();
                if !name.is_empty() {
                    if self.using_real_repo {
                        let repo = PathBuf::from(self.repo_path_input.trim());
                        match GitService::create_branch(&repo, &name) {
                            Ok(_) => {
                                self.new_branch_input.clear();
                                self.git_toast = Some(format!("Created & switched to {name}"));
                                self.refresh_real_git();
                            }
                            Err(e) => self.git_toast = Some(e.to_string()),
                        }
                    } else {
                        self.repo_status.branches.push(name.clone());
                        self.repo_status.branch = name.clone();
                        self.new_branch_input.clear();
                        self.git_toast = Some(format!("Created branch {name} (demo mode)"));
                    }
                }
            }
            Message::LiveTick => {
                if let Some(w) = &self.watcher {
                    if w.poll_changed() {
                        self.refresh_real_git();
                    }
                }
                // Keep MCP audit log & approvals live-synced from SQLite
                self.approvals = self.storage.list_approvals().unwrap_or_default();
                self.audit_log = self.storage.list_audit_log(30).unwrap_or_default();
            }
            Message::AnimTick => {
                self.float_phase = self.float_started.elapsed().as_secs_f32();
                if self.splash_t < 1.0 {
                    self.splash_elapsed = self.splash_started.elapsed().as_secs_f32();
                    self.splash_t = (self.splash_elapsed / media::SPLASH_TOTAL_SECS).min(1.0);
                    if self.splash_t >= 1.0 {
                        self.anim_t = 0.0;
                        self.media.release_splash_frames();
                    }
                    return Task::none();
                }
                self.anim_t = (self.anim_t + 0.065).min(1.0);
                if self.project_menu_open {
                    self.menu_anim_t = (self.menu_anim_t + 0.11).min(1.0);
                }
                for (i, val) in self.rail_hover_t.iter_mut().enumerate() {
                    let target = if self.hovered_rail == Some(i) { 1.0 } else { 0.0 };
                    *val += (target - *val) * 0.28;
                    if (*val - target).abs() < 0.01 {
                        *val = target;
                    }
                }
            }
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
                // Pre-push gate: run all enabled required checks before pushing!
                let repo = if !self.repo_path_input.trim().is_empty() {
                    PathBuf::from(self.repo_path_input.trim())
                } else {
                    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
                };

                let mut failed_names = Vec::new();
                for chk in &mut self.pre_push_checks {
                    if chk.enabled && chk.required_before_push {
                        let (ok, out) = GitService::run_shell_check(&repo, &chk.command);
                        chk.last_status = if ok {
                            CheckStatus::Passed
                        } else {
                            CheckStatus::Failed
                        };
                        chk.last_output = out;
                        let _ = self.storage.upsert_check(chk);
                        if !ok {
                            failed_names.push(chk.name.clone());
                        }
                    }
                }

                if !failed_names.is_empty() {
                    self.git_toast = Some(format!(
                        "Push blocked — required check(s) failed: {}",
                        failed_names.join(", ")
                    ));
                    self.git_sub_tab = GitSubTab::Checks;
                } else if self.using_real_repo {
                    match GitService::push(&repo) {
                        Ok(_) => self.git_toast = Some("All required checks passed. Pushed to remote!".into()),
                        Err(e) => self.git_toast = Some(e.to_string()),
                    }
                } else {
                    self.git_toast = Some("All required checks passed! Pushed (demo mode).".into());
                }
            }
            Message::ResolveConflict(file_path, strategy) => {
                if self.using_real_repo {
                    let repo = PathBuf::from(self.repo_path_input.trim());
                    match GitService::resolve_conflict(&repo, &file_path, strategy) {
                        Ok(_) => {
                            self.git_toast = Some(format!("Resolved conflict in {file_path} ({strategy:?})"));
                            self.refresh_real_git();
                        }
                        Err(e) => self.git_toast = Some(e.to_string()),
                    }
                }
            }
            Message::NewCheckNameChanged(v) => self.new_check_name = v,
            Message::NewCheckCmdChanged(v) => self.new_check_cmd = v,
            Message::AddCustomCheck => {
                let name = self.new_check_name.trim().to_string();
                let cmd = self.new_check_cmd.trim().to_string();
                if !name.is_empty() && !cmd.is_empty() {
                    let chk = PrePushCheck {
                        id: format!("chk-{}", uuid::Uuid::new_v4()),
                        project_id: self.active_project_id.clone(),
                        name,
                        command: cmd,
                        enabled: true,
                        required_before_push: true,
                        last_status: CheckStatus::Idle,
                        last_output: String::new(),
                    };
                    if self.storage.upsert_check(&chk).is_ok() {
                        self.new_check_name.clear();
                        self.new_check_cmd.clear();
                        self.reload_project_data();
                    }
                }
            }
            Message::AddPresetCheck(name, cmd) => {
                let chk = PrePushCheck {
                    id: format!("chk-{}", uuid::Uuid::new_v4()),
                    project_id: self.active_project_id.clone(),
                    name: name.into(),
                    command: cmd.into(),
                    enabled: true,
                    required_before_push: true,
                    last_status: CheckStatus::Idle,
                    last_output: String::new(),
                };
                if self.storage.upsert_check(&chk).is_ok() {
                    self.reload_project_data();
                }
            }
            Message::ToggleCheckEnabled(id) => {
                if let Some(chk) = self.pre_push_checks.iter_mut().find(|c| c.id == id) {
                    chk.enabled = !chk.enabled;
                    let _ = self.storage.upsert_check(chk);
                }
            }
            Message::ToggleCheckRequired(id) => {
                if let Some(chk) = self.pre_push_checks.iter_mut().find(|c| c.id == id) {
                    chk.required_before_push = !chk.required_before_push;
                    let _ = self.storage.upsert_check(chk);
                }
            }
            Message::DeleteCheck(id) => {
                let _ = self.storage.delete_check(&id);
                self.reload_project_data();
            }
            Message::RunSingleCheck(id) => {
                let repo = if !self.repo_path_input.trim().is_empty() {
                    PathBuf::from(self.repo_path_input.trim())
                } else {
                    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
                };
                if let Some(chk) = self.pre_push_checks.iter_mut().find(|c| c.id == id) {
                    let (ok, out) = GitService::run_shell_check(&repo, &chk.command);
                    chk.last_status = if ok {
                        CheckStatus::Passed
                    } else {
                        CheckStatus::Failed
                    };
                    chk.last_output = out;
                    let _ = self.storage.upsert_check(chk);
                }
            }
            Message::RunAllChecks => {
                let repo = if !self.repo_path_input.trim().is_empty() {
                    PathBuf::from(self.repo_path_input.trim())
                } else {
                    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
                };
                for chk in &mut self.pre_push_checks {
                    if chk.enabled {
                        let (ok, out) = GitService::run_shell_check(&repo, &chk.command);
                        chk.last_status = if ok {
                            CheckStatus::Passed
                        } else {
                            CheckStatus::Failed
                        };
                        chk.last_output = out;
                        let _ = self.storage.upsert_check(chk);
                    }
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
                        github_issue_number: None,
                        github_url: None,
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
        if self.splash_t < 1.0 {
            return self.view_splash_screen();
        }
        let s = strings(self.language);
        let sidebar = self.view_floating_rail();
        let topbar = self.view_topbar(&s);

        let main_body: Element<'_, Message> = match self.route {
            SidebarRoute::ProjectDetail => {
                if let Some(issue_id) = &self.selected_issue_id {
                    self.view_project_frame(views::issue_detail::view_issue_detail(self, issue_id))
                } else {
                    match self.project_tab {
                        ProjectTab::Overview => views::overview::view_overview(self, &s),
                        ProjectTab::Board => {
                            self.view_project_frame(views::board::view_board(self))
                        }
                        ProjectTab::Issues => {
                            self.view_project_frame(views::board::view_issues_list(self))
                        }
                        ProjectTab::Git => {
                            self.view_project_frame(views::git_workspace::view_git_workspace(self))
                        }
                        ProjectTab::Sprints => {
                            self.view_project_frame(views::secondary::view_sprints(self))
                        }
                        ProjectTab::Docs => {
                            self.view_project_frame(views::secondary::view_docs(self))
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
            SidebarRoute::Guide => views::secondary::view_guide(self, &s),
            SidebarRoute::Settings => views::secondary::view_settings(self, &s),
        };

        let eased_in = 1.0 - (1.0 - self.anim_t).powi(3);
        let top_pad = 20.0 + (1.0 - eased_in) * 14.0;

        let right_pane = column![
            topbar,
            container(
                scrollable(
                    container(main_body)
                        .width(Length::Fill)
                        .padding(iced::Padding {
                            top: top_pad,
                            right: 32.0,
                            bottom: 24.0,
                            left: 32.0,
                        })
                )
                .style(ds::modern_scrollbar)
                .width(Length::Fill)
                .height(Length::Fill)
            )
            .width(Length::Fill)
            .height(Length::Fill),
        ]
        .width(Length::Fill)
        .height(Length::Fill);

        if self.focus_mode {
            if let Some(issue_id) = &self.selected_issue_id {
                return container(
                    scrollable(views::issue_detail::view_focus_mode(self, issue_id))
                        .style(ds::modern_scrollbar)
                        .height(Length::Fill),
                )
                .width(Length::Fill)
                .height(Length::Fill)
                .padding([36, 80])
                .style(ds::aurora_canvas_style(self.dark_glass))
                .into();
            }
        }

        let base = container(row![sidebar, right_pane])
            .width(Length::Fill)
            .height(Length::Fill)
            .style(ds::aurora_canvas_style(self.dark_glass));

        if let Some(step) = self.tutorial_step {
            stack![base, self.view_tutorial_modal(step, &s)].into()
        } else if self.project_menu_open {
            stack![base, self.view_project_dropdown(&s)].into()
        } else if self.command_palette_open {
            stack![base, self.view_command_palette()].into()
        } else if self.new_issue_open {
            stack![base, self.view_new_issue_modal()].into()
        } else if self.new_project_open {
            stack![base, self.view_new_project_modal()].into()
        } else {
            base.into()
        }
    }

    /// Theme-aware Blender MP4 boot splash screen playing 2 full loops with synchronized typewriter title.
    fn view_splash_screen(&self) -> Element<'_, Message> {
        let frame_handle = self.media.splash_frame(self.splash_elapsed);

        let video_bg = image(frame_handle)
            .width(Length::Fill)
            .height(Length::Fill)
            .content_fit(ContentFit::Cover);

        // Typewriter effect for "Naxios" synchronized with the MP4 opening
        const TITLE: &str = "Naxios";
        let type_start = 0.28_f32;
        let char_step = 0.24_f32;
        let typed_chars = if self.splash_elapsed < type_start {
            0
        } else {
            (((self.splash_elapsed - type_start) / char_step) as usize + 1).min(TITLE.len())
        };
        let typed_str = &TITLE[..typed_chars];
        let show_cursor = ((self.splash_elapsed * 2.6) as usize) % 2 == 0
            || typed_chars < TITLE.len();

        let title_color = if self.dark_glass {
            Color::from_rgb(0.96, 0.97, 1.0)
        } else {
            Color::from_rgb(0.11, 0.10, 0.24)
        };
        let caret_color = if self.dark_glass {
            Color::from_rgb(0.58, 0.78, 1.0)
        } else {
            Color::from_rgb(0.45, 0.35, 0.88)
        };
        let sub_color = if self.dark_glass {
            Color::from_rgba(0.84, 0.88, 0.98, 0.75)
        } else {
            Color::from_rgba(0.22, 0.20, 0.38, 0.78)
        };

        let mut title_row = row![
            text(typed_str)
                .size(46)
                .font(bold_font())
                .color(title_color),
        ]
        .spacing(3)
        .align_y(Alignment::Center);

        if show_cursor {
            title_row = title_row.push(
                container(horizontal_space())
                    .width(3)
                    .height(38)
                    .style(move |_t| container::Style {
                        background: Some(caret_color.into()),
                        border: iced::Border {
                            radius: 2.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
            );
        }

        let bar_filled = ((self.splash_t * 210.0) as u16).max(6);
        let subtitle = if typed_chars >= TITLE.len() {
            "Local-First Engineering Workspace"
        } else {
            " "
        };

        let overlay = container(
            column![
                title_row,
                text(subtitle).size(13).color(sub_color),
                container(
                    container(horizontal_space())
                        .width(Length::Fixed(bar_filled as f32))
                        .height(3)
                        .style(ds::segment_done_style)
                )
                .width(Length::Fixed(210.0))
                .height(3)
                .style(ds::segment_todo_style),
            ]
            .spacing(12)
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(iced::Padding {
            top: 0.0,
            right: 0.0,
            bottom: 64.0,
            left: 0.0,
        })
        .align_x(Alignment::Center)
        .align_y(Alignment::End);

        stack![video_bg, overlay]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    /// Ultra-slim floating glass icon rail — Workspace-level destinations ONLY (zero duplication with top bar).
    fn view_floating_rail(&self) -> Element<'_, Message> {
        let is_projects = self.route == SidebarRoute::Projects
            || self.route == SidebarRoute::ProjectDetail;
        let is_inbox = self.route == SidebarRoute::Inbox;
        let is_mcp = self.route == SidebarRoute::McpAgents;
        let is_guide = self.route == SidebarRoute::Guide;
        let is_settings = self.route == SidebarRoute::Settings;

        let rail_pill = container(
            column![
                self.rail_btn(0, icons::FOLDER, is_projects, Message::SelectRoute(SidebarRoute::Projects)),
                self.rail_btn(1, icons::INBOX, is_inbox, Message::SelectRoute(SidebarRoute::Inbox)),
                self.rail_btn(2, icons::PLUG, is_mcp, Message::SelectRoute(SidebarRoute::McpAgents)),
                self.rail_btn(3, icons::BOOK_OPEN, is_guide, Message::SelectRoute(SidebarRoute::Guide)),
            ]
            .spacing(10)
            .align_x(Alignment::Center),
        )
        .padding([10, 8])
        .style(ds::floating_rail_style);

        // Standalone Settings button (NO button-inside-a-button wrapper!)
        let bottom_settings = self.rail_btn(
            4,
            icons::SETTINGS,
            is_settings,
            Message::SelectRoute(SidebarRoute::Settings),
        );

        // Floating 3D Blender glass cube logo with continuous smooth levitation & breathing caustic shadow
        let wave = (self.float_phase * 2.2).sin(); // -1.0..1.0
        let bob_top = 4.5 + wave * 4.0;
        let shadow_w = 24.0 + wave * 4.5;
        let shadow_alpha = if self.dark_glass {
            0.28 + wave * 0.08
        } else {
            0.18 + wave * 0.06
        };
        let shadow_color = if self.dark_glass {
            Color::from_rgba(0.42, 0.68, 1.0, shadow_alpha)
        } else {
            Color::from_rgba(0.45, 0.35, 0.88, shadow_alpha)
        };

        let floating_logo = button(
            container(
                column![
                    container(
                        image(self.media.logo_cube(self.dark_glass))
                            .width(42)
                            .height(42)
                            .content_fit(ContentFit::Contain),
                    )
                    .padding(iced::Padding {
                        top: bob_top,
                        right: 0.0,
                        bottom: 0.0,
                        left: 0.0,
                    }),
                    vertical_space(),
                    container(horizontal_space())
                        .width(Length::Fixed(shadow_w))
                        .height(4)
                        .style(move |_t| container::Style {
                            background: Some(shadow_color.into()),
                            border: iced::Border {
                                radius: 999.0.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        }),
                ]
                .align_x(Alignment::Center),
            )
            .width(50)
            .height(56)
            .align_x(Alignment::Center),
        )
        .padding(0)
        .style(ds::plain_button)
        .on_press(Message::SelectProjectTab(ProjectTab::Overview));

        container(
            column![
                floating_logo,
                vertical_space(),
                rail_pill,
                vertical_space(),
                bottom_settings,
            ]
            .align_x(Alignment::Center),
        )
        .width(86)
        .height(Length::Fill)
        .padding(iced::Padding {
            top: 8.0,
            right: 12.0,
            bottom: 22.0,
            left: 12.0,
        })
        .align_x(Alignment::Center)
        .into()
    }

    fn rail_btn(
        &self,
        slot: usize,
        svg_src: &'static str,
        active: bool,
        msg: Message,
    ) -> Element<'_, Message> {
        let c = self.colors();
        let hover_t = self.rail_hover_t.get(slot).copied().unwrap_or(0.0);
        let nudge_x = hover_t * 3.0;
        let icon_color = if active {
            c.accent_text
        } else {
            c.text_primary
        };
        let btn = button(icons::icon(svg_src, 17.0, icon_color))
            .width(40)
            .height(40)
            .padding(11)
            .style(ds::rail_icon_button(active))
            .on_press(msg);

        mouse_area(
            container(btn).padding(iced::Padding {
                top: 0.0,
                right: 0.0,
                bottom: 0.0,
                left: nudge_x,
            }),
        )
        .on_enter(Message::HoverRail(Some(slot)))
        .on_exit(Message::HoverRail(None))
        .into()
    }

    /// Minimalist centered top navigation bar — Airy text+chevron project dropdown trigger (left) + Project tabs (center) + Utilities (right).
    fn view_topbar(&self, s: &Strings) -> Element<'_, Message> {
        let c = self.colors();
        let project_name = self
            .active_project()
            .map(|p| p.name.as_str())
            .unwrap_or("Panier Futé");

        // Airy borderless dropdown trigger: just project title + subtle chevron (no clunky box!)
        let project_switcher = button(
            row![
                text(project_name)
                    .size(15)
                    .font(bold_font())
                    .color(c.text_primary),
                icons::icon(icons::CHEVRON_DOWN, 14.0, c.text_muted),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([6, 8])
        .style(ds::plain_button)
        .on_press(Message::ToggleProjectMenu);

        let nav_items: [(&str, bool, Message); 5] = [
            (
                s.nav_overview,
                self.route == SidebarRoute::ProjectDetail
                    && self.project_tab == ProjectTab::Overview
                    && self.selected_issue_id.is_none(),
                Message::SelectProjectTab(ProjectTab::Overview),
            ),
            (
                s.nav_board,
                self.route == SidebarRoute::ProjectDetail && self.project_tab == ProjectTab::Board,
                Message::SelectProjectTab(ProjectTab::Board),
            ),
            (
                s.nav_issues,
                self.route == SidebarRoute::ProjectDetail
                    && (self.project_tab == ProjectTab::Issues || self.selected_issue_id.is_some()),
                Message::SelectProjectTab(ProjectTab::Issues),
            ),
            (
                s.nav_sprints,
                self.route == SidebarRoute::ProjectDetail && self.project_tab == ProjectTab::Sprints,
                Message::SelectProjectTab(ProjectTab::Sprints),
            ),
            (
                s.nav_git,
                self.route == SidebarRoute::ProjectDetail && self.project_tab == ProjectTab::Git,
                Message::SelectProjectTab(ProjectTab::Git),
            ),
        ];

        let mut center_nav = row![].spacing(28).align_y(Alignment::Center);
        for (label, active, msg) in nav_items {
            center_nav = center_nav.push(
                button(
                    text(label)
                        .size(14)
                        .font(if active { bold_font() } else { Font::DEFAULT }),
                )
                .padding([4, 2])
                .style(ds::tab_button(active))
                .on_press(msg),
            );
        }

        // Right floating glass pill: Search + Tutorial (?) + Language cycle
        let next_lang = match self.language {
            Language::Fr => Language::De,
            Language::De => Language::En,
            Language::En => Language::Fr,
        };

        let right_pill = container(
            row![
                button(
                    row![
                        icons::icon(icons::SEARCH, 14.0, c.text_primary),
                        text("Ctrl K").size(11).color(c.text_secondary),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                )
                .padding([6, 10])
                .style(ds::plain_button)
                .on_press(Message::ToggleCommandPalette),
                button(icons::icon(icons::HELP_CIRCLE, 15.0, c.text_primary))
                    .padding([6, 8])
                    .style(ds::plain_button)
                    .on_press(Message::OpenTutorial),
                button(
                    text(self.language.code())
                        .size(11)
                        .font(bold_font())
                        .color(c.text_primary)
                )
                .padding([6, 10])
                .style(ds::plain_button)
                .on_press(Message::SetLanguage(next_lang)),
            ]
            .spacing(2)
            .align_y(Alignment::Center),
        )
        .padding([3, 6])
        .style(ds::glass_pill_style);

        column![
            row![
                project_switcher,
                horizontal_space(),
                center_nav,
                horizontal_space(),
                right_pill,
            ]
            .padding([16, 32])
            .align_y(Alignment::Center),
            container(horizontal_space())
                .height(1)
                .width(Length::Fill)
                .style(ds::divider_style),
        ]
        .into()
    }

    /// Sleek animated floating dropdown menu for switching or creating projects (inspired by user's reference).
    fn view_project_dropdown<'a>(&'a self, s: &Strings) -> Element<'a, Message> {
        let c = self.colors();
        let eased = 1.0 - (1.0 - self.menu_anim_t).powi(3);
        let top_offset = 54.0 + (1.0 - eased) * 14.0;

        let mut proj_items = column![
            text(s.nav_projects).size(11).color(c.text_muted),
        ]
        .spacing(6);

        for proj in &self.projects {
            let is_active = proj.id == self.active_project_id;
            proj_items = proj_items.push(
                button(
                    row![
                        text(&proj.name)
                            .size(16)
                            .font(if is_active { bold_font() } else { Font::DEFAULT })
                            .color(c.text_primary),
                        horizontal_space(),
                        if is_active {
                            Element::from(icons::icon(icons::DOT, 8.0, c.success))
                        } else {
                            Element::from(horizontal_space().width(0))
                        },
                    ]
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([7, 6])
                .style(ds::row_button(false))
                .on_press(Message::SelectProject(proj.id.clone())),
            );
        }

        let menu = container(
            column![
                proj_items,
                container(horizontal_space())
                    .height(1)
                    .width(Length::Fill)
                    .style(ds::divider_style),
                button(
                    row![
                        icons::icon(icons::FOLDER, 14.0, c.text_secondary),
                        text("Manage all projects")
                            .size(13)
                            .color(c.text_secondary),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center)
                )
                .width(Length::Fill)
                .padding([7, 6])
                .style(ds::row_button(false))
                .on_press(Message::SelectRoute(SidebarRoute::Projects)),
                button(text(format!("+ {}", s.new_project)).size(13).font(bold_font()))
                    .width(Length::Fill)
                    .padding([10, 16])
                    .style(ds::primary_button)
                    .on_press(Message::OpenNewProject),
            ]
            .spacing(12),
        )
        .width(270)
        .padding(18)
        .style(ds::glass_modal_style);

        // Clicking outside closes the dropdown
        mouse_area(
            container(menu)
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(iced::Padding {
                    top: top_offset,
                    right: 0.0,
                    bottom: 0.0,
                    left: 112.0,
                }),
        )
        .on_press(Message::ToggleProjectMenu)
        .into()
    }

    fn view_tutorial_modal<'a>(&'a self, step: usize, s: &Strings) -> Element<'a, Message> {
        let c = self.colors();
        let steps = tutorial_steps(self.language);
        let total = steps.len();
        let idx = step.min(total.saturating_sub(1));
        let current = &steps[idx];
        let is_last = idx + 1 == total;

        let mut dots = row![].spacing(5).align_y(Alignment::Center);
        for i in 0..total {
            dots = dots.push(
                container(horizontal_space())
                    .width(if i == idx { 20 } else { 6 })
                    .height(6)
                    .style(if i == idx {
                        ds::segment_done_style
                    } else {
                        ds::segment_todo_style
                    }),
            );
        }

        let modal = container(
            column![
                row![
                    icons::brand_logo(26.0),
                    text(format!("{} / {total}", idx + 1))
                        .size(12)
                        .font(Font::MONOSPACE)
                        .color(c.text_muted),
                    horizontal_space(),
                    button(text(s.tut_skip).size(12).color(c.text_muted))
                        .padding([4, 8])
                        .style(ds::plain_button)
                        .on_press(Message::CloseTutorial),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
                text(current.title)
                    .size(20)
                    .font(bold_font())
                    .color(c.text_primary),
                text(current.body)
                    .size(13)
                    .color(c.text_secondary),
                container(
                    text(current.tip)
                        .size(12)
                        .color(c.text_primary)
                )
                .padding([10, 14])
                .width(Length::Fill)
                .style(ds::elevated_box_style),
                row![
                    dots,
                    horizontal_space(),
                    if idx > 0 {
                        Element::from(
                            button(text(s.tut_prev).size(13))
                                .padding([8, 16])
                                .style(ds::secondary_button)
                                .on_press(Message::TutorialPrev),
                        )
                    } else {
                        Element::from(horizontal_space().width(0))
                    },
                    button(
                        text(if is_last { s.tut_finish } else { s.tut_next })
                            .size(13)
                            .font(bold_font())
                    )
                    .padding([8, 20])
                    .style(ds::primary_button)
                    .on_press(Message::TutorialNext),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            ]
            .spacing(14),
        )
        .width(640)
        .padding(24)
        .style(ds::glass_modal_style);

        // Anchor at bottom-center without a full-screen dark backdrop so the live page is clearly visible!
        container(modal)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding([20, 32])
            .align_x(Alignment::Center)
            .align_y(Alignment::End)
            .into()
    }

    fn view_project_frame<'a>(&'a self, content: Element<'a, Message>) -> Element<'a, Message> {
        let c = self.colors();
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
                    .padding([9, 16])
                    .style(ds::secondary_button)
                    .on_press(Message::GitFetch),
                button(text("Push").size(13).font(bold_font()))
                    .padding([9, 16])
                    .style(ds::secondary_button)
                    .on_press(Message::GitPush),
                button(text("Commit").size(13).font(bold_font()))
                    .padding([9, 18])
                    .style(ds::primary_button)
                    .on_press(Message::CommitChanges),
            ]
            .spacing(8)
            .into()
        } else if self.selected_issue_id.is_some() {
            row![
                button(
                    row![
                        icons::icon(icons::TARGET, 14.0, c.text_primary),
                        text("Focus").size(13).font(bold_font()),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                )
                .padding([9, 16])
                .style(ds::secondary_button)
                .on_press(Message::ToggleFocusMode),
                button(text(if self.editing_issue { "Cancel" } else { "Edit issue" }).size(13).font(bold_font()))
                    .padding([9, 16])
                    .style(ds::secondary_button)
                    .on_press(if self.editing_issue {
                        Message::CancelEditIssue
                    } else {
                        Message::StartEditIssue
                    }),
            ]
            .spacing(8)
            .into()
        } else {
            button(text("+ New issue").size(13).font(bold_font()))
                .padding([9, 18])
                .style(ds::primary_button)
                .on_press(Message::OpenNewIssue(IssueStatus::Backlog))
                .into()
        };

        let header = row![
            column![
                text(project_name)
                    .size(28)
                    .font(bold_font())
                    .color(c.text_primary),
                row![
                    icons::icon(icons::GIT_BRANCH, 13.0, c.text_muted),
                    text(project_slug)
                        .size(12)
                        .font(Font::MONOSPACE)
                        .color(c.text_muted),
                    text("·").size(12).color(c.text_muted),
                    text(sprint_name).size(12).color(c.text_muted),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            ]
            .spacing(4),
            horizontal_space(),
            right_action,
        ]
        .padding([8, 0])
        .align_y(Alignment::Center);

        column![
            header,
            container(content).padding([8, 0]),
        ]
        .spacing(8)
        .into()
    }

    fn view_command_palette(&self) -> Element<'_, Message> {
        let c = self.colors();
        let q = self.command_query.to_lowercase();
        let mut results = column![].spacing(4);

        let commands: Vec<(&str, &str, Message)> = vec![
            ("Go to Overview", "Project", Message::SelectProjectTab(ProjectTab::Overview)),
            ("Go to Kanban Board", "Project", Message::SelectProjectTab(ProjectTab::Board)),
            ("Go to Issues List", "Project", Message::SelectProjectTab(ProjectTab::Issues)),
            ("Go to Sprints", "Project", Message::SelectProjectTab(ProjectTab::Sprints)),
            ("Go to Git Workspace", "Git", Message::SelectProjectTab(ProjectTab::Git)),
            ("Go to MCP & Agents", "Workspace", Message::SelectRoute(SidebarRoute::McpAgents)),
            ("Go to Guide & Documentation", "Workspace", Message::SelectRoute(SidebarRoute::Guide)),
            ("Create new issue", "Action", Message::OpenNewIssue(IssueStatus::Backlog)),
            ("Toggle Light / Dark theme", "Settings", Message::ToggleTheme),
        ];

        for (label, cat, msg) in commands {
            if q.is_empty() || label.to_lowercase().contains(&q) || cat.to_lowercase().contains(&q)
            {
                results = results.push(
                    button(
                        row![
                            text(label).size(13).color(c.text_primary),
                            horizontal_space(),
                            text(cat).size(12).color(c.text_muted),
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
                                .color(c.text_muted),
                            text(&issue.title).size(13).color(c.text_primary),
                            horizontal_space(),
                            text(issue.status.label())
                                .size(12)
                                .color(c.text_muted),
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
                        .padding([10, 14])
                        .size(14)
                        .style(ds::input_style),
                    button(icons::icon(icons::CLOSE, 15.0, c.text_muted))
                        .padding([8, 10])
                        .style(ds::ghost_button)
                        .on_press(Message::CloseModals),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
                scrollable(
                    container(results).padding(iced::Padding {
                        top: 0.0,
                        right: 16.0,
                        bottom: 0.0,
                        left: 0.0,
                    })
                )
                .style(ds::modern_scrollbar)
                .height(Length::Fixed(300.0)),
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
        let c = self.colors();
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
                        .color(c.text_primary),
                    horizontal_space(),
                    button(icons::icon(icons::CLOSE, 14.0, c.text_muted))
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
                        text("Priority").size(12).color(c.text_muted),
                        prio_row,
                    ]
                    .spacing(6),
                    horizontal_space(),
                    column![
                        text("Estimate (h)").size(12).color(c.text_muted),
                        row![
                            button(icons::icon(icons::MINUS, 13.0, c.text_primary))
                                .padding([9, 10])
                                .style(ds::secondary_button)
                                .on_press(Message::StepNewIssueHours(-1)),
                            text_input("4", &self.new_issue_hours)
                                .on_input(Message::NewIssueHoursChanged)
                                .width(54)
                                .padding([8, 10])
                                .size(13)
                                .style(ds::input_style),
                            button(icons::icon(icons::PLUS, 13.0, c.text_primary))
                                .padding([9, 10])
                                .style(ds::secondary_button)
                                .on_press(Message::StepNewIssueHours(1)),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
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

    fn view_new_project_modal(&self) -> Element<'_, Message> {
        let c = self.colors();
        let modal = container(
            column![
                row![
                    text("New project")
                        .size(18)
                        .font(bold_font())
                        .color(c.text_primary),
                    horizontal_space(),
                    button(icons::icon(icons::CLOSE, 14.0, c.text_muted))
                        .padding([4, 8])
                        .style(ds::ghost_button)
                        .on_press(Message::CloseModals),
                ]
                .align_y(Alignment::Center),
                text_input("Project name (e.g. Naxios Mobile)", &self.new_project_name)
                    .on_input(Message::NewProjectNameChanged)
                    .padding(10)
                    .size(14)
                    .style(ds::input_style),
                text_input("Issue key prefix (e.g. NM)", &self.new_project_key)
                    .on_input(Message::NewProjectKeyChanged)
                    .padding(10)
                    .size(13)
                    .style(ds::input_style),
                text_input("Local Git repo path (optional)", &self.new_project_repo)
                    .on_input(Message::NewProjectRepoChanged)
                    .padding(10)
                    .size(13)
                    .style(ds::input_style),
                row![
                    horizontal_space(),
                    button(text("Cancel").size(13))
                        .padding([8, 16])
                        .style(ds::secondary_button)
                        .on_press(Message::CloseModals),
                    button(text("Create project").size(13).font(bold_font()))
                        .padding([8, 18])
                        .style(ds::primary_button)
                        .on_press(Message::SubmitNewProject),
                ]
                .spacing(10),
            ]
            .spacing(14),
        )
        .width(480)
        .padding(20)
        .style(ds::glass_modal_style);

        // Anchor at bottom-center without a full-screen dark backdrop so the live page is clearly visible!
        container(modal)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding([24, 32])
            .align_x(Alignment::Center)
            .align_y(Alignment::End)
            .into()
    }
}

pub fn bold_font() -> Font {
    Font {
        weight: iced::font::Weight::Bold,
        ..Font::DEFAULT
    }
}
