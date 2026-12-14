use serde::{Deserialize, Serialize};

use crate::{CoreError, CoreResult};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum BumpKind {
    Patch,
    Minor,
    Major,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SemverRecommendation {
    pub current: String,
    pub next: String,
    pub bump: BumpKind,
    pub reason: String,
}

/// 16.1 (NX-130): Recommend next SemVer from conventional commit subjects.
/// Missing or unparseable base tags return an error requiring manual choice.
pub fn recommend_semver(base_tag: &str, commits: &[&str]) -> CoreResult<SemverRecommendation> {
    let trimmed = base_tag.trim().trim_start_matches('v');
    let parts: Vec<&str> = trimmed.split('.').collect();
    if parts.len() != 3 {
        return Err(CoreError::InvalidInput(format!(
            "Unparseable base tag '{base_tag}'; manual version selection required"
        )));
    }
    let major: u64 = parts[0]
        .parse()
        .map_err(|_| CoreError::InvalidInput("Invalid major version".into()))?;
    let minor: u64 = parts[1]
        .parse()
        .map_err(|_| CoreError::InvalidInput("Invalid minor version".into()))?;
    let patch: u64 = parts[2]
        .parse()
        .map_err(|_| CoreError::InvalidInput("Invalid patch version".into()))?;

    let mut bump: Option<BumpKind> = None;
    let mut reason = String::new();
    for msg in commits {
        let lower = msg.to_ascii_lowercase();
        let header = msg.lines().next().unwrap_or("");
        let is_breaking = lower.contains("breaking change")
            || header
                .split_once(':')
                .is_some_and(|(prefix, _)| prefix.ends_with('!'));
        if is_breaking {
            bump = Some(BumpKind::Major);
            reason = format!("Breaking change detected in '{header}'");
            break;
        } else if header.starts_with("feat:") || header.starts_with("feat(") {
            if bump != Some(BumpKind::Minor) {
                bump = Some(BumpKind::Minor);
                reason = format!("Feature commit detected in '{header}'");
            }
        } else if (header.starts_with("fix:") || header.starts_with("fix(")) && bump.is_none() {
            bump = Some(BumpKind::Patch);
            reason = format!("Fix commit detected in '{header}'");
        }
    }

    let Some(kind) = bump else {
        return Err(CoreError::InvalidInput(
            "No conventional fix/feat/breaking commits found; manual version selection required"
                .into(),
        ));
    };

    let next = match kind {
        BumpKind::Major => format!("{}.0.0", major + 1),
        BumpKind::Minor => format!("{}.{}.0", major, minor + 1),
        BumpKind::Patch => format!("{}.{}.{}", major, minor, patch + 1),
    };
    Ok(SemverRecommendation {
        current: trimmed.to_string(),
        next,
        bump: kind,
        reason,
    })
}

/// 16.3 (NX-132): Cross-platform build matrix verification gate.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PlatformBuildJob {
    pub platform: String,
    pub sha: String,
    pub status: String,
    pub checksum: Option<String>,
}

pub fn verify_release_matrix(
    target_sha: &str,
    required_platforms: &[&str],
    jobs: &[PlatformBuildJob],
) -> CoreResult<()> {
    for &plat in required_platforms {
        let matching = jobs.iter().find(|j| j.platform == plat);
        let Some(job) = matching else {
            return Err(CoreError::InvalidInput(format!(
                "Release blocked: missing required build job for {plat}"
            )));
        };
        if job.sha != target_sha {
            return Err(CoreError::InvalidInput(format!(
                "Release blocked: {plat} job built SHA {}, expected {target_sha}",
                job.sha
            )));
        }
        if job.status != "passed" {
            return Err(CoreError::InvalidInput(format!(
                "Release blocked: {plat} job status is '{}'",
                job.status
            )));
        }
        if job.checksum.as_deref().unwrap_or("").trim().is_empty() {
            return Err(CoreError::InvalidInput(format!(
                "Release blocked: {plat} artifact checksum missing"
            )));
        }
    }
    Ok(())
}

/// 16.5 (NX-134): Rollback readiness gate.
pub fn validate_rollback_readiness(
    has_irreversible_migration: bool,
    backup_verified: bool,
    human_approved: bool,
) -> CoreResult<()> {
    if has_irreversible_migration && !backup_verified {
        return Err(CoreError::PermissionDenied(
            "Release blocked: irreversible migration requires a verified pre-upgrade backup".into(),
        ));
    }
    if !human_approved {
        return Err(CoreError::ApprovalRequired(
            "Explicit human approval is required for release/rollback execution".into(),
        ));
    }
    Ok(())
}

