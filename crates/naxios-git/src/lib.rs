pub mod diff;
pub mod watcher;
mod recovery;
mod groups;

pub use diff::*;
pub use watcher::*;

use std::collections::HashSet;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

fn no_window(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

use naxios_core::{CoreError, CoreResult};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum FileChangeKind {
    Modified,
    Added,
    Deleted,
    Renamed,
    Untracked,
}

impl FileChangeKind {
    pub fn short_code(&self) -> &'static str {
        match self {
            FileChangeKind::Modified => "M",
            FileChangeKind::Added => "A",
            FileChangeKind::Deleted => "D",
            FileChangeKind::Renamed => "R",
            FileChangeKind::Untracked => "A",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChangedFile {
    pub path: String,
    pub file_name: String,
    pub dir_name: String,
    pub kind: FileChangeKind,
    pub staged: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CommitSuggestion {
    pub message: String,
    pub file_count: usize,
    pub linked_issue: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CommitEntry {
    pub hash: String,
    pub subject: String,
    pub author: String,
    pub relative_time: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ConflictResolution {
    Ours,
    Theirs,
    Both,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ConflictBlock {
    pub ours_label: String,
    pub theirs_label: String,
    pub ours: String,
    pub theirs: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ConflictFile {
    pub path: String,
    pub blocks: Vec<ConflictBlock>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GitHubIssue {
    pub number: u64,
    pub title: String,
    pub body: String,
    pub state: String,
    pub url: String,
    pub labels: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PullRequestSummary {
    pub number: u64,
    pub title: String,
    pub state: String,
    pub branch: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RepoStatus {
    pub branch: String,
    pub remote: String,
    pub ahead: u32,
    pub behind: u32,
    pub files: Vec<ChangedFile>,
    pub branches: Vec<String>,
    pub suggestion: Option<CommitSuggestion>,
}

impl RepoStatus {
    pub fn unstaged_files(&self) -> Vec<&ChangedFile> {
        self.files.iter().filter(|f| !f.staged).collect()
    }

    pub fn staged_files(&self) -> Vec<&ChangedFile> {
        self.files.iter().filter(|f| f.staged).collect()
    }
}

pub struct GitService;

impl GitService {
    fn run_git(repo_path: &Path, args: &[&str]) -> CoreResult<String> {
        let mut cmd = Command::new("git");
        no_window(&mut cmd);
        let output = cmd
            .current_dir(repo_path)
            .args(args)
            .output()
            .map_err(|e| CoreError::Git(format!("Failed to run git: {e}")))?;

        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).to_string())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            Err(CoreError::Git(if stderr.is_empty() {
                format!("git {:?} exited with {}", args, output.status)
            } else {
                stderr
            }))
        }
    }

    fn run_git_stdin(repo_path: &Path, args: &[&str], stdin_bytes: &[u8]) -> CoreResult<String> {
        let mut cmd = Command::new("git");
        no_window(&mut cmd);
        let mut child = cmd
            .current_dir(repo_path)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| CoreError::Git(format!("Failed to spawn git: {e}")))?;

        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(stdin_bytes)
                .map_err(|e| CoreError::Git(format!("Failed to write git stdin: {e}")))?;
        }

        let output = child
            .wait_with_output()
            .map_err(|e| CoreError::Git(format!("Failed waiting for git: {e}")))?;

        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).to_string())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            Err(CoreError::Git(if stderr.is_empty() {
                format!("git {:?} exited with {}", args, output.status)
            } else {
                stderr
            }))
        }
    }

    pub fn is_git_repo(repo_path: &Path) -> bool {
        Self::run_git(repo_path, &["rev-parse", "--is-inside-work-tree"])
            .map(|s| s.trim() == "true")
            .unwrap_or(false)
    }

    pub fn status(repo_path: &Path) -> CoreResult<RepoStatus> {
        let branch = Self::run_git(repo_path, &["rev-parse", "--abbrev-ref", "HEAD"])
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|_| "main".into());

        let remote = Self::run_git(repo_path, &["remote"])
            .ok()
            .and_then(|s| s.lines().next().map(|l| l.trim().to_string()))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "origin".into());

        let branches = Self::list_branches(repo_path).unwrap_or_else(|_| vec![branch.clone()]);

        let porcelain = Self::run_git(repo_path, &["status", "--porcelain=v1", "-z", "-uall"])?;
        let mut files = Vec::new();
        let mut entries = porcelain.split_terminator('\0');
        while let Some(line) = entries.next() {
            if line.len() < 4 { continue; }
            let bytes = line.as_bytes();
            let index_char = bytes[0] as char;
            let worktree_char = bytes[1] as char;
            let path = line[3..].to_owned();
            if matches!(index_char, 'R' | 'C') || matches!(worktree_char, 'R' | 'C') {
                entries.next();
            }
            let (dir_name, file_name) = split_path(&path);

            if index_char != ' ' && index_char != '?' {
                files.push(ChangedFile {
                    path: path.clone(),
                    file_name: file_name.clone(),
                    dir_name: dir_name.clone(),
                    kind: char_to_kind(index_char),
                    staged: true,
                });
            }
            if worktree_char != ' ' {
                let kind = if index_char == '?' && worktree_char == '?' {
                    FileChangeKind::Untracked
                } else {
                    char_to_kind(worktree_char)
                };
                files.push(ChangedFile {
                    path,
                    file_name,
                    dir_name,
                    kind,
                    staged: false,
                });
            }
        }

        let suggestion = suggest_commit(&branch, &files);

        let counts = Self::run_git(repo_path, &["rev-list", "--count", "--left-right", "HEAD...@{upstream}"]).unwrap_or_default();
        let mut numbers = counts.split_whitespace().filter_map(|n| n.parse().ok());
        Ok(RepoStatus {
            branch,
            remote,
            ahead: numbers.next().unwrap_or(0),
            behind: numbers.next().unwrap_or(0),
            files,
            branches,
            suggestion,
        })
    }

    pub fn diff_file(repo_path: &Path, file_path: &str, staged: bool) -> CoreResult<FileDiff> {
        let raw = if staged {
            Self::run_git(repo_path, &["diff", "--cached", "--", file_path])?
        } else {
            let d = Self::run_git(repo_path, &["diff", "--", file_path])?;
            if d.trim().is_empty() {
                // Untracked file fallback: show contents as additions
                let full = repo_path.join(file_path);
                if let Ok(content) = std::fs::read_to_string(&full) {
                    let mut synth = format!("@@ -0,0 +1,{} @@\n", content.lines().count());
                    for l in content.lines().take(200) {
                        synth.push('+');
                        synth.push_str(l);
                        synth.push('\n');
                    }
                    synth
                } else {
                    d
                }
            } else {
                d
            }
        };

        Ok(parse_unified_diff(file_path, &raw))
    }

    pub fn stage_file(repo_path: &Path, file_path: &str) -> CoreResult<()> {
        Self::protect(repo_path, "Before stage")?;
        Self::run_git(repo_path, &["add", "--", file_path])?;
        Ok(())
    }

    /// Partially stages only the selected added (`selected_new_lines`) and deleted
    /// (`selected_old_lines`) 1-based line numbers of `file_path` into the Git index,
    /// leaving the working tree file untouched so unselected blocks/functions remain
    /// ready for other tasks.
    pub fn stage_selected_lines(
        repo_path: &Path,
        file_path: &str,
        selected_new_lines: &[u32],
        selected_old_lines: &[u32],
    ) -> CoreResult<usize> {
        let sel_new: HashSet<u32> = selected_new_lines.iter().copied().collect();
        let sel_old: HashSet<u32> = selected_old_lines.iter().copied().collect();
        if sel_new.is_empty() && sel_old.is_empty() {
            return Err(CoreError::InvalidInput(
                "Select at least one code block or line to stage.".into(),
            ));
        }

        let index_spec = format!(":{file_path}");
        let index_existing = Self::run_git(repo_path, &["show", &index_spec]);

        let (new_index_content, staged_count) = match index_existing {
            Err(_) => {
                // Untracked / brand-new file: stage ONLY selected lines into index blob
                let full_path = repo_path.join(file_path);
                let disk = std::fs::read_to_string(&full_path)
                    .map_err(|e| CoreError::Git(format!("Could not read {file_path}: {e}")))?;
                let ends_nl = disk.ends_with('\n');
                let mut kept = Vec::new();
                for (i, line) in disk.lines().enumerate() {
                    let line_no = (i + 1) as u32;
                    if sel_new.contains(&line_no) {
                        kept.push(line);
                    }
                }
                let count = kept.len();
                if count == 0 {
                    return Err(CoreError::InvalidInput(
                        "No matching lines found to stage.".into(),
                    ));
                }
                let mut out = kept.join("\n");
                if ends_nl {
                    out.push('\n');
                }
                (out, count)
            }
            Ok(index_text) => {
                // Tracked or already-partially-staged file: apply selected hunks/lines onto index
                let ends_nl = index_text.ends_with('\n');
                let index_lines: Vec<&str> = index_text.lines().collect();
                let raw_diff = Self::run_git(repo_path, &["diff", "-U0", "--", file_path])?;
                if raw_diff.trim().is_empty() {
                    return Err(CoreError::InvalidInput(
                        "No unstaged changes left in this file.".into(),
                    ));
                }
                let parsed = parse_unified_diff(file_path, &raw_diff);

                let mut result: Vec<String> = Vec::with_capacity(index_lines.len() + 16);
                let mut old_cursor: u32 = 1;
                let mut staged_count = 0usize;

                let mut idx = 0usize;
                while idx < parsed.lines.len() {
                    if parsed.lines[idx].kind == DiffLineKind::HunkHeader {
                        let (hunk_old_start, hunk_old_count) =
                            parse_hunk_old_range(&parsed.lines[idx].content);
                        // For pure-insertion hunks (`-N,0`), insertion happens AFTER line N
                        let copy_until = if hunk_old_count == 0 {
                            hunk_old_start + 1
                        } else {
                            hunk_old_start
                        };
                        while old_cursor < copy_until
                            && (old_cursor as usize) <= index_lines.len()
                        {
                            result.push(index_lines[(old_cursor - 1) as usize].to_string());
                            old_cursor += 1;
                        }
                        idx += 1;
                        while idx < parsed.lines.len()
                            && parsed.lines[idx].kind != DiffLineKind::HunkHeader
                        {
                            let dl = &parsed.lines[idx];
                            match dl.kind {
                                DiffLineKind::Deletion => {
                                    let ol = dl.old_line.unwrap_or(old_cursor);
                                    if sel_old.contains(&ol) {
                                        staged_count += 1;
                                    } else {
                                        result.push(dl.content.clone());
                                    }
                                    old_cursor = ol + 1;
                                }
                                DiffLineKind::Addition => {
                                    let nl = dl.new_line.unwrap_or(0);
                                    if sel_new.contains(&nl) {
                                        result.push(dl.content.clone());
                                        staged_count += 1;
                                    }
                                }
                                DiffLineKind::Context => {
                                    result.push(dl.content.clone());
                                    old_cursor += 1;
                                }
                                DiffLineKind::HunkHeader => break,
                            }
                            idx += 1;
                        }
                    } else {
                        idx += 1;
                    }
                }

                while (old_cursor as usize) <= index_lines.len() {
                    result.push(index_lines[(old_cursor - 1) as usize].to_string());
                    old_cursor += 1;
                }

                let mut out = result.join("\n");
                if ends_nl || !out.is_empty() {
                    out.push('\n');
                }
                (out, staged_count)
            }
        };

        let hash = Self::run_git_stdin(
            repo_path,
            &["hash-object", "-w", "--stdin"],
            new_index_content.as_bytes(),
        )?
        .trim()
        .to_string();

        Self::protect(repo_path, "Before partial stage")?;
        let cacheinfo = format!("100644,{hash},{file_path}");
        Self::run_git(repo_path, &["update-index", "--add", "--cacheinfo", &cacheinfo])?;
        Ok(staged_count)
    }

    pub fn stage_all(repo_path: &Path) -> CoreResult<()> {
        Self::protect(repo_path, "Before stage all")?;
        Self::run_git(repo_path, &["add", "-A"])?;
        Ok(())
    }

    pub fn unstage_file(repo_path: &Path, file_path: &str) -> CoreResult<()> {
        Self::protect(repo_path, "Before unstage")?;
        Self::run_git(repo_path, &["reset", "HEAD", "--", file_path])?;
        Ok(())
    }

    pub fn commit(repo_path: &Path, message: &str) -> CoreResult<String> {
        if message.trim().is_empty() {
            return Err(CoreError::InvalidInput("Commit message cannot be empty".into()));
        }
        Self::protect(repo_path, "Before commit")?;
        Self::run_git(repo_path, &["commit", "-m", message.trim()])
    }

    pub fn fetch(repo_path: &Path) -> CoreResult<String> {
        Self::run_git(repo_path, &["fetch", "--all", "--prune"])
    }

    pub fn push(repo_path: &Path) -> CoreResult<String> {
        Self::run_git(repo_path, &["push"])
    }

    pub fn list_branches(repo_path: &Path) -> CoreResult<Vec<String>> {
        let out = Self::run_git(repo_path, &["branch", "--format=%(refname:short)"])?;
        Ok(out
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect())
    }

    pub fn create_branch(repo_path: &Path, name: &str) -> CoreResult<String> {
        Self::protect(repo_path, "Before branch creation")?;
        Self::run_git(repo_path, &["checkout", "-b", name.trim()])
    }

    /// Creates a local branch reference without switching away from the current branch.
    /// Succeeds silently if the branch already exists.
    pub fn create_branch_ref(repo_path: &Path, name: &str) -> CoreResult<()> {
        let out = Command::new("git")
            .current_dir(repo_path)
            .args(["branch", name.trim()])
            .output()
            .map_err(|e| CoreError::Git(format!("Failed to run git branch: {e}")))?;
        if out.status.success() {
            Ok(())
        } else {
            let err = String::from_utf8_lossy(&out.stderr);
            if err.contains("already exists") {
                Ok(())
            } else {
                Err(CoreError::Git(err.trim().to_string()))
            }
        }
    }

    /// If `branch` exists, is not currently checked out, and has 0 commits of its own
    /// relative to `base_branch`, fast-forwards it to `base_branch` so untouched task
    /// branches never stay stale behind `main`.
    pub fn refresh_empty_branch_to_base(repo_path: &Path, branch: &str, base_branch: &str) {
        let target = branch.trim();
        if target.is_empty() || target == base_branch || target == "main" || target == "master" {
            return;
        }
        let current = Self::run_git(repo_path, &["rev-parse", "--abbrev-ref", "HEAD"])
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        if current == target {
            return;
        }
        let range = format!("{base_branch}..{target}");
        if let Ok(cnt) = Self::run_git(repo_path, &["rev-list", "--count", &range]) {
            if cnt.trim() == "0" {
                let _ = Self::run_git(repo_path, &["branch", "-f", target, base_branch]);
            }
        }
    }

    /// Fetches `origin/<base_branch>` and merges it into the current branch.
    /// Returns `(conflict_count, message)` — if conflicts occur, markers are left
    /// in the working tree so Naxios's `Git -> Conflicts` resolver can fix them.
    pub fn merge_from_base(repo_path: &Path, base_branch: &str) -> CoreResult<(usize, String)> {
        Self::protect(repo_path, "Before merge")?;
        Self::run_git(repo_path, &["fetch", "origin", base_branch])?;
        let target = format!("origin/{base_branch}");
        let mut cmd = Command::new("git");
        no_window(&mut cmd);
        let out = cmd
            .current_dir(repo_path)
            .args(["merge", "--no-edit", &target])
            .output()
            .map_err(|e| CoreError::Git(format!("Failed to run git merge: {e}")))?;

        if out.status.success() {
            return Ok((0, format!("Synced cleanly with {target}.")));
        }

        let conflicts = Self::list_conflicts(repo_path);
        if !conflicts.is_empty() {
            return Ok((
                conflicts.len(),
                format!(
                    "Merge conflict in {} file(s) — resolve them in Git → Conflicts, then Commit & Push.",
                    conflicts.len()
                ),
            ));
        }

        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        Err(CoreError::Git(if !stderr.is_empty() {
            stderr
        } else if !stdout.is_empty() {
            stdout
        } else {
            format!("git merge {target} failed")
        }))
    }

    pub fn switch_branch(repo_path: &Path, name: &str) -> CoreResult<String> {
        let target = name.trim();
        Self::protect(repo_path, "Before switch")?;
        Self::run_git(repo_path, &["switch", "--", target])
    }

    /// Lists files already committed on the current branch relative to `base_branch`
    /// (`git diff --name-status <base>..HEAD`), so users see what is ready to push/PR.
    pub fn committed_files_on_branch(repo_path: &Path, base_branch: &str) -> Vec<String> {
        let range = format!("{base_branch}..HEAD");
        match Self::run_git(repo_path, &["diff", "--name-status", &range]) {
            Ok(out) => out
                .lines()
                .map(|l| l.trim().replace('\t', "  "))
                .filter(|l| !l.is_empty())
                .collect(),
            Err(_) => vec![],
        }
    }

    pub fn recent_commits(repo_path: &Path, limit: usize) -> CoreResult<Vec<CommitEntry>> {
        let fmt = "--pretty=format:%h%x1f%s%x1f%an%x1f%ar";
        let n = format!("-n{limit}");
        let out = Self::run_git(repo_path, &["log", &n, fmt])?;
        let mut commits = Vec::new();
        for line in out.lines() {
            let parts: Vec<&str> = line.split('\x1f').collect();
            if parts.len() >= 4 {
                commits.push(CommitEntry {
                    hash: parts[0].to_string(),
                    subject: parts[1].to_string(),
                    author: parts[2].to_string(),
                    relative_time: parts[3].to_string(),
                });
            }
        }
        Ok(commits)
    }

    pub fn has_github_remote(repo_path: &Path) -> bool {
        Self::run_git(repo_path, &["remote", "-v"])
            .map(|out| out.contains("github.com"))
            .unwrap_or(false)
    }

    /// Creates a real GitHub Issue via `gh issue create` and returns `(issue_number, url)`.
    pub fn create_github_issue(
        repo_path: &Path,
        title: &str,
        body: &str,
    ) -> CoreResult<(u64, String)> {
        let effective_body = if body.trim().is_empty() {
            "Created from Naxios desktop workspace."
        } else {
            body.trim()
        };
        let mut cmd = Command::new("gh");
        no_window(&mut cmd);
        let output = cmd
            .current_dir(repo_path)
            .args(["issue", "create", "--title", title.trim(), "--body", effective_body])
            .output()
            .map_err(|e| CoreError::Git(format!("Failed to run gh CLI: {e}")))?;

        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(CoreError::Git(if err.is_empty() {
                "gh issue create failed".into()
            } else {
                err
            }));
        }

        let url = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let number = parse_github_issue_number(&url)
            .ok_or_else(|| CoreError::Git(format!("Could not parse issue number from '{url}'")))?;
        Ok((number, url))
    }

    pub fn close_github_issue(repo_path: &Path, number: u64) -> CoreResult<()> {
        let num_s = number.to_string();
        let mut cmd = Command::new("gh");
        no_window(&mut cmd);
        let output = cmd
            .current_dir(repo_path)
            .args(["issue", "close", &num_s])
            .output()
            .map_err(|e| CoreError::Git(format!("Failed to run gh CLI: {e}")))?;
        if output.status.success() {
            Ok(())
        } else {
            Err(CoreError::Git(
                String::from_utf8_lossy(&output.stderr).trim().to_string(),
            ))
        }
    }

    pub fn update_github_issue(
        repo_path: &Path,
        number: u64,
        title: &str,
        body: &str,
    ) -> CoreResult<()> {
        let num_s = number.to_string();
        let mut cmd = Command::new("gh");
        no_window(&mut cmd);
        let output = cmd
            .current_dir(repo_path)
            .args([
                "issue",
                "edit",
                &num_s,
                "--title",
                title.trim(),
                "--body",
                body.trim(),
            ])
            .output()
            .map_err(|e| CoreError::Git(format!("Failed to run gh CLI: {e}")))?;
        if output.status.success() {
            Ok(())
        } else {
            Err(CoreError::Git(
                String::from_utf8_lossy(&output.stderr).trim().to_string(),
            ))
        }
    }

    pub fn reopen_github_issue(repo_path: &Path, number: u64) -> CoreResult<()> {
        let num_s = number.to_string();
        let mut cmd = Command::new("gh");
        no_window(&mut cmd);
        let output = cmd
            .current_dir(repo_path)
            .args(["issue", "reopen", &num_s])
            .output()
            .map_err(|e| CoreError::Git(format!("Failed to run gh CLI: {e}")))?;
        if output.status.success() {
            Ok(())
        } else {
            Err(CoreError::Git(
                String::from_utf8_lossy(&output.stderr).trim().to_string(),
            ))
        }
    }

    /// Deletes a GitHub issue via `gh issue delete --yes`, falling back to closing it
    /// as "not planned" if the account lacks permanent delete permissions.
    pub fn delete_github_issue(repo_path: &Path, number: u64) -> CoreResult<String> {
        let num_s = number.to_string();
        let del = Command::new("gh")
            .current_dir(repo_path)
            .args(["issue", "delete", &num_s, "--yes"])
            .output()
            .map_err(|e| CoreError::Git(format!("Failed to run gh CLI: {e}")))?;
        if del.status.success() {
            return Ok(format!("Deleted GitHub issue #{number}"));
        }
        let close = Command::new("gh")
            .current_dir(repo_path)
            .args(["issue", "close", &num_s, "--reason", "not planned"])
            .output()
            .map_err(|e| CoreError::Git(format!("Failed to run gh CLI: {e}")))?;
        if close.status.success() {
            Ok(format!("Closed GitHub issue #{number} (not planned)"))
        } else {
            Err(CoreError::Git(
                String::from_utf8_lossy(&del.stderr).trim().to_string(),
            ))
        }
    }

    /// Pushes a feature branch, opens a PR, squash-merges & deletes the branch,
    /// then switches back to `base_branch` and pulls.
    /// Automatically stashes & restores any unstaged worktree changes (e.g. remaining
    /// lines from partial staging) so `git checkout <base_branch>` never aborts.
    pub fn ship_pr_and_merge(
        repo_path: &Path,
        branch: &str,
        title: &str,
        body: &str,
        base_branch: &str,
    ) -> CoreResult<String> {
        if branch == base_branch || branch == "main" || branch == "master" {
            return Err(CoreError::Git(
                "Checkout a feature branch before creating a Pull Request.".into(),
            ));
        }
        Self::protect(repo_path, "Before shipping")?;
        Self::run_git(repo_path, &["push", "-u", "origin", branch])?;

        let mut pr_cmd = Command::new("gh");
        no_window(&mut pr_cmd);
        let pr = pr_cmd
            .current_dir(repo_path)
            .args([
                "pr",
                "create",
                "--title",
                title,
                "--body",
                body,
                "--base",
                base_branch,
                "--head",
                branch,
            ])
            .output()
            .map_err(|e| CoreError::Git(format!("Failed to run gh pr create: {e}")))?;

        let pr_url = if pr.status.success() {
            String::from_utf8_lossy(&pr.stdout).trim().to_string()
        } else {
            let err = String::from_utf8_lossy(&pr.stderr).trim().to_string();
            if err.contains("already exists") {
                format!("PR for {branch}")
            } else {
                return Err(CoreError::Git(err));
            }
        };

        // Auto-stash any unstaged changes (such as remaining lines after partial staging)
        // before `gh pr merge --delete-branch` switches locally back to `base_branch`.
        let dirty = Self::run_git(repo_path, &["status", "--porcelain"])
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        let stashed = if dirty {
            Self::run_git(
                repo_path,
                &["stash", "push", "-u", "-m", "naxios-auto-stash"],
            )
            .is_ok()
        } else {
            false
        };

        let mut merge_cmd = Command::new("gh");
        no_window(&mut merge_cmd);
        let merge = merge_cmd
            .current_dir(repo_path)
            .args(["pr", "merge", branch, "--squash", "--delete-branch"])
            .output()
            .map_err(|e| CoreError::Git(format!("Failed to run gh pr merge: {e}")))?;

        if !merge.status.success() {
            let err = String::from_utf8_lossy(&merge.stderr).trim().to_string();
            if stashed {
                let _ = Self::run_git(repo_path, &["stash", "pop"]);
            }
            if err.to_ascii_lowercase().contains("not mergeable")
                || err.to_ascii_lowercase().contains("conflict")
            {
                if let Ok((cnt, _)) = Self::merge_from_base(repo_path, base_branch) {
                    if cnt > 0 {
                        return Err(CoreError::Git(format!(
                            "Merge conflict in {cnt} file(s) with {base_branch} — open Git → Conflicts to resolve, then Commit & Ship again."
                        )));
                    }
                }
            }
            return Err(CoreError::Git(err));
        }

        let _ = Self::run_git(repo_path, &["checkout", base_branch]);
        let _ = Self::run_git(repo_path, &["pull", "origin", base_branch]);
        if stashed {
            let _ = Self::run_git(repo_path, &["stash", "pop"]);
        }
        Ok(pr_url)
    }

    pub fn list_github_issues(repo_path: &Path) -> CoreResult<Vec<GitHubIssue>> {
        let output = Command::new("gh")
            .current_dir(repo_path)
            .args([
                "issue",
                "list",
                "--state",
                "all",
                "--limit",
                "50",
                "--json",
                "number,title,body,state,url,labels",
            ])
            .output()
            .map_err(|e| CoreError::Git(format!("Failed to run gh CLI: {e}")))?;

        if !output.status.success() {
            return Err(CoreError::Git(
                String::from_utf8_lossy(&output.stderr).trim().to_string(),
            ));
        }

        let raw = String::from_utf8_lossy(&output.stdout);
        let vals: Vec<serde_json::Value> = serde_json::from_str(&raw)
            .map_err(|e| CoreError::Git(format!("Invalid gh JSON: {e}")))?;

        Ok(vals
            .into_iter()
            .filter_map(|v| {
                let labels = v
                    .get("labels")
                    .and_then(|l| l.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|x| x.get("name").and_then(|n| n.as_str()).map(|s| s.to_string()))
                            .collect()
                    })
                    .unwrap_or_default();
                Some(GitHubIssue {
                    number: v.get("number")?.as_u64()?,
                    title: v.get("title")?.as_str()?.to_string(),
                    body: v
                        .get("body")
                        .and_then(|b| b.as_str())
                        .unwrap_or("")
                        .to_string(),
                    state: v
                        .get("state")
                        .and_then(|s| s.as_str())
                        .unwrap_or("OPEN")
                        .to_string(),
                    url: v.get("url")?.as_str()?.to_string(),
                    labels,
                })
            })
            .collect())
    }

    pub fn list_pull_requests(repo_path: &Path) -> Vec<PullRequestSummary> {
        let Ok(output) = Command::new("gh")
            .current_dir(repo_path)
            .args([
                "pr",
                "list",
                "--state",
                "all",
                "--limit",
                "15",
                "--json",
                "number,title,state,headRefName,url",
            ])
            .output()
        else {
            return vec![];
        };

        if !output.status.success() {
            return vec![];
        }

        let raw = String::from_utf8_lossy(&output.stdout);
        let Ok(vals) = serde_json::from_str::<Vec<serde_json::Value>>(&raw) else {
            return vec![];
        };
        vals.into_iter()
            .filter_map(|v| {
                Some(PullRequestSummary {
                    number: v.get("number")?.as_u64()?,
                    title: v.get("title")?.as_str()?.to_string(),
                    state: v.get("state")?.as_str()?.to_string(),
                    branch: v.get("headRefName")?.as_str()?.to_string(),
                    url: v.get("url")?.as_str()?.to_string(),
                })
            })
            .collect()
    }

    pub fn list_conflicts(repo_path: &Path) -> Vec<ConflictFile> {
        let Ok(out) = Self::run_git(repo_path, &["diff", "--name-only", "--diff-filter=U"]) else {
            return vec![];
        };
        let mut conflicts = Vec::new();
        for line in out.lines() {
            let path = line.trim();
            if path.is_empty() {
                continue;
            }
            let full = repo_path.join(path);
            let blocks = std::fs::read_to_string(&full)
                .map(|c| parse_conflict_blocks(&c))
                .unwrap_or_default();
            conflicts.push(ConflictFile {
                path: path.to_string(),
                blocks,
            });
        }
        conflicts
    }

    pub fn resolve_conflict(
        repo_path: &Path,
        file_path: &str,
        strategy: ConflictResolution,
    ) -> CoreResult<()> {
        let rel = Path::new(file_path);
        if file_path.trim().is_empty()
            || rel.is_absolute()
            || rel.components().any(|c| {
                matches!(
                    c,
                    std::path::Component::ParentDir
                        | std::path::Component::RootDir
                        | std::path::Component::Prefix(_)
                )
            })
        {
            return Err(CoreError::InvalidInput(format!(
                "Invalid conflict path outside repository: {file_path}"
            )));
        }
        match strategy {
            ConflictResolution::Ours => {
                Self::run_git(repo_path, &["checkout", "--ours", "--", file_path])?;
                Self::run_git(repo_path, &["add", "--", file_path])?;
            }
            ConflictResolution::Theirs => {
                Self::run_git(repo_path, &["checkout", "--theirs", "--", file_path])?;
                Self::run_git(repo_path, &["add", "--", file_path])?;
            }
            ConflictResolution::Both => {
                let canon_repo = std::fs::canonicalize(repo_path)
                    .map_err(|e| CoreError::Git(format!("Cannot resolve repo path: {e}")))?;
                let full = canon_repo.join(rel);
                let canon_full = std::fs::canonicalize(&full)
                    .map_err(|e| CoreError::Git(format!("Cannot resolve {file_path}: {e}")))?;
                if !canon_full.starts_with(&canon_repo) {
                    return Err(CoreError::InvalidInput(format!(
                        "Conflict path escapes repository: {file_path}"
                    )));
                }
                let content = std::fs::read_to_string(&canon_full)
                    .map_err(|e| CoreError::Git(format!("Cannot read {file_path}: {e}")))?;
                let resolved = strip_conflict_markers_keep_both(&content);
                std::fs::write(&canon_full, resolved)
                    .map_err(|e| CoreError::Git(format!("Cannot write {file_path}: {e}")))?;
                Self::run_git(repo_path, &["add", "--", file_path])?;
            }
        }
        Ok(())
    }

    /// Runs a user-defined pre-push verification command in the repository directory.
    pub fn run_shell_check(repo_path: &Path, command: &str) -> (bool, String) {
        let output = if cfg!(target_os = "windows") {
            Command::new("cmd")
                .current_dir(repo_path)
                .args(["/C", command])
                .output()
        } else {
            Command::new("sh")
                .current_dir(repo_path)
                .args(["-c", command])
                .output()
        };

        match output {
            Ok(out) => {
                let mut combined = String::from_utf8_lossy(&out.stdout).to_string();
                let stderr = String::from_utf8_lossy(&out.stderr);
                if !stderr.trim().is_empty() {
                    if !combined.is_empty() {
                        combined.push('\n');
                    }
                    combined.push_str(&stderr);
                }
                let trimmed = combined
                    .lines()
                    .rev()
                    .take(1500)
                    .map(|line| {
                        let lower=line.to_ascii_lowercase();
                        if ["authorization:", "password=", "token=", "api_key=", "bearer ", "ghp_", "sk-", "github_pat_"].iter().any(|s|lower.contains(s)){
                            "[redacted]".to_owned()
                        }else{line.chars().take(1000).collect::<String>()}
                    })
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<Vec<_>>()
                    .join("\n");
                (out.status.success(), trimmed)
            }
            Err(e) => (false, format!("Failed to execute check: {e}")),
        }
    }

    /// Demo commits for initial preview when no local repository is attached.
    pub fn demo_commits() -> Vec<CommitEntry> {
        vec![
            CommitEntry {
                hash: "917136c".into(),
                subject: "feat(design,ui): Spatial Liquid Glass redesign & i18n".into(),
                author: "Lizantros".into(),
                relative_time: "12 minutes ago".into(),
            },
            CommitEntry {
                hash: "32ecbef".into(),
                subject: "feat(git,ui): add live file watcher, branches, and PRs".into(),
                author: "Lizantros".into(),
                relative_time: "28 minutes ago".into(),
            },
            CommitEntry {
                hash: "f5f6503".into(),
                subject: "feat(ui): inline issue editing, filters, and Focus Mode".into(),
                author: "Lizantros".into(),
                relative_time: "42 minutes ago".into(),
            },
            CommitEntry {
                hash: "6920c53".into(),
                subject: "feat(design): custom Naxios SVG logo and Lucide icons".into(),
                author: "Lizantros".into(),
                relative_time: "1 hour ago".into(),
            },
        ]
    }

    /// Demo status matching Figma screens 01 & 03 when no dirty files exist in a demo project.
    pub fn demo_status() -> (RepoStatus, FileDiff) {
        let files = vec![
            ChangedFile {
                path: "src/components/PriceComparison.vue".into(),
                file_name: "PriceComparison.vue".into(),
                dir_name: "src/components".into(),
                kind: FileChangeKind::Modified,
                staged: false,
            },
            ChangedFile {
                path: "src/services/prices.js".into(),
                file_name: "prices.js".into(),
                dir_name: "src/services".into(),
                kind: FileChangeKind::Modified,
                staged: false,
            },
            ChangedFile {
                path: "tests/prices.test.js".into(),
                file_name: "prices.test.js".into(),
                dir_name: "tests".into(),
                kind: FileChangeKind::Added,
                staged: false,
            },
        ];

        let status = RepoStatus {
            branch: "feature/PF-024".into(),
            remote: "origin".into(),
            ahead: 0,
            behind: 0,
            files,
            branches: vec![
                "feature/PF-024".into(),
                "feature/PF-023".into(),
                "main".into(),
            ],
            suggestion: Some(CommitSuggestion {
                message: "feat: implement price comparison".into(),
                file_count: 3,
                linked_issue: Some("PF-024".into()),
            }),
        };

        let demo_lines = vec![
                DiffLine {
                    old_line: None,
                    new_line: None,
                    kind: DiffLineKind::HunkHeader,
                    content: "@@ -24,3 +24,9 @@".into(),
                },
                DiffLine {
                    old_line: Some(24),
                    new_line: Some(24),
                    kind: DiffLineKind::Context,
                    content: "const prices = ref([]);".into(),
                },
                DiffLine {
                    old_line: Some(25),
                    new_line: Some(25),
                    kind: DiffLineKind::Context,
                    content: "const loading = ref(false);".into(),
                },
                DiffLine {
                    old_line: None,
                    new_line: Some(26),
                    kind: DiffLineKind::Addition,
                    content: "async function comparePrices(product) {".into(),
                },
                DiffLine {
                    old_line: None,
                    new_line: Some(27),
                    kind: DiffLineKind::Addition,
                    content: "  loading.value = true;".into(),
                },
                DiffLine {
                    old_line: None,
                    new_line: Some(28),
                    kind: DiffLineKind::Addition,
                    content: "  const results = await fetchPrices(product);".into(),
                },
                DiffLine {
                    old_line: None,
                    new_line: Some(29),
                    kind: DiffLineKind::Addition,
                    content: "  prices.value = results.sort(byPrice);".into(),
                },
                DiffLine {
                    old_line: None,
                    new_line: Some(30),
                    kind: DiffLineKind::Addition,
                    content: "  loading.value = false;".into(),
                },
                DiffLine {
                    old_line: None,
                    new_line: Some(31),
                    kind: DiffLineKind::Addition,
                    content: "}".into(),
                },
                DiffLine {
                    old_line: Some(26),
                    new_line: Some(32),
                    kind: DiffLineKind::Context,
                    content: "return { prices, loading };".into(),
                },
            ];
        let demo_blocks = build_code_blocks(&demo_lines);
        let demo_diff = FileDiff {
            path: "src/components/PriceComparison.vue".into(),
            additions: 128,
            deletions: 0,
            lines: demo_lines,
            blocks: demo_blocks,
        };

        (status, demo_diff)
    }
}

