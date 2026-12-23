use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Workspace {
    pub id: String,
    pub name: String,
    pub avatar_letter: String,
    pub kind: WorkspaceKind,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum WorkspaceKind {
    Personal,
    Professional,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Project {
    pub id: String,
    pub workspace_id: String,
    pub key: String,
    pub name: String,
    pub slug: String,
    pub description: String,
    pub repo_path: Option<String>,
    pub default_branch: String,
    pub active_sprint_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Sprint {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub date_range: String,
    pub goal: String,
    pub active: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum IssueStatus {
    Backlog,
    Todo,
    InProgress,
    InReview,
    Done,
}

impl IssueStatus {
    pub const ALL: [IssueStatus; 5] = [
        IssueStatus::Backlog,
        IssueStatus::Todo,
        IssueStatus::InProgress,
        IssueStatus::InReview,
        IssueStatus::Done,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            IssueStatus::Backlog => "Backlog",
            IssueStatus::Todo => "To do",
            IssueStatus::InProgress => "In progress",
            IssueStatus::InReview => "In review",
            IssueStatus::Done => "Done",
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            IssueStatus::Backlog => "backlog",
            IssueStatus::Todo => "todo",
            IssueStatus::InProgress => "in_progress",
            IssueStatus::InReview => "in_review",
            IssueStatus::Done => "done",
        }
    }

    pub fn from_str_loose(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "backlog" => IssueStatus::Backlog,
            "todo" | "to do" | "to_do" => IssueStatus::Todo,
            "in_progress" | "in progress" | "inprogress" => IssueStatus::InProgress,
            "in_review" | "in review" | "inreview" => IssueStatus::InReview,
            "done" | "completed" => IssueStatus::Done,
            _ => IssueStatus::Backlog,
        }
    }

    pub fn next(&self) -> Self {
        match self {
            IssueStatus::Backlog => IssueStatus::Todo,
            IssueStatus::Todo => IssueStatus::InProgress,
            IssueStatus::InProgress => IssueStatus::InReview,
            IssueStatus::InReview => IssueStatus::Done,
            IssueStatus::Done => IssueStatus::Backlog,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Priority {
    Low,
    Medium,
    High,
    Urgent,
}

impl Priority {
    pub const ALL: [Priority; 4] = [
        Priority::Low,
        Priority::Medium,
        Priority::High,
        Priority::Urgent,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Priority::Low => "Low",
            Priority::Medium => "Medium",
            Priority::High => "High",
            Priority::Urgent => "Urgent",
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Priority::Low => "low",
            Priority::Medium => "medium",
            Priority::High => "high",
            Priority::Urgent => "urgent",
        }
    }

    pub fn from_str_loose(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "urgent" => Priority::Urgent,
            "high" | "haute" => Priority::High,
            "medium" | "moyenne" => Priority::Medium,
            _ => Priority::Low,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Difficulty {
    Low,
    Medium,
    High,
}

impl Difficulty {
    pub fn label(&self) -> &'static str {
        match self {
            Difficulty::Low => "Low",
            Difficulty::Medium => "Medium",
            Difficulty::High => "High",
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Difficulty::Low => "low",
            Difficulty::Medium => "medium",
            Difficulty::High => "high",
        }
    }

    pub fn from_str_loose(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "high" => Difficulty::High,
            "medium" => Difficulty::Medium,
            _ => Difficulty::Low,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AcceptanceCriterion {
    pub id: String,
    pub text: String,
    pub completed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct IssueComment {
    pub id: String,
    pub issue_id: String,
    pub author: String,
    pub body: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum CheckStatus {
    Idle,
    Passed,
    Failed,
}

impl CheckStatus {
    pub fn label(&self) -> &'static str {
        match self {
            CheckStatus::Idle => "Not run",
            CheckStatus::Passed => "Passed",
            CheckStatus::Failed => "Failed",
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            CheckStatus::Idle => "idle",
            CheckStatus::Passed => "passed",
            CheckStatus::Failed => "failed",
        }
    }

    pub fn from_str_loose(s: &str) -> Self {
        match s {
            "passed" => CheckStatus::Passed,
            "failed" => CheckStatus::Failed,
            _ => CheckStatus::Idle,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PrePushCheck {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub command: String,
    pub enabled: bool,
    pub required_before_push: bool,
    pub last_status: CheckStatus,
    pub last_output: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Issue {
    pub id: String,
    pub project_id: String,
    pub sprint_id: Option<String>,
    pub title: String,
    pub description: String,
    pub status: IssueStatus,
    pub priority: Priority,
    pub difficulty: Difficulty,
    pub estimate_hours: u32,
    pub assignee: String,
    pub epic: Option<String>,
    pub branch: Option<String>,
    pub agent: Option<String>,
    pub labels: Vec<String>,
    pub criteria: Vec<AcceptanceCriterion>,
    #[serde(default)]
    pub github_issue_number: Option<u64>,
    #[serde(default)]
    pub github_url: Option<String>,
}

impl Issue {
    /// Title used for this issue on GitHub, such as `[HYT-034] Fix the menu`.
    pub fn github_title(&self) -> String {
        format!("[{}] {}", self.id, self.title)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActivityEvent {
    pub id: String,
    pub project_id: String,
    pub time_label: String,
    pub kind: ActivityKind,
    pub summary: String,
    pub source: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ActivityKind {
    Git,
    Done,
    Planning,
    Mcp,
}

impl ActivityKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            ActivityKind::Git => "git",
            ActivityKind::Done => "done",
            ActivityKind::Planning => "planning",
            ActivityKind::Mcp => "mcp",
        }
    }

    pub fn from_str_loose(s: &str) -> Self {
        match s {
            "git" => ActivityKind::Git,
            "done" => ActivityKind::Done,
            "mcp" => ActivityKind::Mcp,
            _ => ActivityKind::Planning,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Document {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub category: String,
    pub content: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AuditEntry {
    pub id: String,
    pub time_label: String,
    pub action: String,
    pub target: String,
    pub client_name: String,
    pub result: AuditResult,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum AuditResult {
    Success,
    Pending,
    Denied,
}

impl AuditResult {
    pub fn label(&self) -> &'static str {
        match self {
            AuditResult::Success => "Success",
            AuditResult::Pending => "Pending",
            AuditResult::Denied => "Denied",
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            AuditResult::Success => "success",
            AuditResult::Pending => "pending",
            AuditResult::Denied => "denied",
        }
    }

    pub fn from_str_loose(s: &str) -> Self {
        match s {
            "success" => AuditResult::Success,
            "pending" => AuditResult::Pending,
            _ => AuditResult::Denied,
        }
    }
}
