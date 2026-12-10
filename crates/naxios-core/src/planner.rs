use serde::{Deserialize, Serialize};

use crate::{Difficulty, Priority};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PlannedIssue {
    pub id: String,
    pub title: String,
    pub description: String,
    pub estimate_hours: u32,
    pub priority: Priority,
    pub difficulty: Difficulty,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FeaturePlan {
    pub epic_name: String,
    pub prompt: String,
    pub issues: Vec<PlannedIssue>,
}

impl FeaturePlan {
    pub fn total_hours(&self) -> u32 {
        self.issues.iter().map(|i| i.estimate_hours).sum()
    }
}

/// Deterministic local feature planner that breaks down a feature description into
/// structured, estimated issues. Can be backed by an external LLM adapter when configured.
pub fn generate_feature_plan(prompt: &str) -> FeaturePlan {
    let lower = prompt.to_lowercase();

    if lower.contains("auth") || lower.contains("login") || lower.contains("session") {
        return FeaturePlan {
            epic_name: "Authentication".into(),
            prompt: prompt.trim().into(),
            issues: vec![
                PlannedIssue {
                    id: "AUTH-01".into(),
                    title: "Analyze existing architecture".into(),
                    description: "Audit current routes, storage schema, and state boundaries before adding authentication.".into(),
                    estimate_hours: 2,
                    priority: Priority::High,
                    difficulty: Difficulty::Low,
                },
                PlannedIssue {
                    id: "AUTH-02".into(),
                    title: "Create user model".into(),
                    description: "Define user entity, password hashing strategy, and SQLite migration.".into(),
                    estimate_hours: 3,
                    priority: Priority::High,
                    difficulty: Difficulty::Medium,
                },
                PlannedIssue {
                    id: "AUTH-03".into(),
                    title: "Develop API endpoints".into(),
                    description: "Implement sign-up, login, logout, and token refresh handlers with validation.".into(),
                    estimate_hours: 5,
                    priority: Priority::High,
                    difficulty: Difficulty::Medium,
                },
                PlannedIssue {
                    id: "AUTH-04".into(),
                    title: "Create login interfaces".into(),
                    description: "Build accessible login, registration, and error feedback views.".into(),
                    estimate_hours: 6,
                    priority: Priority::Medium,
                    difficulty: Difficulty::Medium,
                },
                PlannedIssue {
                    id: "AUTH-05".into(),
                    title: "Set up sessions and security".into(),
                    description: "Configure secure session storage, expiration, CSRF protection, and rate limiting.".into(),
                    estimate_hours: 4,
                    priority: Priority::High,
                    difficulty: Difficulty::High,
                },
                PlannedIssue {
                    id: "AUTH-06".into(),
                    title: "Test and validate flows".into(),
                    description: "Add unit and integration tests covering happy paths, invalid credentials, and session expiry.".into(),
                    estimate_hours: 4,
                    priority: Priority::High,
                    difficulty: Difficulty::Low,
                },
            ],
        };
    }

    // Generic structured breakdown for any feature prompt
    let epic_name = derive_epic_name(prompt);
    let prefix = derive_prefix(&epic_name);

    FeaturePlan {
        epic_name: epic_name.clone(),
        prompt: prompt.trim().into(),
        issues: vec![
            PlannedIssue {
                id: format!("{prefix}-01"),
                title: format!("Audit architecture for {epic_name}"),
                description: format!("Inspect existing codebase modules impacted by: {}", prompt.trim()),
                estimate_hours: 2,
                priority: Priority::High,
                difficulty: Difficulty::Low,
            },
            PlannedIssue {
                id: format!("{prefix}-02"),
                title: format!("Define data model and storage for {epic_name}"),
                description: "Add typed domain structs, validation rules, and SQLite persistence.".into(),
                estimate_hours: 3,
                priority: Priority::High,
                difficulty: Difficulty::Medium,
            },
            PlannedIssue {
                id: format!("{prefix}-03"),
                title: format!("Implement core logic and MCP tools for {epic_name}"),
                description: "Expose core service commands and register corresponding MCP tool schemas.".into(),
                estimate_hours: 5,
                priority: Priority::High,
                difficulty: Difficulty::Medium,
            },
            PlannedIssue {
                id: format!("{prefix}-04"),
                title: format!("Build desktop UI views for {epic_name}"),
                description: "Design and wire native views with keyboard navigation and error states.".into(),
                estimate_hours: 5,
                priority: Priority::Medium,
                difficulty: Difficulty::Medium,
            },
            PlannedIssue {
                id: format!("{prefix}-05"),
                title: format!("Add automated tests for {epic_name}"),
                description: "Cover core logic, edge cases, and MCP permission checks with unit tests.".into(),
                estimate_hours: 3,
                priority: Priority::High,
                difficulty: Difficulty::Low,
            },
        ],
    }
}

fn derive_epic_name(prompt: &str) -> String {
    let cleaned = prompt
        .trim()
        .trim_start_matches("Add ")
        .trim_start_matches("add ")
        .trim_start_matches("Build ")
        .trim_start_matches("build ")
        .trim_start_matches("Implement ")
        .trim_start_matches("implement ")
        .trim_start_matches("Create ")
        .trim_start_matches("create ");

    let words: Vec<&str> = cleaned.split_whitespace().take(3).collect();
    if words.is_empty() {
        return "New Feature".into();
    }
    let joined = words.join(" ").trim_end_matches('.').to_string();
    let mut chars = joined.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => "New Feature".into(),
    }
}

fn derive_prefix(epic: &str) -> String {
    let letters: String = epic
        .chars()
        .filter(|c| c.is_ascii_alphabetic())
        .take(4)
        .collect::<String>()
        .to_uppercase();
    if letters.len() >= 2 {
        letters
    } else {
        "FEAT".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auth_prompt_produces_six_issues_24h() {
        let plan = generate_feature_plan("Add user authentication with secure sessions and login.");
        assert_eq!(plan.epic_name, "Authentication");
        assert_eq!(plan.issues.len(), 6);
        assert_eq!(plan.total_hours(), 24);
    }

    #[test]
    fn custom_prompt_produces_structured_plan() {
        let plan = generate_feature_plan("Implement dark mode theme switching");
        assert_eq!(plan.issues.len(), 5);
        assert!(plan.total_hours() > 0);
    }
}
