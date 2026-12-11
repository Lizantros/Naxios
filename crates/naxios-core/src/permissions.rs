use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::{CoreError, CoreResult};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Capability {
    ReadProjectContext,
    CreateAndUpdateIssues,
    PlanSprints,
    CreateBranches,
    CommitChanges,
    PushToRemote,
    MergeBranches,
    DeleteProject,
    ManageChecks,
    ManageRepository,
}

impl Capability {
    pub const ALL: [Capability; 10] = [
        Capability::ReadProjectContext,
        Capability::CreateAndUpdateIssues,
        Capability::PlanSprints,
        Capability::CreateBranches,
        Capability::CommitChanges,
        Capability::PushToRemote,
        Capability::MergeBranches,
        Capability::DeleteProject,
        Capability::ManageChecks,
        Capability::ManageRepository,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Capability::ReadProjectContext => "Read project context",
            Capability::CreateAndUpdateIssues => "Create and update issues",
            Capability::PlanSprints => "Plan sprints",
            Capability::CreateBranches => "Create branches",
            Capability::CommitChanges => "Commit changes",
            Capability::PushToRemote => "Push to remote",
            Capability::MergeBranches => "Merge branches",
            Capability::DeleteProject => "Delete project",
            Capability::ManageChecks => "Manage and run checks",
            Capability::ManageRepository => "Link a repository",
        }
    }

    pub fn as_key(&self) -> &'static str {
        match self {
            Capability::ReadProjectContext => "read_project_context",
            Capability::CreateAndUpdateIssues => "create_and_update_issues",
            Capability::PlanSprints => "plan_sprints",
            Capability::CreateBranches => "create_branches",
            Capability::CommitChanges => "commit_changes",
            Capability::PushToRemote => "push_to_remote",
            Capability::MergeBranches => "merge_branches",
            Capability::DeleteProject => "delete_project",
            Capability::ManageChecks => "manage_checks",
            Capability::ManageRepository => "manage_repository",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "read_project_context" => Some(Capability::ReadProjectContext),
            "create_and_update_issues" => Some(Capability::CreateAndUpdateIssues),
            "plan_sprints" => Some(Capability::PlanSprints),
            "create_branches" => Some(Capability::CreateBranches),
            "commit_changes" => Some(Capability::CommitChanges),
            "push_to_remote" => Some(Capability::PushToRemote),
            "merge_branches" => Some(Capability::MergeBranches),
            "delete_project" => Some(Capability::DeleteProject),
            "manage_checks" => Some(Capability::ManageChecks),
            "manage_repository" => Some(Capability::ManageRepository),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum PermissionLevel {
    Allowed,
    Approval,
    Blocked,
}

impl PermissionLevel {
    pub fn label(&self) -> &'static str {
        match self {
            PermissionLevel::Allowed => "Allowed",
            PermissionLevel::Approval => "Approval",
            PermissionLevel::Blocked => "Blocked",
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            PermissionLevel::Allowed => "allowed",
            PermissionLevel::Approval => "approval",
            PermissionLevel::Blocked => "blocked",
        }
    }

    pub fn from_str_loose(s: &str) -> Self {
        match s {
            "allowed" => PermissionLevel::Allowed,
            "approval" => PermissionLevel::Approval,
            _ => PermissionLevel::Blocked,
        }
    }

    pub fn cycle(&self) -> Self {
        match self {
            PermissionLevel::Allowed => PermissionLevel::Approval,
            PermissionLevel::Approval => PermissionLevel::Blocked,
            PermissionLevel::Blocked => PermissionLevel::Allowed,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct McpClient {
    pub id: String,
    pub name: String,
    pub initials: String,
    pub mode_label: String,
    pub connected: bool,
    pub permissions: BTreeMap<Capability, PermissionLevel>,
}

impl McpClient {
    pub fn check(&self, capability: Capability) -> CoreResult<()> {
        match self
            .permissions
            .get(&capability)
            .copied()
            .unwrap_or(PermissionLevel::Blocked)
        {
            PermissionLevel::Allowed => Ok(()),
            PermissionLevel::Approval => Err(CoreError::ApprovalRequired(format!(
                "{} requires human approval for '{}'",
                self.name,
                capability.label()
            ))),
            PermissionLevel::Blocked => Err(CoreError::PermissionDenied(format!(
                "{} is blocked from '{}'",
                self.name,
                capability.label()
            ))),
        }
    }

    pub fn is_read_write(&self) -> bool {
        self.permissions
            .iter()
            .any(|(cap, lvl)| *cap != Capability::ReadProjectContext && *lvl == PermissionLevel::Allowed)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ApprovalRequest {
    pub id: String,
    pub client_id: String,
    pub client_name: String,
    pub action: String,
    pub target: String,
    pub reason: String,
    pub created_at: String,
    pub status: ApprovalStatus,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ApprovalStatus {
    Pending,
    Approved,
    Rejected,
}

impl ApprovalStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            ApprovalStatus::Pending => "pending",
            ApprovalStatus::Approved => "approved",
            ApprovalStatus::Rejected => "rejected",
        }
    }

    pub fn from_str_loose(s: &str) -> Self {
        match s {
            "approved" => ApprovalStatus::Approved,
            "rejected" => ApprovalStatus::Rejected,
            _ => ApprovalStatus::Pending,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permission_check_enforces_levels() {
        let mut perms = BTreeMap::new();
        perms.insert(Capability::ReadProjectContext, PermissionLevel::Allowed);
        perms.insert(Capability::PushToRemote, PermissionLevel::Approval);
        perms.insert(Capability::DeleteProject, PermissionLevel::Blocked);

        let client = McpClient {
            id: "claude-code".into(),
            name: "Claude Code".into(),
            initials: "C".into(),
            mode_label: "Read / write".into(),
            connected: true,
            permissions: perms,
        };

        assert!(client.check(Capability::ReadProjectContext).is_ok());
        assert!(matches!(
            client.check(Capability::PushToRemote),
            Err(CoreError::ApprovalRequired(_))
        ));
        assert!(matches!(
            client.check(Capability::DeleteProject),
            Err(CoreError::PermissionDenied(_))
        ));
    }
}
