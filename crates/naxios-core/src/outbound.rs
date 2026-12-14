use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{CoreError, CoreResult};

const SECRET_PATTERNS: [&str; 10] = [
    "ghp_",
    "github_pat_",
    "sk-",
    "aiza",
    "bearer ",
    "begin private key",
    "password=",
    "secret=",
    "token=",
    "api_key=",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OutboundPolicy {
    pub local_only: bool,
    pub excluded_paths: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SecretFinding {
    pub scope: String,
    pub path: String,
    pub line: usize,
    pub pattern: String,
}

fn is_excluded(path: &str, excluded: &[String]) -> bool {
    let norm = path.replace('\\', "/").to_ascii_lowercase();
    excluded.iter().any(|rule| {
        let r = rule.trim().replace('\\', "/").to_ascii_lowercase();
        if r.is_empty() {
            return false;
        }
        if let Some(ext) = r.strip_prefix("*.") {
            norm.ends_with(&format!(".{ext}"))
        } else if r.ends_with('/') {
            norm.starts_with(&r) || norm.contains(&format!("/{r}"))
        } else {
            norm == r || norm.ends_with(&format!("/{r}"))
        }
    })
}

fn scan_content(scope: &str, path: &str, content: &str) -> Vec<SecretFinding> {
    let mut findings = Vec::new();
    for (idx, line) in content.lines().enumerate() {
        let lower = line.to_ascii_lowercase();
        for pat in SECRET_PATTERNS {
            if lower.contains(pat) {
                findings.push(SecretFinding {
                    scope: scope.to_string(),
                    path: path.to_string(),
                    line: idx + 1,
                    pattern: pat.trim().to_string(),
                });
                break;
            }
        }
    }
    findings
}

/// 12.4 (NX-112): Enforce local-only policy, omit excluded files, and block secret leakage
/// before any payload leaves the local machine.
pub fn prepare_outbound_payload(
    policy: &OutboundPolicy,
    target_is_cloud: bool,
    files: &[(&str, &str)],
) -> CoreResult<Vec<(String, String)>> {
    if policy.local_only && target_is_cloud {
        return Err(CoreError::PermissionDenied(
            "Local-only project policy forbids external cloud requests".into(),
        ));
    }
    let mut allowed = Vec::new();
    for &(path, content) in files {
        if is_excluded(path, &policy.excluded_paths) {
            continue;
        }
        let findings = scan_content("outbound", path, content);
        if !findings.is_empty() {
            return Err(CoreError::PermissionDenied(format!(
                "Blocked outbound payload: secret pattern '{}' detected in {}:{}",
                findings[0].pattern, findings[0].path, findings[0].line
            )));
        }
        allowed.push((path.to_string(), content.to_string()));
    }
    Ok(allowed)
}

/// X15: Pre-commit quality scanner keeping staged and working-tree secret findings distinct.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PreCommitScanResult {
    pub staged_findings: Vec<SecretFinding>,
    pub working_findings: Vec<SecretFinding>,
    pub blocked_for_commit: bool,
}

pub fn scan_pre_commit(
    staged_files: &[(&str, &str)],
    working_files: &[(&str, &str)],
) -> PreCommitScanResult {
    let mut staged = Vec::new();
    for &(path, content) in staged_files {
        staged.extend(scan_content("staged", path, content));
    }
    let mut working = Vec::new();
    for &(path, content) in working_files {
        working.extend(scan_content("working", path, content));
    }
    let blocked = !staged.is_empty();
    PreCommitScanResult {
        staged_findings: staged,
        working_findings: working,
        blocked_for_commit: blocked,
    }
}

/// 13.4 (NX-116): Deterministic focus session timer excluding paused/inactive intervals.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct FocusSessionTracker {
    active_issue: Option<String>,
    started_at: Option<i64>,
    totals: BTreeMap<String, u64>,
}

impl FocusSessionTracker {
    pub fn start(&mut self, issue_id: &str, now_secs: i64) {
        if self.active_issue.as_deref() == Some(issue_id) && self.started_at.is_some() {
            return;
        }
        self.pause(now_secs);
        self.active_issue = Some(issue_id.to_string());
        self.started_at = Some(now_secs);
    }

    pub fn pause(&mut self, now_secs: i64) {
        if let (Some(issue), Some(start)) = (self.active_issue.as_deref(), self.started_at.take()) {
            let delta = now_secs.saturating_sub(start).max(0) as u64;
            *self.totals.entry(issue.to_string()).or_insert(0) += delta;
        }
    }

    pub fn total_seconds(&self, issue_id: &str, now_secs: i64) -> u64 {
        let base = self.totals.get(issue_id).copied().unwrap_or(0);
        if self.active_issue.as_deref() == Some(issue_id) {
            if let Some(start) = self.started_at {
                return base + now_secs.saturating_sub(start).max(0) as u64;
            }
        }
        base
    }
}