/// 16.2 (NX-131): Atomically update version strings across multiple manifest files,
/// rejecting existing tags and rolling back all prior writes if any file fails to write.
pub fn apply_atomic_version_bump(
    files: &[std::path::PathBuf],
    old_version: &str,
    new_version: &str,
    existing_tags: &[&str],
) -> CoreResult<Vec<String>> {
    let target_tag = format!("v{}", new_version.trim().trim_start_matches('v'));
    if existing_tags.iter().any(|t| t == &target_tag || t == &new_version) {
        return Err(CoreError::InvalidInput(format!(
            "Tag {target_tag} already exists; release preparation blocked"
        )));
    }
    let mut originals: Vec<(std::path::PathBuf, String)> = Vec::new();
    let mut updated_contents: Vec<(std::path::PathBuf, String)> = Vec::new();
    for path in files {
        let content = std::fs::read_to_string(path).map_err(|e| {
            CoreError::Storage(format!("Could not read {}: {e}", path.display()))
        })?;
        if !content.contains(old_version) {
            return Err(CoreError::InvalidInput(format!(
                "Version {old_version} not found in {}",
                path.display()
            )));
        }
        let replaced = content.replacen(old_version, new_version, 1);
        originals.push((path.clone(), content));
        updated_contents.push((path.clone(), replaced));
    }

    let mut written: Vec<usize> = Vec::new();
    for (idx, (path, next_content)) in updated_contents.iter().enumerate() {
        if let Err(e) = std::fs::write(path, next_content) {
            // Roll back every file already written so no mixed version state survives!
            for prev_idx in written.into_iter().rev() {
                let (orig_path, orig_content) = &originals[prev_idx];
                let _ = std::fs::write(orig_path, orig_content);
            }
            return Err(CoreError::Storage(format!(
                "Atomic version bump rolled back after failure on {}: {e}",
                path.display()
            )));
        }
        written.push(idx);
    }

    Ok(files
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lot5_16_1_semver_recommendation_and_manual_fallback() {
        assert_eq!(recommend_semver("1.2.3", &["fix: patch"]).unwrap().next, "1.2.4");
        assert_eq!(recommend_semver("1.2.3", &["feat: feature"]).unwrap().next, "1.3.0");
        assert_eq!(
            recommend_semver("1.2.3", &["fix: a", "feat: b", "feat!: break"]).unwrap().next,
            "2.0.0"
        );
        assert!(recommend_semver("", &["fix: a"]).is_err());
        assert!(recommend_semver("1.2.3", &["chore: docs"]).is_err());
    }

    #[test]
    fn lot5_16_3_and_16_5_release_matrix_and_rollback_gates() {
        let jobs = vec![
            PlatformBuildJob {
                platform: "windows-x64".into(),
                sha: "abc123".into(),
                status: "passed".into(),
                checksum: Some("sha256:111".into()),
            },
            PlatformBuildJob {
                platform: "macos-arm64".into(),
                sha: "abc123".into(),
                status: "passed".into(),
                checksum: Some("sha256:222".into()),
            },
        ];
        assert!(verify_release_matrix("abc123", &["windows-x64", "macos-arm64"], &jobs).is_ok());
        // Different SHA blocks publication
        assert!(verify_release_matrix("def456", &["windows-x64"], &jobs).is_err());
        // Missing platform blocks publication
        assert!(verify_release_matrix("abc123", &["windows-x64", "linux-x64"], &jobs).is_err());

        // Irreversible migration without verified backup blocks publication
        assert!(validate_rollback_readiness(true, false, true).is_err());
        // Missing human approval blocks publication
        assert!(validate_rollback_readiness(false, true, false).is_err());
        assert!(validate_rollback_readiness(true, true, true).is_ok());
    }

    #[test]
    fn lot7_16_2_atomic_version_bump_rejects_existing_tag_and_rolls_back_on_error() {
        let dir = std::env::temp_dir().join(format!("nx-16-2-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let f1 = dir.join("Cargo.toml");
        let f2 = dir.join("package.json");
        std::fs::write(&f1, "version = \"1.2.3\"\n").unwrap();
        std::fs::write(&f2, "{\"version\": \"1.2.3\"}\n").unwrap();

        // Existing tag blocks preparation without mutating files
        assert!(apply_atomic_version_bump(&[f1.clone(), f2.clone()], "1.2.3", "1.3.0", &["v1.3.0"]).is_err());
        assert_eq!(std::fs::read_to_string(&f1).unwrap(), "version = \"1.2.3\"\n");

        // Make f2 read-only to inject mid-bump write failure -> f1 MUST roll back to 1.2.3
        let mut perms = std::fs::metadata(&f2).unwrap().permissions();
        perms.set_readonly(true);
        std::fs::set_permissions(&f2, perms).unwrap();

        assert!(apply_atomic_version_bump(&[f1.clone(), f2.clone()], "1.2.3", "1.3.0", &[]).is_err());
        assert_eq!(
            std::fs::read_to_string(&f1).unwrap(),
            "version = \"1.2.3\"\n",
            "f1 must be rolled back when f2 fails"
        );

        // Restore write permission -> atomic bump succeeds on both files
        let mut perms2 = std::fs::metadata(&f2).unwrap().permissions();
        perms2.set_readonly(false);
        std::fs::set_permissions(&f2, perms2).unwrap();
        apply_atomic_version_bump(&[f1.clone(), f2.clone()], "1.2.3", "1.3.0", &[]).unwrap();
        assert_eq!(std::fs::read_to_string(&f1).unwrap(), "version = \"1.3.0\"\n");
        assert_eq!(std::fs::read_to_string(&f2).unwrap(), "{\"version\": \"1.3.0\"}\n");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
