use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// 14.1 (NX-117): Explicitly distinguish unavailable/failed scanners from an empty (zero) result.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum ScannerStatus {
    Available { count: usize, item_ids: Vec<String> },
    Unavailable { reason: String },
}

/// 14.2 (NX-118): Normalized test outcome metrics excluding skipped tests from pass rate denominator.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TestOutcomeReport {
    pub passed: u32,
    pub failed: u32,
    pub skipped: u32,
    pub recorded: u32,
    pub executed: u32,
    pub pass_rate_percent: Option<f64>,
    pub report_sha: String,
    pub stale: bool,
}

impl TestOutcomeReport {
    pub fn compute(
        passed: u32,
        failed: u32,
        skipped: u32,
        report_sha: &str,
        current_sha: &str,
    ) -> Self {
        let executed = passed.saturating_add(failed);
        let recorded = executed.saturating_add(skipped);
        let pass_rate_percent = if executed > 0 {
            Some((passed as f64 / executed as f64) * 100.0)
        } else {
            None
        };
        Self {
            passed,
            failed,
            skipped,
            recorded,
            executed,
            pass_rate_percent,
            report_sha: report_sha.to_string(),
            stale: report_sha != current_sha,
        }
    }
}

/// 15.6 (NX-128): Deduplicate changelog entries while preserving manual human edits
/// enclosed in `<!-- MANUAL NOTES --> ... <!-- /MANUAL NOTES -->`.
pub fn merge_changelog_draft(existing_md: &str, generated_entries: &[&str]) -> String {
    const START: &str = "<!-- MANUAL NOTES -->";
    const END: &str = "<!-- /MANUAL NOTES -->";
    let manual_block = existing_md
        .split_once(START)
        .and_then(|(_, rest)| rest.split_once(END))
        .map(|(inner, _)| inner.trim().to_string())
        .filter(|s| !s.is_empty());

    let mut seen = BTreeSet::new();
    let mut lines = Vec::new();
    for entry in generated_entries {
        let norm = entry.trim();
        if !norm.is_empty() && seen.insert(norm.to_ascii_lowercase()) {
            lines.push(format!("- {norm}"));
        }
    }

    let mut out = String::from("## Generated Changes\n");
    out.push_str(&lines.join("\n"));
    out.push('\n');
    if let Some(manual) = manual_block {
        out.push_str("\n");
        out.push_str(START);
        out.push('\n');
        out.push_str(&manual);
        out.push('\n');
        out.push_str(END);
        out.push('\n');
    }
    out
}

/// 18.3 (NX-141): Commit provenance must rely strictly on persisted run attestations,
/// never guessing agent authorship from Git author names.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AttestedRun {
    pub run_id: String,
    pub issue_id: String,
    pub commit_sha: String,
    pub agent_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum CommitProvenance {
    AttestedAgent {
        run_id: String,
        issue_id: String,
        agent_name: String,
    },
    Unknown,
}

pub fn resolve_commit_provenance(
    commit_sha: &str,
    _git_author: &str,
    attested_runs: &[AttestedRun],
) -> CommitProvenance {
    if let Some(run) = attested_runs.iter().find(|r| r.commit_sha == commit_sha) {
        CommitProvenance::AttestedAgent {
            run_id: run.run_id.clone(),
            issue_id: run.issue_id.clone(),
            agent_name: run.agent_name.clone(),
        }
    } else {
        CommitProvenance::Unknown
    }
}

/// X18: Visual regression pixel comparison with justified rectangular masks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaskRect {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}

impl MaskRect {
    fn contains(&self, px: usize, py: usize) -> bool {
        px >= self.x && px < self.x + self.width && py >= self.y && py < self.y + self.height
    }
}

pub fn count_unmasked_diff_pixels(
    width: usize,
    height: usize,
    before: &[u8],
    after: &[u8],
    masks: &[MaskRect],
) -> usize {
    if before.len() != width * height || after.len() != width * height {
        return usize::MAX;
    }
    let mut diffs = 0usize;
    for y in 0..height {
        for x in 0..width {
            if masks.iter().any(|m| m.contains(x, y)) {
                continue;
            }
            let idx = y * width + x;
            if before[idx] != after[idx] {
                diffs += 1;
            }
        }
    }
    diffs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lot4_14_1_and_14_2_scanner_unavailable_and_test_outcomes() {
        let failed_scanner = ScannerStatus::Unavailable {
            reason: "scanner timed out".into(),
        };
        let empty_scanner = ScannerStatus::Available {
            count: 0,
            item_ids: vec![],
        };
        assert_ne!(failed_scanner, empty_scanner);

        let report = TestOutcomeReport::compute(97, 3, 2, "sha-old", "sha-new");
        assert_eq!(report.recorded, 102);
        assert_eq!(report.executed, 100);
        assert_eq!(report.pass_rate_percent, Some(97.0));
        assert!(report.stale);
    }

    #[test]
    fn lot4_15_6_changelog_dedup_preserves_manual_notes() {
        let existing = "## Generated Changes\n- feat: old\n\n<!-- MANUAL NOTES -->\nUpgrade note: backup DB first.\n<!-- /MANUAL NOTES -->\n";
        let merged = merge_changelog_draft(
            existing,
            &["feat: alpha", "FEAT: ALPHA", "fix: beta"],
        );
        assert_eq!(merged.matches("alpha").count(), 1);
        assert!(merged.contains("fix: beta"));
        assert!(merged.contains("Upgrade note: backup DB first."));
    }

    #[test]
    fn lot4_18_3_provenance_requires_attested_run() {
        let runs = vec![AttestedRun {
            run_id: "run-42".into(),
            issue_id: "NX-141".into(),
            commit_sha: "sha-assisted".into(),
            agent_name: "Claude Code".into(),
        }];
        assert_eq!(
            resolve_commit_provenance("sha-assisted", "Loic", &runs),
            CommitProvenance::AttestedAgent {
                run_id: "run-42".into(),
                issue_id: "NX-141".into(),
                agent_name: "Claude Code".into(),
            }
        );
        // Same Git author without persisted run attestation MUST remain Unknown
        assert_eq!(
            resolve_commit_provenance("sha-human", "Loic", &runs),
            CommitProvenance::Unknown
        );
        // Removing attestation returns Unknown
        assert_eq!(
            resolve_commit_provenance("sha-assisted", "Loic", &[]),
            CommitProvenance::Unknown
        );
    }

    #[test]
    fn lot4_x18_visual_regression_masks_clock_and_detects_shifted_button() {
        let (w, h) = (32, 16);
        let mut before = vec![0u8; w * h];
        let mut after = vec![0u8; w * h];
        // Masked clock region at top-right (x=24..32, y=0..4) changes completely
        let clock_mask = MaskRect { x: 24, y: 0, width: 8, height: 4 };
        for y in 0..4 {
            for x in 24..32 {
                after[y * w + x] = 255;
            }
        }
        assert_eq!(count_unmasked_diff_pixels(w, h, &before, &after, &[clock_mask]), 0);

        // Moving a button by 8px outside the mask is detected
        before[8 * w + 4] = 100;
        after[8 * w + 12] = 100;
        assert_eq!(count_unmasked_diff_pixels(w, h, &before, &after, &[clock_mask]), 2);
    }
}