fn parse_hunk_old_range(header: &str) -> (u32, u32) {
    // Example: @@ -24,3 +24,9 @@ or @@ -5,0 +6,2 @@ or @@ -10 +10,2 @@
    for part in header.split_whitespace() {
        if let Some(rest) = part.strip_prefix('-') {
            let mut it = rest.split(',');
            let start = it.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(1);
            let count = it.next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(1);
            return (start, count);
        }
    }
    (1, 1)
}

fn split_path(path: &str) -> (String, String) {
    let normalized = path.replace('\\', "/");
    match normalized.rsplit_once('/') {
        Some((dir, file)) => (dir.to_string(), file.to_string()),
        None => (String::new(), normalized),
    }
}

fn char_to_kind(c: char) -> FileChangeKind {
    match c {
        'A' => FileChangeKind::Added,
        'D' => FileChangeKind::Deleted,
        'R' => FileChangeKind::Renamed,
        '?' => FileChangeKind::Untracked,
        _ => FileChangeKind::Modified,
    }
}

pub fn suggest_commit(branch: &str, files: &[ChangedFile]) -> Option<CommitSuggestion> {
    if files.is_empty() {
        return None;
    }
    let linked_issue = extract_issue_key(branch);
    let has_tests = files.iter().any(|f| f.path.contains("test"));
    let all_docs = files.iter().all(|f| f.path.ends_with(".md"));

    let prefix = if all_docs {
        "docs"
    } else if branch.starts_with("fix/") {
        "fix"
    } else {
        "feat"
    };

    let subject = if let Some(first) = files.first() {
        let stem = first
            .file_name
            .split('.')
            .next()
            .unwrap_or(&first.file_name)
            .replace(['_', '-'], " ");
        if has_tests && files.len() > 1 {
            format!("{prefix}: update {stem} and add tests")
        } else {
            format!("{prefix}: update {stem}")
        }
    } else {
        format!("{prefix}: update working tree")
    };

    Some(CommitSuggestion {
        message: subject,
        file_count: files.len(),
        linked_issue,
    })
}

