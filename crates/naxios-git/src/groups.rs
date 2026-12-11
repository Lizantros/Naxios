//! Generate patches on the server. Never apply client-supplied patch text.
use super::{CoreError, CoreResult, GitService};
use serde_json::{json, Value};
use std::path::Path;
struct Part<'a> {
    header: &'a str,
    body: &'a str,
    file: usize,
}

fn parts(raw: &str) -> Vec<Part<'_>> {
    let mut result = Vec::new();
    let mut starts = vec![0];
    starts.extend(raw.match_indices("\ndiff --git ").map(|(i, _)| i + 1));
    starts.push(raw.len());
    for (file, range) in starts.windows(2).enumerate() {
        let patch = &raw[range[0]..range[1]];
        if patch.is_empty() {
            continue;
        }
        let mut boundaries: Vec<_> = patch.match_indices("\n@@ ").map(|(i, _)| i + 1).collect();
        let first = boundaries.first().copied().unwrap_or(patch.len());
        let header = &patch[..first];
        // File creation/deletion, mode changes and binaries stay indivisible.
        if boundaries.is_empty() || header.lines().any(|l| l.contains(" mode ")) {
            result.push(Part {
                header: "",
                body: patch,
                file,
            });
        } else {
            boundaries.push(patch.len());
            for h in boundaries.windows(2) {
                result.push(Part {
                    header,
                    body: &patch[h[0]..h[1]],
                    file,
                });
            }
        }
    }
    result
}
pub(super) fn undo_hunks(raw: &str) -> Vec<String> {
    if raw.len() > 256_000 || raw.contains('\u{fffd}') {
        return Vec::new();
    }
    parts(raw)
        .into_iter()
        .filter(|p| !p.header.is_empty())
        .map(|p| format!("{}{}", p.header, p.body))
        .collect()
}
impl GitService {
    fn group_source(path: &Path) -> CoreResult<(String, String)> {
        let raw = Self::run_git(
            path,
            &[
                "diff",
                "--no-color",
                "--binary",
                "--no-renames",
                "--no-ext-diff",
                "--no-textconv",
                "--src-prefix=a/",
                "--dst-prefix=b/",
                "--",
            ],
        )?;
        if raw.contains('\u{fffd}') || raw.len() > 4_000_000 {
            return Err(CoreError::InvalidInput(
                "Use file staging for non-UTF8 or large changes over 4 MB.".into(),
            ));
        }
        let head = Self::run_git(path, &["rev-parse", "--verify", "HEAD"])?;
        let index = Self::run_git(path, &["write-tree"])?;
        let hash = Self::run_git_stdin(path, &["hash-object", "--stdin"], raw.as_bytes())?;
        Ok((
            format!("{}-{}-{}", head.trim(), index.trim(), hash.trim()),
            raw,
        ))
    }
    pub fn group_preview(path: &Path) -> CoreResult<Value> {
        let (version, raw) = Self::group_source(path)?;
        let groups: Vec<_> = parts(&raw)
            .iter()
            .enumerate()
            .map(|(id, p)| {
                let header = if p.header.is_empty() {
                    p.body
                } else {
                    p.header
                };
                let file = header
                    .lines()
                    .next()
                    .unwrap_or("")
                    .trim_start_matches("diff --git ")
                    .split(" b/")
                    .last()
                    .unwrap_or("");
                let text = if p.body.contains("\nGIT binary patch\n") {
                    "Binary file (whole file)"
                } else {
                    p.body
                };
                json!({"id":id,"file":file,"patch":text})
            })
            .collect();
        Ok(json!({"version":version,"blocks":groups}))
    }
    pub fn stage_group(path: &Path, version: &str, ids: &[usize]) -> CoreResult<usize> {
        let (now, raw) = Self::group_source(path)?;
        if version != now {
            return Err(CoreError::InvalidInput(
                "Changes are stale. Review a fresh plan.".into(),
            ));
        }
        let blocks = parts(&raw);
        let chosen: std::collections::HashSet<_> = ids.iter().copied().collect();
        if ids.is_empty() || chosen.len() != ids.len() || ids.iter().any(|i| *i >= blocks.len()) {
            return Err(CoreError::InvalidInput("Invalid block selection".into()));
        }
        let mut patch = String::new();
        let mut previous = None;
        for (id, p) in blocks.iter().enumerate() {
            if !chosen.contains(&id) {
                continue;
            }
            if previous != Some(p.file) {
                patch.push_str(p.header)
            }
            patch.push_str(p.body);
            previous = Some(p.file);
        }
        Self::run_git_stdin(
            path,
            &["apply", "--cached", "--check", "--whitespace=nowarn", "-"],
            patch.as_bytes(),
        )?;
        Self::protect(path, "Before group staging")?;
        if Self::group_source(path)?.0 != version {
            return Err(CoreError::InvalidInput(
                "Files changed during staging. Refresh the plan.".into(),
            ));
        }
        Self::run_git_stdin(
            path,
            &["apply", "--cached", "--whitespace=nowarn", "-"],
            patch.as_bytes(),
        )?;
        Ok(ids.len())
    }
}