/// 10.5 (NX-102) & 10.7 (NX-104): Independent review gate rejecting self-approval,
/// failed test runs, and stale commits.
pub fn validate_independent_review(
    author: &str,
    reviewer: &str,
    reviewed_sha: &str,
    current_sha: &str,
    tests_passed: bool,
) -> CoreResult<()> {
    if author.trim().eq_ignore_ascii_case(reviewer.trim()) {
        return Err(CoreError::PermissionDenied(
            "Independent review required: author cannot self-approve".into(),
        ));
    }
    if !tests_passed {
        return Err(CoreError::InvalidInput(
            "Review blocked: required test suite did not pass".into(),
        ));
    }
    if reviewed_sha.trim().is_empty() || reviewed_sha != current_sha {
        return Err(CoreError::InvalidInput(
            "Review stale: commit SHA changed since review".into(),
        ));
    }
    Ok(())
}

/// X17: Smart Inbox event deduplication & single daily briefing per local calendar date.
#[derive(Debug, Default, Clone)]
pub struct SmartInbox {
    seen_event_keys: BTreeSet<String>,
    delivered_briefing_dates: BTreeSet<String>,
}

impl SmartInbox {
    pub fn record_event(&mut self, dedup_key: &str) -> bool {
        self.seen_event_keys.insert(dedup_key.to_string())
    }

    pub fn should_deliver_briefing(&mut self, local_date_yyyy_mm_dd: &str) -> bool {
        self.delivered_briefing_dates
            .insert(local_date_yyyy_mm_dd.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lot3_12_4_outbound_local_only_and_exclusion_guard() {
        let local_policy = OutboundPolicy {
            local_only: true,
            excluded_paths: vec![".env".into(), "secrets/".into()],
        };
        assert!(matches!(
            prepare_outbound_payload(&local_policy, true, &[("src/main.rs", "fn main(){}")]),
            Err(CoreError::PermissionDenied(_))
        ));

        let cloud_policy = OutboundPolicy {
            local_only: false,
            excluded_paths: vec![".env".into(), "secrets/".into()],
        };
        // Secret inside excluded file is omitted and never transmitted
        let safe = prepare_outbound_payload(
            &cloud_policy,
            true,
            &[
                (".env", "GITHUB_TOKEN=ghp_EXCLUDEDSECRET123"),
                ("src/app.rs", "pub fn ok() -> bool { true }"),
            ],
        )
        .unwrap();
        assert_eq!(safe.len(), 1);
        assert_eq!(safe[0].0, "src/app.rs");

        // Secret inside non-excluded file is blocked
        assert!(matches!(
            prepare_outbound_payload(&cloud_policy, true, &[("src/leak.rs", "let k = \"sk-FAKEKEY999\";")]),
            Err(CoreError::PermissionDenied(_))
        ));
    }

    #[test]
    fn lot3_x15_pre_commit_separates_staged_and_working_secrets() {
        let only_working = scan_pre_commit(
            &[("src/ok.rs", "fn ok() {}")],
            &[("src/draft.rs", "const T = \"ghp_WORKSECRET\";")],
        );
        assert!(!only_working.blocked_for_commit);
        assert!(only_working.staged_findings.is_empty());
        assert_eq!(only_working.working_findings.len(), 1);

        let in_staged = scan_pre_commit(
            &[("src/bad.rs", "const T = \"ghp_STAGEDSECRET\";")],
            &[],
        );
        assert!(in_staged.blocked_for_commit);
        assert_eq!(in_staged.staged_findings.len(), 1);
    }

    #[test]
    fn lot3_13_4_focus_timer_excludes_pauses_and_switches() {
        let mut tracker = FocusSessionTracker::default();
        // A 10m (0..600), pause 5m (600..900), B 3m (900..1080), A 2m (1080..1200)
        tracker.start("A", 0);
        tracker.pause(600);
        tracker.start("B", 900);
        tracker.start("A", 1080);
        tracker.pause(1200);
        assert_eq!(tracker.total_seconds("A", 1500), 720);
        assert_eq!(tracker.total_seconds("B", 1500), 180);
    }

    #[test]
    fn lot3_10_5_independent_review_and_x17_inbox_dedup() {
        assert!(validate_independent_review("alice", "alice", "abc", "abc", true).is_err());
        assert!(validate_independent_review("alice", "bob", "abc", "abc", false).is_err());
        assert!(validate_independent_review("alice", "bob", "abc", "def", true).is_err());
        assert!(validate_independent_review("alice", "bob", "abc", "abc", true).is_ok());

        let mut inbox = SmartInbox::default();
        let delivered: usize = (0..5)
            .filter(|_| inbox.record_event("evt-pr-174"))
            .count();
        assert_eq!(delivered, 1);
        assert!(inbox.should_deliver_briefing("2026-12-14"));
        assert!(!inbox.should_deliver_briefing("2026-12-14"));
    }
}