fn extract_issue_key(branch: &str) -> Option<String> {
    let last = branch.rsplit('/').next().unwrap_or(branch);
    let parts: Vec<&str> = last.split('-').collect();
    if parts.len() >= 2
        && parts[0].chars().all(|c| c.is_ascii_alphabetic())
        && parts[1].chars().all(|c| c.is_ascii_digit())
    {
        return Some(format!("{}-{}", parts[0].to_uppercase(), parts[1]));
    }
    None
}

pub fn parse_github_issue_number(url: &str) -> Option<u64> {
    url.trim().trim_end_matches('/').rsplit('/').next()?.parse::<u64>().ok()
}

pub fn parse_conflict_blocks(content: &str) -> Vec<ConflictBlock> {
    let mut blocks = Vec::new();
    let mut state = 0u8; // 0 = normal, 1 = ours, 2 = theirs
    let mut ours_label = String::new();
    let mut ours = Vec::new();
    let mut theirs = Vec::new();

    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("<<<<<<<") {
            state = 1;
            ours_label = rest.trim().to_string();
            ours.clear();
            theirs.clear();
        } else if line.starts_with("=======") && state == 1 {
            state = 2;
        } else if let Some(rest) = line.strip_prefix(">>>>>>>") {
            if state == 2 {
                blocks.push(ConflictBlock {
                    ours_label: ours_label.clone(),
                    theirs_label: rest.trim().to_string(),
                    ours: ours.join("\n"),
                    theirs: theirs.join("\n"),
                });
            }
            state = 0;
        } else if state == 1 {
            ours.push(line);
        } else if state == 2 {
            theirs.push(line);
        }
    }
    blocks
}

pub fn strip_conflict_markers_keep_both(content: &str) -> String {
    content
        .lines()
        .filter(|l| {
            !l.starts_with("<<<<<<<") && !l.starts_with("=======") && !l.starts_with(">>>>>>>")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_github_issue_number_from_url() {
        assert_eq!(
            parse_github_issue_number("https://github.com/Lizantros/Naxios/issues/37"),
            Some(37)
        );
    }

    #[test]
    fn parses_and_resolves_merge_conflicts() {
        let raw = "line1\n<<<<<<< HEAD\nlet a = 1;\n=======\nlet a = 2;\n>>>>>>> feat/x\nline2";
        let blocks = parse_conflict_blocks(raw);
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].ours, "let a = 1;");
        assert_eq!(blocks[0].theirs, "let a = 2;");
        let both = strip_conflict_markers_keep_both(raw);
        assert!(both.contains("let a = 1;"));
        assert!(both.contains("let a = 2;"));
        assert!(!both.contains("<<<<<<<"));
    }

    #[test]
    fn extracts_issue_key_and_suggests_commit() {
        let files = vec![ChangedFile {
            path: "src/prices.rs".into(),
            file_name: "prices.rs".into(),
            dir_name: "src".into(),
            kind: FileChangeKind::Modified,
            staged: false,
        }];
        let s = suggest_commit("feature/PF-024", &files).unwrap();
        assert_eq!(s.linked_issue.as_deref(), Some("PF-024"));
        assert!(s.message.starts_with("feat:"));
    }

    #[test]
    fn inspects_current_naxios_git_repo() {
        let cwd = std::env::current_dir().unwrap();
        assert!(GitService::is_git_repo(&cwd));
        let st = GitService::status(&cwd).unwrap();
        assert!(!st.branch.is_empty());
    }
}
