mod activity;
mod insights;
mod explore;
mod restore;
mod maintenance;
mod schema;
mod catalog;
mod undo;
mod worktrees;
use super::{no_window, CoreError, CoreResult, GitService};
use serde_json::{json, Value};
use std::{path::Path, process::Command};

fn git(path: &Path, args: &[&str]) -> CoreResult<String> {
    GitService::run_git(path, args).map(|s| s.trim_end().to_owned())
}
fn invalid(s: &str) -> CoreError {
    CoreError::InvalidInput(s.into())
}
fn oid(id: &str) -> CoreResult<&str> {
    if matches!(id.len(), 40 | 64) && id.bytes().all(|c| c.is_ascii_hexdigit()) {
        Ok(id)
    } else {
        Err(invalid("Expected a full Git object ID"))
    }
}
fn resolve(path: &Path, name: &str) -> CoreResult<String> {
    if name != "HEAD"
        && !name.starts_with("refs/heads/")
        && !name.starts_with("refs/remotes/")
        && !name.starts_with("refs/tags/")
    {
        return Err(invalid("Select a branch or tag from this repository"));
    }
    if name != "HEAD" {
        git(path, &["check-ref-format", name])?;
    }
    git(
        path,
        &[
            "rev-parse",
            "--verify",
            "--end-of-options",
            &format!("{name}^{{commit}}"),
        ],
    )
}
fn commit_tree(path: &Path, tree: &str, parents: &[&str], message: &str) -> CoreResult<String> {
    let mut args = vec![
        "-c",
        "user.name=Naxios",
        "-c",
        "user.email=checkpoint@naxios.invalid",
        "commit-tree",
        tree,
        "-m",
        message,
    ];
    for parent in parents {
        args.extend(["-p", *parent])
    }
    git(path, &args)
}
struct TempIndex(std::path::PathBuf);
impl Drop for TempIndex {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
impl GitService {
    /// A two-parent snapshot. Parent one is HEAD, parent two records the staged tree.
    /// Use a private index so neither stash nor the live index needs to be swapped.
    pub fn checkpoint(path: &Path, reason: &str, untracked: bool) -> CoreResult<String> {
        let selection = if untracked {
            Some(Self::capture_preview(path)?)
        } else {
            None
        };
        Self::capture_reviewed(path, reason, selection.as_ref())
    }
    pub fn capture_reviewed(
        path: &Path,
        reason: &str,
        review: Option<&Value>,
    ) -> CoreResult<String> {
        let head = resolve(path, "HEAD")?;
        let branch = git(path, &["rev-parse", "--abbrev-ref", "HEAD"])?;
        let index = git(path, &["write-tree"])?;
        let dir = git(path, &["rev-parse", "--absolute-git-dir"])?;
        let temp =
            TempIndex(Path::new(&dir).join(format!("naxios-{}.index", uuid::Uuid::new_v4())));
        let run = |args: &[&str]| -> CoreResult<String> {
            let out = no_window(&mut Command::new("git"))
                .current_dir(path)
                .env("GIT_INDEX_FILE", &temp.0)
                .args(args)
                .output()
                .map_err(|e| CoreError::Git(e.to_string()))?;
            if !out.status.success() {
                return Err(CoreError::Git(
                    String::from_utf8_lossy(&out.stderr).into_owned(),
                ));
            }
            Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
        };
        run(&["read-tree", &index])?;
        run(&["add", "-u", "--", ":/"])?;
        let mut included = 0;
        if let Some(review) = review {
            let current = Self::capture_preview(path)?;
            if current != *review {
                return Err(invalid("Files changed. Review the new file list again."));
            }
            let files = current["files"]
                .as_array()
                .ok_or_else(|| invalid("Missing file list"))?;
            let names: Vec<_> = files
                .iter()
                .filter(|f| f["supported"] == true)
                .filter_map(|f| f["path"].as_str())
                .collect();
            included = names.len();
            for chunk in names.chunks(24) {
                let mut args = vec!["add", "--"];
                let names: Vec<_> = chunk
                    .iter()
                    .map(|file| format!(":(top,literal){file}"))
                    .collect();
                args.extend(names.iter().map(String::as_str));
                run(&args)?;
            }
            if Self::capture_preview(path)? != current {
                return Err(invalid(
                    "New files changed while capturing. Review and retry.",
                ));
            }
        }
        let tree = run(&["write-tree"])?;
        let staged = commit_tree(path, &index, &[&head], "Naxios index")?;
        let message = format!(
            "{reason} · {branch}{}",
            if included > 0 {
                " · includes new files"
            } else {
                ""
            }
        );
        let point = commit_tree(path, &tree, &[&head, &staged], &message)?;
        if resolve(path, "HEAD")? != head || git(path, &["write-tree"])? != index {
            return Err(invalid("Repository changed during capture. Retry."));
        }
        git(
            path,
            &[
                "update-ref",
                &format!("refs/naxios/checkpoints/{point}"),
                &point,
            ],
        )?;
        Ok(point)
    }
    pub(super) fn protect(path: &Path, reason: &str) -> CoreResult<()> {
        // An unborn branch has no parent to restore.
        if resolve(path, "HEAD").is_err() {
            let branch = git(path, &["symbolic-ref", "HEAD"])?;
            if git(path, &["for-each-ref", "--format=%(refname)", &branch])?.is_empty() {
                return Ok(());
            }
        }
        Self::checkpoint(path, reason, false).map(|_| ())
    }
    fn checked_point(path: &Path, id: &str) -> CoreResult<()> {
        let actual = git(
            path,
            &[
                "rev-parse",
                "--verify",
                &format!("refs/naxios/checkpoints/{}", oid(id)?),
            ],
        )?;
        if actual != id {
            return Err(invalid("Checkpoint reference changed"));
        }
        // A normal merge also has two parents. Only accept the private
        // index commit created from this exact base by capture_reviewed.
        let parents = git(path, &["show", "-s", "--format=%P", id])?;
        let pair: Vec<_> = parents.split_whitespace().collect();
        if pair.len() != 2
            || git(path, &["show", "-s", "--format=%P%n%s", pair[1]])?
                != format!("{}\nNaxios index", pair[0])
        {
            return Err(invalid(
                "Invalid checkpoint structure. Choose another checkpoint.",
            ));
        }
        Ok(())
    }
    /// Recover separately so later work is never overwritten.
    pub fn recover(path: &Path, id: &str) -> CoreResult<String> {
        Self::checked_point(path, id)?;
        let base = git(path, &["rev-parse", &format!("{id}^1")])?;
        let staged = git(path, &["rev-parse", &format!("{id}^2^{{tree}}")])?;
        let work = git(path, &["rev-parse", &format!("{id}^{{tree}}")])?;
        // Validate all referenced trees before creating a checkout.
        git(path, &["cat-file", "-e", &work])?;
        git(path, &["cat-file", "-e", &staged])?;
        // Protect active recoveries against concurrent archive transactions.
        Self::run_git_stdin(path, &["update-ref", "--stdin"], format!(
            "verify refs/naxios/checkpoints/{id} {id}\nupdate refs/naxios/pins/{id} {id}\n"
        ).as_bytes())?;
        let destination = Self::isolated_checkout(path, &base, "recovery")?;
        let dest = Path::new(&destination);
        let restore = || -> CoreResult<()> {
            git(dest, &["read-tree", "--reset", "-u", &work])?;
            git(dest, &["read-tree", &staged])?;
            Ok(())
        };
        restore().map_err(|e| {
            CoreError::Git(format!(
                "Incomplete recovery in {destination}. Original untouched. {e}"
            ))
        })?;
        Ok(destination)
    }
    pub fn isolated_checkout(path: &Path, base: &str, label: &str) -> CoreResult<String> {
        oid(base)?;
        if label.is_empty()
            || label.len() > 64
            || !label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return Err(invalid("Use letters, digits or hyphens for the task name"));
        }
        let root = git(path, &["rev-parse", "--show-toplevel"])?;
        let name = format!("naxios-{label}-{}", &uuid::Uuid::new_v4().to_string()[..8]);
        let destination = Path::new(&root).with_file_name(&name);
        if destination.exists() {
            return Err(invalid("Destination already exists"));
        }
        let dest = destination
            .to_str()
            .ok_or_else(|| invalid("Unsupported destination path"))?;
        git(path, &["worktree", "add", "-b", &name, dest, base])?;
        Ok(dest.to_owned())
    }
    pub fn simulate(path: &Path, source: &str, target: &str) -> CoreResult<Value> {
        let theirs = resolve(path, source)?;
        let ours = resolve(path, target)?;
        let branch = git(path, &["symbolic-ref", "-q", "HEAD"]).unwrap_or_default();
        let base = git(path, &["merge-base", &ours, &theirs])
            .map_err(|_| invalid("No shared base. Check for unrelated or shallow histories."))?;
        let counts = git(
            path,
            &[
                "rev-list",
                "--left-right",
                "--count",
                &format!("{ours}...{theirs}"),
            ],
        )?;
        let out = no_window(&mut Command::new("git"))
            .current_dir(path)
            .args([
                "merge-tree",
                "--write-tree",
                "--messages",
                "-z",
                &ours,
                &theirs,
            ])
            .output()
            .map_err(|e| CoreError::Git(e.to_string()))?;
        if !matches!(out.status.code(), Some(0 | 1)) {
            return Err(CoreError::Git(
                String::from_utf8_lossy(&out.stderr).into_owned(),
            ));
        }
        let raw = String::from_utf8_lossy(&out.stdout);
        let mut parts = raw.split('\0');
        let tree = oid(parts.next().unwrap_or(""))?;
        let mut stages = json!({});
        for record in parts.take_while(|s| !s.is_empty()) {
            let (meta, file) = record
                .split_once('\t')
                .ok_or_else(|| invalid("Invalid conflict record"))?;
            if file.contains('\u{fffd}') {
                return Err(invalid("Unsupported conflict path"));
            }
            let mut fields = meta.split_whitespace();
            let mode = fields.next().unwrap_or("");
            let id = oid(fields.next().unwrap_or(""))?;
            let side = match fields.next() {
                Some("1") => "base",
                Some("2") => "ours",
                Some("3") => "theirs",
                _ => return Err(invalid("Invalid conflict stage")),
            };
            stages[file][side] = json!({"id":id,"mode":mode});
        }
        let conflicts: Vec<_> = stages.as_object().unwrap().keys().collect();
        let kind = if !out.status.success() {
            "Conflicts"
        } else if base == theirs {
            "Already integrated"
        } else if base == ours {
            "Fast-forward"
        } else {
            "Clean merge"
        };
        let patch = git(
            path,
            &[
                "diff",
                "--stat",
                "--patch",
                "--no-ext-diff",
                "--no-textconv",
                &ours,
                tree,
                "--",
            ],
        )?;
        Ok(
            json!({"branch":branch,"source":source,"target":target,"ours":ours,"theirs":theirs,"base":base,"kind":kind,"tree":tree,"counts":counts.split_whitespace().collect::<Vec<_>>(),"conflicts":conflicts,"stages":stages,"patch":limit(patch)}),
        )
    }
    pub fn merge_reviewed(path: &Path, request: &Value) -> CoreResult<String> {
        let preview = &request["preview"];
        if request.get("choices").is_none() {
            return Self::apply_preview(path, preview);
        }
        let check = || -> CoreResult<()> {
            let plan = Self::conflict_plan(path, preview, &request["choices"])?;
            if plan != request["plan"] || plan["remaining"] != 0
                || preview["conflicts"].as_array().is_none_or(Vec::is_empty)
                || (preview["target"] != "HEAD" && preview["target"] != preview["branch"])
                || git(path, &["symbolic-ref", "HEAD"])? != preview["branch"]
                || resolve(path, "HEAD")? != preview["ours"]
                || !git(path, &["status", "--porcelain", "--untracked-files=normal"])?.is_empty()
                || !Self::pending_merge(path)?.is_null()
            {
                return Err(invalid("Resolve all files and refresh the preview on a clean target branch."));
            }
            Ok(())
        };
        check()?;
        let tree = oid(request["plan"]["tree"].as_str().unwrap_or(""))?;
        let ours = oid(preview["ours"].as_str().unwrap_or(""))?;
        let theirs = oid(preview["theirs"].as_str().unwrap_or(""))?;
        let backup = Self::checkpoint(path, "Before reviewed conflict resolution", false)?;
        let message = format!("Merge {} with reviewed resolutions\n\nNaxios-Checkpoint: {backup}", preview["source"].as_str().unwrap());
        let commit = git(path, &["commit-tree", tree, "-p", ours, "-p", theirs, "-m", &message])?;
        check()?;
        git(path, &["merge","--ff-only","--no-autostash","--no-overwrite-ignore",&commit])
            .map_err(|e| CoreError::Git(format!("Merge stopped. Checkpoint {backup}. {e}")))?;
        if resolve(path,"HEAD")? != commit || git(path,&["write-tree"])? != tree {
            return Err(invalid(&format!("Unexpected result. Inspect HEAD. Checkpoint {backup}")));
        }
        Ok(format!("Merged and verified. Checkpoint {backup}"))
    }

    /// Only apply the exact reviewed tips to the current branch. A moved source
    /// cannot introduce unreviewed changes because merge receives an object ID.
    pub fn apply_preview(path: &Path, preview: &Value) -> CoreResult<String> {
        let source = preview["source"]
            .as_str()
            .ok_or_else(|| invalid("Missing source"))?;
        let target = preview["target"]
            .as_str()
            .ok_or_else(|| invalid("Missing target"))?;
        let current = Self::simulate(path, source, target)?;
        if current != *preview
            || current["branch"] == ""
            || (target != "HEAD" && current["branch"] != target)
            || !matches!(
                current["kind"].as_str(),
                Some("Fast-forward" | "Clean merge")
            )
        {
            return Err(invalid(
                "Preview is stale or cannot be applied. Refresh both revisions.",
            ));
        }
        let ensure_clean = || -> CoreResult<()> {
            if !git(path, &["status", "--porcelain", "--untracked-files=normal"])?.is_empty()
                || resolve(path, "HEAD")? != current["ours"]
                || resolve(path, source)? != current["theirs"]
                || git(path, &["symbolic-ref", "HEAD"])? != current["branch"]
            {
                return Err(invalid(
                    "Branch or working files changed. A clean checkout is required.",
                ));
            }
            Ok(())
        };
        ensure_clean()?;
        let backup = Self::checkpoint(path, "Before reviewed merge", false)?;
        ensure_clean()?;
        let mode = if current["kind"] == "Fast-forward" {
            "--ff-only"
        } else {
            "--no-ff"
        };
        let tip = current["theirs"]
            .as_str()
            .ok_or_else(|| invalid("Missing tip"))?;
        git(
            path,
            &[
                "merge",
                "--no-edit",
                "--no-autostash",
                "--no-overwrite-ignore",
                mode,
                tip,
            ],
        )
        .map_err(|e| CoreError::Git(format!("Merge stopped. Checkpoint {backup}. {e}")))?;
        if git(path, &["rev-parse", "HEAD^{tree}"])? != current["tree"] {
            return Err(CoreError::Git(format!(
                "Result differs from preview. Inspect HEAD before pushing. Checkpoint {backup}"
            )));
        }
        Ok(format!("Merged and verified. Checkpoint {backup}"))
    }
    fn index_preview(path: &Path, id: &str) -> CoreResult<Value> {
        Self::checked_point(path, id)?;
        let head = resolve(path, "HEAD")?;
        let original = git(path, &["rev-parse", &format!("{id}^1")])?;
        if head != original {
            return Err(invalid(
                "HEAD differs from the checkpoint. Recover in a new worktree instead.",
            ));
        }
        let before = git(path, &["write-tree"])?;
        let after = git(path, &["rev-parse", &format!("{id}^2^{{tree}}")])?;
        let patch = Self::run_git(
            path,
            &[
                "diff",
                "--no-color",
                "--no-renames",
                "--src-prefix=a/",
                "--dst-prefix=b/",
                "--no-ext-diff",
                "--no-textconv",
                &before,
                &after,
                "--",
            ],
        )?;
        let hunks = super::groups::undo_hunks(&patch);
        Ok(
            json!({"id":id,"head":head,"before":before,"after":after,"patch":limit(patch),"hunks":hunks}),
        )
    }
    pub fn restore_hunk(path: &Path, review: &Value, n: usize) -> CoreResult<String> {
        let id = review["id"]
            .as_str()
            .ok_or_else(|| invalid("Missing checkpoint"))?;
        let current = Self::index_preview(path, id)?;
        if current != *review {
            return Err(invalid("Staging changed. Review again."));
        }
        let patch = current["hunks"][n]
            .as_str()
            .ok_or_else(|| invalid("Invalid hunk"))?;
        Self::run_git_stdin(
            path,
            &["apply", "--cached", "--check", "--whitespace=nowarn", "-"],
            patch.as_bytes(),
        )?;
        let backup = Self::checkpoint(path, "Before restoring one hunk", false)?;
        if Self::index_preview(path, id)? != current {
            return Err(invalid("Staging changed. Review again."));
        }
        Self::run_git_stdin(
            path,
            &["apply", "--cached", "--whitespace=nowarn", "-"],
            patch.as_bytes(),
        )?;
        Ok(format!("Restored one staged hunk. Backup {}", &backup[..8]))
    }
    pub fn restore_index(path: &Path, review: &Value) -> CoreResult<String> {
        let id = review["id"]
            .as_str()
            .ok_or_else(|| invalid("Missing checkpoint"))?;
        if Self::index_preview(path, id)? != *review || review["before"] == review["after"] {
            return Err(invalid(
                "Index changed or already matches. Refresh the preview.",
            ));
        }
        let backup = Self::checkpoint(path, "Before restoring staging", false)?;
        if Self::index_preview(path, id)? != *review {
            return Err(invalid("Staging changed. Review again."));
        }
        let tree = review["after"]
            .as_str()
            .ok_or_else(|| invalid("Missing tree"))?;
        // No -u flag. Only the index is replaced, leaving all working files alone.
        git(path, &["read-tree", tree])?;
        if git(path, &["write-tree"])? != tree {
            return Err(CoreError::Git(format!(
                "Index changed after restoration. Checkpoint {backup}"
            )));
        }
        Ok(format!(
            "Staging restored. Working files unchanged. Backup {}",
            &backup[..8]
        ))
    }
    pub fn inspect(path: &Path, action: &str, a: &str, b: &str) -> CoreResult<Value> {
        match action {
            "action_history" => Self::action_history(path),
            "pending_merge" => Self::pending_merge(path),
            "conflict_file" | "conflict_plan" => {
                let review =
                    serde_json::from_str(a).map_err(|_| invalid("Expected merge preview"))?;
                if action == "conflict_file" {
                    Self::conflict_file(path, &review, b)
                } else {
                    Self::conflict_plan(
                        path,
                        &review,
                        &serde_json::from_str(b).map_err(|_| invalid("Expected choices"))?,
                    )
                }
            }
            "branch_inventory" => Self::branch_inventory(path),
            "revert_preview" => Self::revert_preview(path, a, b),
            "capture_preview" => Self::capture_preview(path),
            "catalog" => Self::catalog(path),
            "point_files" => Self::point_files(path, a),
            "point_diff" => Self::point_diff(path, a, b),
            "refs" => Ok(json!(git(
                path,
                &[
                    "for-each-ref",
                    "--format=%(refname)",
                    "refs/heads",
                    "refs/remotes",
                    "refs/tags"
                ]
            )?
            .lines()
            .collect::<Vec<_>>())),
            "simulate" => Self::simulate(path, a, b),
            "index_preview" => Self::index_preview(path, a),
            "points" => Ok(json!(git(
                path,
                &[
                    "for-each-ref",
                    "--sort=-creatordate",
                    "--format=%(objectname)%09%(creatordate:iso8601-strict)%09%(subject)",
                    "refs/naxios/checkpoints"
                ]
            )?
            .lines()
            .map(|s| s.splitn(3, '\t').collect::<Vec<_>>())
            .collect::<Vec<_>>())),
            "point" => {
                Self::checked_point(path, a)?;
                let diff = |from: &str, to: &str| {
                    git(
                        path,
                        &["diff", "--no-ext-diff", "--no-textconv", from, to, "--"],
                    )
                };
                Ok(json!(limit(format!(
                    "Staged\n{}\n\nWorking files\n{}",
                    diff(&format!("{a}^1"), &format!("{a}^2"))?,
                    diff(&format!("{a}^2"), a)?
                ))))
            }
            "worktrees" => Ok(json!(git(path, &["worktree", "list", "--porcelain"])?)),
            "health" => Self::health(path),
            "schema_docs" => schema::inspect(path,a),
            "revision_tree" | "revision_file" | "revision_compare" | "symbol_history" => explore::browse(path,action,a,b),
            "restore_preview" => Self::restore_preview(path,&serde_json::from_str(a).map_err(|_|invalid("Missing restore options"))?),
            "release_preview" => explore::release(path,a,b),
            "since_tag" => Self::since_tag(path,a),
            "source_lines" => Self::source_lines(path,a,b),
            "worktree_preview" => Self::worktree_preview(path, a, b),
            "worktree_inventory" => Self::worktree_inventory(path),
            "worktree_overlaps" => Self::overlaps(path),
            "history" => {
                let count = a.parse::<usize>().unwrap_or(100).clamp(1, 2000);
                let rows = git(
                    path,
                    &[
                        "log",
                        "--branches",
                        "--tags",
                        "--remotes",
                        "--topo-order",
                        "--decorate=short",
                        "--decorate-refs=refs/heads/*",
                        "--decorate-refs=refs/remotes/*",
                        "--decorate-refs=refs/tags/*",
                        &format!("-{count}"),
                        "--format=%H%x09%P%x09%as%x09%an%x09%D%x09%s",
                        "--",
                    ],
                )?;
                Ok(json!(rows
                    .lines()
                    .map(|s| s.splitn(6, '\t').collect::<Vec<_>>())
                    .collect::<Vec<_>>()))
            }
            "containing_refs" => {
                let refs = git(
                    path,
                    &[
                        "for-each-ref",
                        "--contains",
                        oid(a)?,
                        "--format=%(refname)",
                        "refs/heads",
                        "refs/remotes",
                        "refs/tags",
                    ],
                )?;
                Ok(json!(refs
                    .lines()
                    .map(|r| r.strip_prefix("refs/").unwrap_or(r))
                    .collect::<Vec<_>>()))
            }
            "commit_diff" => {
                oid(a)?;
                let parents = git(path, &["show", "-s", "--format=%P", a, "--"])?;
                let patch = if b.is_empty() && parents.is_empty() {
                    git(
                        path,
                        &[
                            "show",
                            "--no-ext-diff",
                            "--no-textconv",
                            "--format=",
                            a,
                            "--",
                        ],
                    )?
                } else if parents.split_whitespace().any(|id| id == b) {
                    git(
                        path,
                        &["diff", "--no-ext-diff", "--no-textconv", b, a, "--"],
                    )?
                } else {
                    return Err(invalid("Choose a parent of the selected commit"));
                };
                Ok(json!(limit(patch)))
            }
            _ => Err(invalid("Unknown Git inspection")),
        }
    }
}
fn limit(mut text: String) -> String {
    if text.len() > 256_000 {
        let mut end = 256_000;
        while !text.is_char_boundary(end) {
            end -= 1
        }
        text.truncate(end);
        text.push_str("\n[Preview truncated at 256 KB]");
    }
    text
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::PathBuf};
    pub(super) struct Fixture(pub(super) PathBuf);
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    impl Fixture {
        pub(super) fn new() -> Self {
            // Keep all test repositories under the build output, including on
            // Windows where Git may lack access to the user's temp directory.
            let root = std::env::current_exe().unwrap();
            let f = Self(
                root.parent()
                    .unwrap()
                    .join(format!("nx-{}", &uuid::Uuid::new_v4().to_string()[..8])),
            );
            let root = f.0.join("repo");
            fs::create_dir_all(&root).unwrap();
            for args in [
                &["init", "-b", "main"][..],
                &["config", "user.name", "Test"],
                &["config", "user.email", "test@example.invalid"],
                &["config", "core.autocrlf", "false"],
                &["config", "commit.gpgsign", "false"],
            ] {
                git(&root, args).unwrap();
            }
            fs::write(root.join("file"), "base\n").unwrap();
            fs::write(root.join(".gitignore"), "private\n").unwrap();
            git(&root, &["add", "."]).unwrap();
            git(&root, &["commit", "-m", "base"]).unwrap();
            f
        }
    }
    #[test]
    fn history_is_read_only_preserves_bytes_and_handles_renames() {
        let f=Fixture::new();
        let p=f.0.join("repo");
        let read=|what:&str,a:&str,b:&str| GitService::inspect(&p,what,a,b);
        let save=|msg:&str|{
            git(&p,&["add","-A"]).unwrap();
            git(&p,&["commit","-m",msg]).unwrap();
            resolve(&p,"HEAD").unwrap()
        };
        fs::write(p.join("old name.rs"),"fn sum() {\n    foo();\n}\n\n").unwrap();
        fs::write(p.join("opaque"),[0,255,32]).unwrap();
        let first=save("feat: initial");
        fs::rename(p.join("old name.rs"),p.join("new.rs")).unwrap();
        fs::write(p.join("new.rs"),"fn sum() {\n    bar();\n}\n\n").unwrap();
        let next=save("fix: adjust");
        fs::write(p.join("new.rs"),"local edits").unwrap();
        assert_eq!(read("revision_tree",&first,"old").unwrap()["files"],json!(["old name.rs"]));
        assert_eq!(read("revision_file",&first,"old name.rs").unwrap()["text"],"fn sum() {\n    foo();\n}\n\n");
        assert!(read("revision_file",&next,"old name.rs").is_err());
        assert!(read("revision_file",&next,"../file").is_err());
        assert!(read("revision_tree",&"f".repeat(40),"").is_err());
        let binary=read("revision_file",&next,"opaque").unwrap();
        assert_eq!(binary["bytes"],3);
        assert!(binary["oid"].is_string()&&binary["text"].is_null());
        let diff=read("revision_compare",&first,&json!({"revision":next,"before":"old name.rs","after":"new.rs"}).to_string()).unwrap();
        let patch=diff["patch"].as_str().unwrap();
        assert!(patch.contains("-    foo();")&&patch.contains("+    bar();"));
        let args=json!({"path":"new.rs","symbol":"sum"}).to_string();
        let history=read("symbol_history",&next,&args).unwrap();
        assert!(history["log"].as_str().unwrap().contains("fix: adjust"));
        assert_eq!(fs::read_to_string(p.join("new.rs")).unwrap(),"local edits");
        fs::write(p.join("new.rs"),"fn sum() {}\nfn sum() {}\n").unwrap();
        save("test: duplicate");
        assert!(read("symbol_history","HEAD",&args).is_err());
    }

    #[test]
    fn release_preview_uses_exact_range_and_requires_manual_decisions() {
        let f=Fixture::new();
        let p=f.0.join("repo");
        let plan=|tag:&str,end:&str| GitService::inspect(&p,"release_preview",tag,end);
        let save=|msg:&str|{
            git(&p,&["commit","--allow-empty","-m",msg]).unwrap();
            resolve(&p,"HEAD").unwrap()
        };
        assert!(plan("missing","").is_err());
        git(&p,&["tag","v1.2.3"]).unwrap();
        assert!(plan("v1.2.3","").unwrap()["suggested"].is_null());
        let patch=save("fix: correct");
        let feature=save("feat(ui): show");
        let major=save("refactor: change\n\nBREAKING CHANGE: protocol");
        save("unclassified");
        assert_eq!(plan("v1.2.3",&patch).unwrap()["suggested"],"v1.2.4");
        let preview=plan("v1.2.3",&feature).unwrap();
        assert_eq!(preview["suggested"],"v1.3.0");
        assert_eq!(preview["changes"].as_array().unwrap().len(),2);
        assert_eq!(plan("v1.2.3",&major).unwrap()["suggested"],"v2.0.0");
        assert!(plan("v1.2.3","").unwrap()["suggested"].is_null());
        git(&p,&["tag","v1.3.0"]).unwrap();
        assert!(plan("v1.2.3",&feature).unwrap()["suggested"].is_null());
    }
    #[test]
    fn checkpoint_captures_identical_diffs_and_browses_deleted_files() {
        let f = Fixture::new();
        let p = f.0.join("repo");
        fs::write(p.join("file"), "first\n").unwrap();
        git(&p, &["add", "file"]).unwrap();
        fs::write(p.join("file"), "second\n").unwrap();
        fs::remove_file(p.join(".gitignore")).unwrap();
        let id = GitService::checkpoint(&p, "test", false).unwrap();
        let files = GitService::inspect(&p, "point_files", &id, "").unwrap();
        assert_eq!(files[0]["working"], "D");
        assert_eq!(files[1]["staged"], "M");
        assert_eq!(files[1]["working"], "M");
        let deleted = GitService::inspect(&p, "point_diff", &id, ".gitignore").unwrap();
        assert!(deleted["working"].as_str().unwrap().contains("-private"));
        let dest = PathBuf::from(GitService::recover(&p, &id).unwrap());
        assert!(GitService::catalog(&p).unwrap().as_array().unwrap().iter().any(|row|row["id"]==id && row["pinned"]==true));
        for args in [
            vec!["diff", "--binary"],
            vec!["diff", "--binary", "--cached"],
        ] {
            assert_eq!(
                GitService::run_git(&p, &args).unwrap(),
                GitService::run_git(&dest, &args).unwrap()
            );
        }
    }
    #[test]
    fn malformed_checkpoint_leaves_new_edits_and_valid_recovery_intact() {
        let f = Fixture::new();
        let p = f.0.join("repo");
        fs::write(p.join("file"), "saved").unwrap();
        let valid = GitService::checkpoint(&p, "valid", false).unwrap();
        let bad = git(&p, &["rev-parse", "HEAD"]).unwrap();
        git(
            &p,
            &[
                "update-ref",
                &format!("refs/naxios/checkpoints/{bad}"),
                &bad,
            ],
        )
        .unwrap();
        fs::write(p.join("file"), "new work").unwrap();
        let before = git(&p, &["worktree", "list", "--porcelain"]).unwrap();
        assert!(GitService::recover(&p, &bad).is_err());
        assert_eq!(
            before,
            git(&p, &["worktree", "list", "--porcelain"]).unwrap()
        );
        let recovered = GitService::recover(&p, &valid).unwrap();
        assert_eq!(
            fs::read(Path::new(&recovered).join("file")).unwrap(),
            b"saved"
        );
        assert_eq!(fs::read(p.join("file")).unwrap(), b"new work");
    }
    #[test]
    fn ordinary_merge_cannot_impersonate_a_checkpoint() {
        let f = Fixture::new();
        let p = f.0.join("repo");
        let tree = git(&p, &["write-tree"]).unwrap();
        let other = commit_tree(&p, &tree, &["HEAD"], "ordinary commit").unwrap();
        let merge = commit_tree(&p, &tree, &["HEAD", &other], "merge").unwrap();
        git(
            &p,
            &[
                "update-ref",
                &format!("refs/naxios/checkpoints/{merge}"),
                &merge,
            ],
        )
        .unwrap();
        let before = git(&p, &["worktree", "list"]).unwrap();
        assert!(GitService::recover(&p, &merge).is_err());
        assert!(GitService::index_preview(&p, &merge).is_err());
        assert_eq!(git(&p, &["worktree", "list"]).unwrap(), before);
    }
    #[test]
    fn checkpoint_catalog_persists_and_is_repository_local() {
        let f = Fixture::new();
        let other = Fixture::new();
        let p = f.0.join("repo");
        let q = other.0.join("repo");
        git(&p, &["branch", "next"]).unwrap();
        GitService::switch_branch(&p, "next").unwrap();
        let rows = GitService::catalog(&p.canonicalize().unwrap()).unwrap();
        let row = &rows[0];
        assert!(row["title"].as_str().unwrap().contains("Before switch"));
        assert!(row["title"].as_str().unwrap().ends_with("main"));
        assert!(row["date"].as_u64().unwrap() > 0);
        let id = row["id"].as_str().unwrap();
        assert_eq!(GitService::catalog(&q).unwrap(), json!([]));
        assert!(GitService::recover(&q, id).is_err());
        assert!(GitService::inspect(&q, "point_files", id, "").is_err());
    }
    #[test]
    fn retired_branch_preserves_tracking_and_rejects_reused_name() {
        let f = Fixture::new();
        let p = f.0.join("repo");
        git(&p, &["branch", "--track", "topic", "main"]).unwrap();
        let rows = GitService::branch_inventory(&p).unwrap();
        assert!(GitService::move_local_branch(&p, &rows[0], "").is_err());
        GitService::move_local_branch(&p, &rows[1], "").unwrap();
        let retired = GitService::branch_inventory(&p).unwrap()[1].clone();
        git(&p, &["branch", "topic"]).unwrap();
        assert!(GitService::move_local_branch(&p, &retired, "topic").is_err());
        GitService::move_local_branch(&p, &retired, "returned").unwrap();
        assert_eq!(git(&p, &["rev-parse", "returned"]).unwrap(), rows[1]["tip"]);
        assert_eq!(
            git(&p, &["rev-parse", "--abbrev-ref", "returned@{u}"]).unwrap(),
            "main"
        );
    }
    #[test]
    fn revert_preserves_history_and_rejects_stale_work() {
        let f = Fixture::new();
        let p = f.0.join("repo");
        let base = resolve(&p, "HEAD").unwrap();
        fs::write(p.join("file"), "edit").unwrap();
        git(&p, &["commit", "-am", "edit"]).unwrap();
        let id = resolve(&p, "HEAD").unwrap();
        let review = GitService::revert_preview(&p, &id, &base).unwrap();
        fs::write(p.join("file"), "later").unwrap();
        assert!(GitService::apply_revert(&p, &review).is_err());
        assert_eq!(fs::read(p.join("file")).unwrap(), b"later");
        fs::write(p.join("file"), "edit").unwrap();
        GitService::apply_revert(&p, &review).unwrap();
        assert_eq!(git(&p, &["rev-parse", "HEAD^"]).unwrap(), id);
        assert_eq!(fs::read(p.join("file")).unwrap(), b"base\n");
        assert!(GitService::apply_revert(&p, &review).is_err());
    }
    #[test]
    fn merge_revert_uses_selected_mainline() {
        let f = Fixture::new();
        let p = f.0.join("repo");
        git(&p, &["switch", "-c", "side"]).unwrap();
        fs::write(p.join("file"), "side").unwrap();
        git(&p, &["commit", "-am", "side"]).unwrap();
        git(&p, &["switch", "main"]).unwrap();
        fs::write(p.join("extra"), "main").unwrap();
        git(&p, &["add", "extra"]).unwrap();
        git(&p, &["commit", "-m", "main"]).unwrap();
        git(&p, &["merge", "--no-edit", "side"]).unwrap();
        let id = resolve(&p, "HEAD").unwrap();
        let review =
            GitService::revert_preview(&p, &id, &resolve(&p, "refs/heads/side").unwrap()).unwrap();
        assert_eq!(review["mainline"], 2);
        GitService::apply_revert(&p, &review).unwrap();
        assert!(!p.join("extra").exists());
        assert_eq!(fs::read(p.join("file")).unwrap(), b"side");
    }
    #[test]
    fn named_push_only_sends_the_selected_tip() {
        let f = Fixture::new();
        let p = f.0.join("repo");
        let remote = f.0.join("remote.git");
        git(&p, &["init", "--bare", "../remote.git"]).unwrap();
        git(&p, &["remote", "add", "origin", "../remote.git"]).unwrap();
        git(&p, &["branch", "feature/topic"]).unwrap();
        git(&p, &["commit", "--allow-empty", "-m", "unrelated"]).unwrap();
        GitService::push_named_branch(&p, "feature/topic").unwrap();
        assert_eq!(
            resolve(&remote, "refs/heads/feature/topic").unwrap(),
            resolve(&p, "refs/heads/feature/topic").unwrap()
        );
        assert!(resolve(&remote, "refs/heads/main").is_err());
        assert!(GitService::push_named_branch(&p, "main:other").is_err());
    }
    #[test]
    fn conflicting_revert_is_preview_only() {
        let f = Fixture::new();
        let p = f.0.join("repo");
        let base = resolve(&p, "HEAD").unwrap();
        fs::write(p.join("file"), "edit\n").unwrap();
        git(&p, &["commit", "-am", "edit"]).unwrap();
        let id = resolve(&p, "HEAD").unwrap();
        fs::write(p.join("file"), "later\n").unwrap();
        git(&p, &["commit", "-am", "later"]).unwrap();
        let head = resolve(&p, "HEAD").unwrap();
        let review = GitService::revert_preview(&p, &id, &base).unwrap();
        assert_eq!(review["conflicts"][0], "file");
        assert!(GitService::apply_revert(&p, &review).is_err());
        assert_eq!(resolve(&p, "HEAD").unwrap(), head);
        assert!(git(&p, &["status", "--porcelain"]).unwrap().is_empty());
    }
    #[test]
    fn failed_checkpoint_prevents_staging() {
        let f = Fixture::new();
        let p = f.0.join("repo");
        fs::write(p.join("file"), "new").unwrap();
        git(&p, &["update-ref", "refs/naxios/checkpoints", "HEAD"]).unwrap();
        let before = git(&p, &["write-tree"]).unwrap();
        let err = GitService::stage_file(&p, "file").unwrap_err();
        assert!(err.to_string().contains("refs/naxios/checkpoints"));
        git(&p, &["branch", "next"]).unwrap();
        assert!(GitService::switch_branch(&p, "next").is_err());
        assert_eq!(git(&p, &["branch", "--show-current"]).unwrap(), "main");
        assert!(GitService::unstage_file(&p, "file").is_err());
        let err = GitService::merge_from_base(&p, "main").unwrap_err();
        assert!(err.to_string().contains("refs/naxios/checkpoints"));
        assert_eq!(git(&p, &["write-tree"]).unwrap(), before);
        assert_eq!(fs::read(p.join("file")).unwrap(), b"new");
    }
    #[test]
    fn preflight_checks_size_ignored_paths_and_staleness() {
        let f = Fixture::new();
        let p = f.0.join("repo");
        fs::write(p.join("private"), "excluded").unwrap();
        fs::write(p.join("small [1]"), [1, 2, 3]).unwrap();
        let sparse = fs::File::create(p.join("large")).unwrap();
        sparse.set_len(51 * 1024 * 1024).unwrap();
        drop(sparse);
        let review = GitService::capture_preview(&p).unwrap();
        assert_eq!(review["files"][0]["large"], true);
        assert_eq!(review["total"], 51 * 1024 * 1024 + 3);
        assert_eq!(review["ignored"], json!(["private"]));
        fs::remove_file(p.join("large")).unwrap();
        assert!(GitService::capture_reviewed(&p, "manual", Some(&review)).is_err());
        assert_eq!(GitService::catalog(&p).unwrap(), json!([]));
        let current = GitService::capture_preview(&p).unwrap();
        let id = GitService::capture_reviewed(&p, "manual", Some(&current)).unwrap();
        assert_eq!(
            git(&p, &["ls-tree", "--name-only", &id, "--", "small [1]"]).unwrap(),
            "small [1]"
        );
    }
    #[test]
    fn archive_is_reversible_and_protects_pins_and_recent_work() {
        let f = Fixture::new();
        let p = f.0.join("repo");
        let fresh = GitService::checkpoint(&p, "recent", false).unwrap();
        assert!(GitService::archive_points(&p, &[fresh.clone()], 1).is_err());
        let mut old = vec![];
        for title in ["archivable", "pinned"] {
            let output = no_window(&mut Command::new("git"))
                .current_dir(&p)
                .env("GIT_COMMITTER_DATE", "2001-01-01T00:00:00Z")
                .args([
                    "commit-tree",
                    "HEAD^{tree}",
                    "-p",
                    "HEAD",
                    "-p",
                    &format!("{fresh}^2"),
                    "-m",
                    title,
                ])
                .output()
                .unwrap();
            assert!(output.status.success());
            let id = String::from_utf8(output.stdout).unwrap().trim().to_owned();
            git(
                &p,
                &["update-ref", &format!("refs/naxios/checkpoints/{id}"), &id],
            )
            .unwrap();
            old.push(id);
        }
        GitService::set_pin(&p, &old[1], true).unwrap();
        assert!(GitService::archive_points(&p, &old, 10).is_err());
        GitService::checked_point(&p, &old[0]).unwrap();
        GitService::archive_points(&p, &old[..1], 10).unwrap();
        assert!(GitService::checked_point(&p, &old[0]).is_err());
        GitService::checked_point(&p, &old[1]).unwrap();
        GitService::unarchive_point(&p, &old[0]).unwrap();
        GitService::checked_point(&p, &old[0]).unwrap();
        GitService::set_pin(&p, &old[1], false).unwrap();
        GitService::checked_point(&p, &fresh).unwrap();
    }
    #[test]
    fn restore_separate_index_binary_untracked_and_ignored() {
        let f = Fixture::new();
        let p = f.0.join("repo");
        fs::write(p.join("file"), "stage\n").unwrap();
        git(&p, &["add", "file"]).unwrap();
        fs::write(p.join("file"), "work\n").unwrap();
        fs::write(p.join("new file"), [0, 255, 1]).unwrap();
        fs::write(p.join("private"), "secret").unwrap();
        let status = git(&p, &["status", "--porcelain"]).unwrap();
        let id = GitService::checkpoint(&p, "test", true).unwrap();
        assert_eq!(git(&p, &["status", "--porcelain"]).unwrap(), status);
        assert_eq!(GitService::inspect(&p, "points", "", "").unwrap()[0][0], id);
        fs::write(p.join("file"), "later").unwrap();
        let dest = PathBuf::from(GitService::recover(&p, &id).unwrap());
        assert!(GitService::catalog(&p).unwrap().as_array().unwrap().iter().any(|row|row["id"]==id && row["pinned"]==true));
        assert_eq!(git(&dest, &["show", ":file"]).unwrap(), "stage");
        assert_eq!(fs::read(dest.join("file")).unwrap(), b"work\n");
        assert_eq!(fs::read(dest.join("new file")).unwrap(), [0, 255, 1]);
        assert!(!dest.join("private").exists());
        assert_eq!(fs::read(p.join("file")).unwrap(), b"later");
        assert_eq!(git(&dest, &["status", "--porcelain"]).unwrap(), status);
        assert!(GitService::recover(&p, "--help").is_err());
    }
    #[test]
    fn restore_one_hunk_preserves_other_staging_and_work() {
        let f = Fixture::new();
        let p = f.0.join("repo");
        let base = (0..30).map(|n| format!("row {n}\n")).collect::<String>();
        fs::write(p.join("file"), &base).unwrap();
        git(&p, &["add", "file"]).unwrap();
        let id = GitService::checkpoint(&p, "original", false).unwrap();
        let keep = base.replace("row 28", "keep");
        fs::write(p.join("file"), keep.replace("row 1\n", "undo\n")).unwrap();
        git(&p, &["add", "file"]).unwrap();
        fs::write(p.join("file"), "later work").unwrap();
        let review = GitService::index_preview(&p, &id).unwrap();
        assert_eq!(review["hunks"].as_array().unwrap().len(), 2);
        GitService::restore_hunk(&p, &review, 0).unwrap();
        assert!(GitService::restore_hunk(&p, &review, 1).is_err());
        assert_eq!(GitService::run_git(&p, &["show", ":file"]).unwrap(), keep);
        assert_eq!(fs::read(p.join("file")).unwrap(), b"later work");
    }
    #[test]
    fn restore_index_only_and_reject_a_stale_preview() {
        let f = Fixture::new();
        let p = f.0.join("repo");
        fs::write(p.join("file"), "staged").unwrap();
        GitService::stage_file(&p, "file").unwrap();
        let id = GitService::inspect(&p, "points", "", "").unwrap()[0][0]
            .as_str()
            .unwrap()
            .to_owned();
        let stale = GitService::index_preview(&p, &id).unwrap();
        fs::write(p.join("file"), "changed").unwrap();
        git(&p, &["add", "file"]).unwrap();
        assert!(GitService::restore_index(&p, &stale).is_err());
        let preview = GitService::index_preview(&p, &id).unwrap();
        fs::write(p.join("file"), "later").unwrap();
        GitService::restore_index(&p, &preview).unwrap();
        assert_eq!(git(&p, &["show", ":file"]).unwrap(), "base");
        assert_eq!(fs::read(p.join("file")).unwrap(), b"later");
        assert!(git(&p, &["diff", "--cached"]).unwrap().is_empty());
    }
    #[test]
    fn staged_dependency_fix_keeps_unrelated_edits_out_of_index(){
        let f=Fixture::new();
        let p=f.0.join("repo");
        fs::write(p.join("auth.ts"),"export function oldName() {}\n").unwrap();
        fs::write(p.join("client.ts"),"import {oldName} from './auth'\noldName()\n").unwrap();
        git(&p,&["add","auth.ts","client.ts"]).unwrap();
        git(&p,&["commit","-m","baseline"]).unwrap();
        fs::write(p.join("auth.ts"),"export function login() {}\n").unwrap();
        fs::write(p.join("client.ts"),"import {login} from './auth'\nlogin()\n").unwrap();
        fs::write(p.join("file"),"unrelated\n").unwrap();
        git(&p,&["add","client.ts"]).unwrap();
        let plan=GitService::group_preview(&p).unwrap();
        assert_eq!(plan["imports"][":client.ts"][0],"import {login} from './auth'");
        let provider=plan["blocks"].as_array().unwrap().iter().position(|b|b["file"]=="auth.ts").unwrap();
        let version=plan["version"].as_str().unwrap();
        GitService::stage_group(&p,version,&[provider]).unwrap();
        assert!(GitService::stage_group(&p,version,&[provider]).is_err());
        assert_eq!(git(&p,&["diff","--name-only"]).unwrap(),"file");
        assert_eq!(git(&p,&["diff","--cached","--name-only"]).unwrap(),"auth.ts\nclient.ts");
        let after=GitService::group_preview(&p).unwrap();
        assert_ne!(after["version"],plan["version"]);
        assert_eq!(after["blocks"].as_array().unwrap().len(),1);
    }
    #[test]
    fn independent_blocks_in_one_file_and_stale_protection() {
        let f = Fixture::new();
        let p = f.0.join("repo");
        let original = (0..40).map(|i| format!("line {i}\n")).collect::<String>();
        fs::write(p.join("file"), &original).unwrap();
        git(&p, &["commit", "-am", "fixture"]).unwrap();
        let first = original.replace("line 2\n", "one\n");
        let both = first.replace("line 34\n", "two\n");
        fs::write(p.join("file"), &both).unwrap();
        let plan = GitService::group_preview(&p).unwrap();
        assert_eq!(plan["blocks"].as_array().unwrap().len(), 2);
        let version = plan["version"].as_str().unwrap();
        GitService::stage_group(&p, version, &[0]).unwrap();
        assert_eq!(git(&p, &["show", ":file"]).unwrap(), first.trim_end());
        assert_eq!(fs::read_to_string(p.join("file")).unwrap(), both);
        assert!(GitService::stage_group(&p, version, &[1]).is_err());
        assert!(git(&p, &["diff"]).unwrap().contains("+two"));
    }

    #[test]
    fn maintenance_finds_unused_candidates_and_changed_links(){
        let f=Fixture::new();
        let p=f.0.join("repo");
        fs::write(p.join("package.json"),r#"{"dependencies":{"used":"1","unused":"1"}}"#).unwrap();
        fs::write(p.join("index.ts"),"import { x } from 'used/lib'\nfunction orphan() {}\nimport(pkg)\n").unwrap();
        fs::write(p.join("guide.md"),"[API](./index.ts)\n").unwrap();
        fs::create_dir(p.join("dist")).unwrap();
        fs::write(p.join("dist/out.js"),"function skipped() {}\n// TODO generated\n").unwrap();
        git(&p,&["add","package.json","index.ts","guide.md","dist"]).unwrap();
        git(&p,&["commit","-m","docs"]).unwrap();
        let initial=GitService::health(&p).unwrap();
        let data=&initial["maintenance"];
        assert_eq!(data["packages"][0]["name"],"unused","{data}");
        assert_eq!(data["packages"].as_array().unwrap().len(),1);
        assert_eq!(data["functions"][0]["name"],"orphan");
        assert_eq!(data["dynamic"],true);
        assert_eq!(data["docs"],json!([]));
        assert_eq!(initial["markers"],json!([]));
        fs::write(p.join("index.ts"),"import { x } from 'used/lib'\nfunction orphan() {}\norphan()\n").unwrap();
        git(&p,&["commit","-am","update API"]).unwrap();
        let next=GitService::health(&p).unwrap();
        assert_eq!(next["maintenance"]["docs"][0]["file"],"guide.md");
        assert_eq!(next["maintenance"]["functions"],json!([]));
    }
    #[test]
    fn release_and_health_are_revision_bound() {
        let f = Fixture::new();
        let p = f.0.join("repo");
        git(&p,&["tag","v1"]).unwrap();
        fs::write(p.join("app.rs"),"// TODO fix login\n").unwrap();
        git(&p,&["add","app.rs"]).unwrap();
        git(&p,&["commit","-m","login"]).unwrap();
        let read=|op,a,b| GitService::inspect(&p,op,a,b);
        assert_eq!(read("since_tag","v1","").unwrap()["changes"].as_array().unwrap().len(),1);
        assert!(read("since_tag","missing","").is_err());
        let scan=read("health","","").unwrap();
        assert_eq!(scan["markers"][0]["file"],"app.rs");
        let rev=scan["head"].as_str().unwrap();
        assert_eq!(read("source_lines",rev,"app.rs").unwrap(),"// TODO fix login");
        git(&p,&["commit","--allow-empty","-m","next"]).unwrap();
        assert!(read("source_lines",rev,"app.rs").is_err());
    }

    #[test]
    fn parallel_worktrees_show_only_shared_ranges_and_preserve_locked_state() {
        let f = Fixture::new();
        let p = f.0.join("repo");
        fs::write(p.join("file"), "first\nsecond\nthird\n").unwrap();
        git(&p, &["commit", "-am", "three lines"]).unwrap();
        let base = resolve(&p, "HEAD").unwrap();
        let plan = GitService::worktree_preview(&p, &base, "NX-201").unwrap();
        let a = PathBuf::from(GitService::provision_worktree(&p, &plan).unwrap());
        assert!(GitService::provision_worktree(&p, &plan).is_err());
        let b = PathBuf::from(GitService::isolated_checkout(&p, &base, "NX-202").unwrap());
        fs::write(a.join("file"), "A\nsecond\nthird\n").unwrap();
        fs::write(b.join("file"), "B\nsecond\nthird\n").unwrap();
        let pairs = GitService::overlaps(&p).unwrap();
        assert_eq!(pairs.as_array().unwrap().len(), 1);
        assert_eq!(pairs[0]["ranges"], json!([[1, 1]]));
        fs::write(b.join("file"), "first\nsecond\nB\n").unwrap();
        assert_eq!(GitService::overlaps(&p).unwrap(), json!([]));
        git(&p, &["worktree", "lock", a.to_str().unwrap()]).unwrap();
        let rows = GitService::worktree_inventory(&p).unwrap();
        assert!(rows
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["task"] == "NX-201" && r["locked"] == true && r["detail"]["changed"] == 1));
        assert!(git(&p, &["status", "--porcelain"]).unwrap().is_empty());
    }
    #[test]
    fn retire_only_clean_integrated_task_worktrees() {
        let f = Fixture::new();
        let p = f.0.join("repo");
        let base = resolve(&p, "HEAD").unwrap();
        let a = PathBuf::from(GitService::isolated_checkout(&p, &base, "NX-204").unwrap());
        let rows = || GitService::worktree_inventory(&p).unwrap();
        let initial = rows();
        assert!(GitService::retire_worktree(&p, &initial[0]).is_err());
        fs::write(a.join("private"), "ignored").unwrap();
        assert!(GitService::retire_worktree(&p, &initial[1]).is_err());
        fs::remove_file(a.join("private")).unwrap();
        fs::write(a.join("file"), "editing").unwrap();
        assert!(GitService::retire_worktree(&p, &initial[1]).is_err());
        git(&a, &["commit", "-am", "local"]).unwrap();
        assert!(GitService::retire_worktree(&p, &rows()[1]).is_err());
        let name = initial[1]["branch"].as_str().unwrap();
        git(&p, &["merge", "--ff-only", name]).unwrap();
        git(&p, &["worktree", "lock", a.to_str().unwrap()]).unwrap();
        assert!(GitService::retire_worktree(&p, &rows()[1]).is_err());
        git(&p, &["worktree", "unlock", a.to_str().unwrap()]).unwrap();
        GitService::retire_worktree(&p, &rows()[1]).unwrap();
        assert!(!a.exists());
        assert_eq!(
            resolve(&p, "HEAD").unwrap(),
            resolve(&p, &format!("refs/heads/{name}")).unwrap()
        );
    }
    #[test]
    fn twelve_files_prepare_only_the_approved_issue() {
        let f = Fixture::new();
        let p = f.0.join("repo");
        for n in 0..12 {
            fs::write(p.join(format!("change-{n:02}")), format!("issue {}", n / 4)).unwrap();
        }
        let before = git(&p, &["show-ref"]).unwrap();
        let status = git(&p, &["status", "--porcelain"]).unwrap();
        let plan = GitService::group_plan(&p, true).unwrap();
        let mut previews = vec![];
        for i in 0..3 {
            let draft = json!({"label":format!("NX-{i}"),"message":"test","ids":(i*4..i*4+4).collect::<Vec<_>>()});
            previews.push(
                GitService::draft_checkout_preview(&p, plan["version"].as_str().unwrap(), &draft)
                    .unwrap(),
            );
        }
        assert_eq!(before, git(&p, &["show-ref"]).unwrap());
        let created = GitService::prepare_draft(&p, &previews[1]).unwrap();
        let dest = Path::new(created["destination"].as_str().unwrap());
        assert_eq!(
            git(dest, &["diff", "--cached", "--name-only"]).unwrap(),
            "change-04\nchange-05\nchange-06\nchange-07"
        );
        assert_eq!(resolve(dest, "HEAD").unwrap(), resolve(&p, "HEAD").unwrap());
        assert_eq!(status, git(&p, &["status", "--porcelain"]).unwrap());
        assert!(GitService::prepare_draft(&p, &previews[1]).is_err());
    }
    #[test]
    fn ordered_commits_split_a_file_and_ignore_unassigned_work() {
        let f = Fixture::new();
        let p = f.0.join("repo");
        let original = (0..40).map(|i| format!("row {i}\n")).collect::<String>();
        fs::write(p.join("file"), &original).unwrap();
        git(&p, &["commit", "-am", "base"]).unwrap();
        let later = original.replace("row 35\n", "later\n");
        fs::write(p.join("file"), later.replace("row 1\n", "early\nextra\n")).unwrap();
        fs::write(p.join("other"), "local").unwrap();
        let version = GitService::group_preview(&p).unwrap()["version"]
            .as_str()
            .unwrap()
            .to_owned();
        let drafts =
            json!([{"ids":[1],"message":"second hunk"},{"ids":[0],"message":"first hunk"}]);
        let before = git(&p, &["show-ref"]).unwrap();
        let review = GitService::sequence_preview(&p, &version, &drafts).unwrap();
        assert_eq!(before, git(&p, &["show-ref"]).unwrap());
        assert!(git(&p, &["diff", "--cached"]).unwrap().is_empty());
        let mut forged = review.clone();
        forged["steps"][0]["message"] = json!("other");
        assert!(GitService::commit_sequence(&p, &forged).is_err());
        GitService::commit_sequence(&p, &review).unwrap();
        assert_eq!(git(&p, &["show", "HEAD^:file"]).unwrap(), later.trim_end());
        assert_eq!(
            git(&p, &["log", "-2", "--format=%s"]).unwrap(),
            "first hunk\nsecond hunk"
        );
        assert_eq!(git(&p, &["status", "--porcelain"]).unwrap(), "?? other");
        assert!(GitService::commit_sequence(&p, &review).is_err());
    }
    #[test]
    fn reviewed_new_files_and_renames_are_indivisible() {
        let f = Fixture::new();
        let p = f.0.join("repo");
        fs::rename(p.join("file"), p.join("renamed file")).unwrap();
        fs::write(p.join("asset.bin"), [0, 1, 2]).unwrap();
        fs::write(p.join("private"), "secret").unwrap();
        let plan = GitService::group_plan(&p, true).unwrap();
        let blocks = plan["blocks"].as_array().unwrap();
        assert_eq!(blocks.len(), 2);
        assert!(blocks
            .iter()
            .any(|b| b["file"] == "renamed file" && b["kind"] == "renamed"));
        assert!(blocks
            .iter()
            .any(|b| b["file"] == "asset.bin" && b["binary"] == true));
        let version = plan["version"].as_str().unwrap();
        for drafts in [
            json!([{"ids":[],"message":"empty"}]),
            json!([{"ids":[0],"message":" "}]),
            json!([{"ids":[0,0],"message":"duplicate"}]),
        ] {
            assert!(GitService::sequence_preview(&p, version, &drafts).is_err());
        }
        let review =
            GitService::sequence_preview(&p, version, &json!([{"ids":[0,1],"message":"assets"}]))
                .unwrap();
        fs::write(p.join("asset.bin"), [0, 1, 3]).unwrap();
        assert!(GitService::commit_sequence(&p, &review).is_err());
        fs::write(p.join("asset.bin"), [0, 1, 2]).unwrap();
        GitService::commit_sequence(&p, &review).unwrap();
        assert!(git(&p, &["status", "--porcelain"]).unwrap().is_empty());
        assert!(git(&p, &["ls-files", "private"]).unwrap().is_empty());
    }
    #[test]
    fn rejected_hook_preserves_completed_commit_and_remaining_edits() {
        let f = Fixture::new();
        let p = f.0.join("repo");
        git(&p, &["config", "core.hooksPath", ".git/hooks"]).unwrap();
        let hook = p.join(".git/hooks/commit-msg");
        fs::create_dir_all(hook.parent().unwrap()).unwrap();
        fs::write(
            &hook,
            "#!/bin/sh\nif grep -q reject \"$1\"; then exit 1; fi\n",
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
        }
        for name in ["a", "b", "c"] {
            fs::write(p.join(name), name).unwrap();
        }
        let plan = GitService::group_plan(&p, true).unwrap();
        let review=GitService::sequence_preview(&p,plan["version"].as_str().unwrap(),&json!([{"ids":[0],"message":"accept"},{"ids":[1],"message":"reject"},{"ids":[2],"message":"remaining"}])).unwrap();
        let err = GitService::commit_sequence(&p, &review).unwrap_err();
        assert!(err.to_string().contains("Stopped at step 2"), "{err}");
        assert_eq!(git(&p, &["log", "-1", "--format=%s"]).unwrap(), "accept");
        assert_eq!(git(&p, &["diff", "--cached", "--name-only"]).unwrap(), "b");
        assert_eq!(fs::read(p.join("c")).unwrap(), b"c");
        fs::write(p.join("c"),"drift").unwrap();
        assert!(GitService::resume_sequence(&p,&review).is_err());
        fs::write(p.join("c"),"c").unwrap();
        let mut forged=review.clone();
        forged["steps"][1]["message"]=json!("different");
        assert!(GitService::resume_sequence(&p,&forged).is_err());
        fs::remove_file(&hook).unwrap();
        let resumed=GitService::resume_sequence(&p,&review).unwrap();
        assert_eq!(resumed["commits"].as_array().unwrap().len(),3);
        assert_eq!(git(&p,&["log","-3","--format=%s"]).unwrap(),"remaining\nreject\naccept");
        assert!(GitService::resume_sequence(&p,&review).is_err());
    }
    #[test]
    fn reviewed_merge_rejects_stale_and_dirty_states() {
        let f = Fixture::new();
        let p = f.0.join("repo");
        git(&p, &["switch", "-c", "side"]).unwrap();
        fs::write(p.join("new"), "side").unwrap();
        git(&p, &["add", "new"]).unwrap();
        git(&p, &["commit", "-m", "side"]).unwrap();
        git(&p, &["switch", "main"]).unwrap();
        let preview = || GitService::simulate(&p, "refs/heads/side", "HEAD").unwrap();
        let old = preview();
        fs::write(p.join("file"), "local").unwrap();
        assert!(GitService::apply_preview(&p, &old).is_err());
        git(&p, &["commit", "-am", "local"]).unwrap();
        assert!(GitService::apply_preview(&p, &old).is_err());
        let ready = preview();
        assert_eq!(ready["kind"], "Clean merge");
        GitService::apply_preview(&p, &ready).unwrap();
        assert_eq!(preview()["kind"], "Already integrated");
        assert_eq!(
            git(&p, &["rev-parse", "HEAD^{tree}"]).unwrap(),
            ready["tree"]
        );
    }
    #[test]
    fn abort_preserves_premerge_edits_and_saves_conflict_work() {
        let f = Fixture::new();
        let p = f.0.join("repo");
        git(&p, &["switch", "-c", "side"]).unwrap();
        fs::write(p.join("file"), "side\n").unwrap();
        git(&p, &["commit", "-am", "side"]).unwrap();
        git(&p, &["switch", "main"]).unwrap();
        fs::write(p.join("file"), "main\n").unwrap();
        git(&p, &["commit", "-am", "main"]).unwrap();
        fs::write(p.join(".gitignore"), "private\nlocal\n").unwrap();
        assert!(git(&p, &["merge", "side"]).is_err());
        let stale = GitService::pending_merge(&p).unwrap();
        assert_eq!(stale["conflicts"], json!(["file"]));
        fs::write(p.join("file"), "manual resolution\n").unwrap();
        assert!(GitService::abort_reviewed(&p, &stale).is_err());
        let fresh = GitService::pending_merge(&p).unwrap();
        GitService::abort_reviewed(&p, &fresh).unwrap();
        assert!(GitService::pending_merge(&p).unwrap().is_null());
        assert_eq!(fs::read(p.join(".gitignore")).unwrap(), b"private\nlocal\n");
        assert_eq!(fs::read(p.join("file")).unwrap(), b"main\n");
        let rows = GitService::catalog(&p).unwrap();
        let dest = GitService::recover(&p, rows[0]["id"].as_str().unwrap()).unwrap();
        assert_eq!(
            fs::read(Path::new(&dest).join("file")).unwrap(),
            b"manual resolution\n"
        );
    }
    #[test]
    fn file_reviews_are_literal_and_stale_safe() {
        let f = Fixture::new();
        let p = f.0.join("repo");
        fs::write(p.join("name[1]"), "first").unwrap();
        fs::write(p.join("name1"), "untouched").unwrap();
        let stale = GitService::file_review(&p, "name[1]").unwrap();
        fs::write(p.join("name[1]"), "other").unwrap();
        assert!(GitService::stage_reviewed_file(&p, &stale, true).is_err());
        let review = GitService::file_review(&p, "name[1]").unwrap();
        GitService::stage_reviewed_file(&p, &review, true).unwrap();
        assert_eq!(
            git(&p, &["diff", "--cached", "--name-only"]).unwrap(),
            "name[1]"
        );
        let review = GitService::file_review(&p, "name[1]").unwrap();
        GitService::stage_reviewed_file(&p, &review, false).unwrap();
        assert!(git(&p, &["diff", "--cached"]).unwrap().is_empty());
    }
    #[test]
    fn mcp_branch_switch_rejects_dirty_and_stale_work() {
        let f = Fixture::new();
        let p = f.0.join("repo");
        let head = resolve(&p, "HEAD").unwrap();
        GitService::reviewed_branch(&p, "next", &head, true).unwrap();
        GitService::reviewed_branch(&p, "main", &head, false).unwrap();
        fs::write(p.join("file"), "edit").unwrap();
        assert!(GitService::reviewed_branch(&p, "next", &head, false).is_err());
        git(&p, &["commit", "-am", "new"]).unwrap();
        assert!(GitService::reviewed_branch(&p, "next", &head, false).is_err());
        assert_eq!(git(&p, &["branch", "--show-current"]).unwrap(), "main");
    }
    #[test]
    fn tagged_octopus_history_has_three_parent_diffs() {
        let f=Fixture::new();
        let p=f.0.join("repo");
        let base=resolve(&p,"HEAD").unwrap();
        let mut tips=vec![];
        for branch in ["left","right","third"]{
            git(&p,&["switch","-c",branch,&base]).unwrap();
            fs::write(p.join(branch),branch).unwrap();
            git(&p,&["add",branch]).unwrap();
            git(&p,&["commit","-m",branch]).unwrap();
            tips.push(resolve(&p,"HEAD").unwrap());
        }
        git(&p,&["merge","--no-edit","left","right"]).unwrap();
        git(&p,&["tag","release"]).unwrap();
        let rows=GitService::inspect(&p,"history","100","").unwrap();
        assert!(rows[0][4].as_str().unwrap().contains("release"));
        let parents=rows[0][1].as_str().unwrap().split_whitespace().collect::<Vec<_>>();
        assert_eq!(parents.len(),3);
        for tip in tips{
            assert!(parents.contains(&tip.as_str()));
            let diff=GitService::inspect(&p,"commit_diff",rows[0][0].as_str().unwrap(),&tip).unwrap();
            assert!(diff.as_str().unwrap().contains("diff --git"));
        }
    }
    #[test]
    fn history_finds_containing_branches_and_release_tags() {
        let f = Fixture::new();
        let p = f.0.join("repo");
        let tip = resolve(&p, "HEAD").unwrap();
        git(&p, &["tag", "v0.1"]).unwrap();
        git(&p, &["branch", "feature"]).unwrap();
        git(&p, &["commit", "--allow-empty", "-m", "later"]).unwrap();
        let refs = GitService::inspect(&p, "containing_refs", &tip, "").unwrap();
        assert_eq!(refs, json!(["heads/feature", "heads/main", "tags/v0.1"]));
        assert!(GitService::inspect(&p, "containing_refs", "--all", "").is_err());
    }
    #[test]
    fn actions_survive_reopen_and_explain_changed_head() {
        let f = Fixture::new();
        let p = f.0.join("repo");
        fs::write(p.join("file"), "one").unwrap();
        GitService::stage_file(&p, "file").unwrap();
        GitService::commit(&p, "new work").unwrap();
        let rows = GitService::action_history(&p.canonicalize().unwrap()).unwrap();
        let entries = rows.as_array().unwrap();
        assert!(entries.iter().any(|r| r["title"] == "commit: new work"));
        assert!(entries
            .iter()
            .any(|r| r["title"].as_str().unwrap().starts_with("Before stage")
                && r["status"].as_str().unwrap().contains("HEAD moved")));
    }
    #[test]
    fn conflict_resolution_checks_the_exact_tree_and_links_backup() {
        let f=Fixture::new();
        let p=f.0.join("repo");
        git(&p,&["switch","-c","feature"]).unwrap();
        fs::write(p.join("file"),"incoming\n").unwrap();
        git(&p,&["commit","-am","incoming"]).unwrap();
        git(&p,&["switch","main"]).unwrap();
        fs::write(p.join("file"),"local\n").unwrap();
        git(&p,&["commit","-am","local"]).unwrap();
        let source="refs/heads/feature";
        let preview=GitService::simulate(&p,source,"HEAD").unwrap();
        let swapped=GitService::simulate(&p,"HEAD",source).unwrap();
        assert_eq!(preview["ours"],swapped["theirs"]);
        assert_eq!(preview["counts"][0],swapped["counts"][1]);
        let request=|choices:Value| {
            let plan=GitService::conflict_plan(&p,&preview,&choices).unwrap();
            json!({"preview":preview,"plan":plan,"choices":choices})
        };
        let run=|r:&Value|GitService::merge_reviewed(&p,r);
        assert!(run(&request(json!({}))).is_err());
        let valid=request(json!({"file":"theirs"}));
        let mut stale=valid.clone();
        stale["choices"]["file"]=json!("ours");
        assert!(run(&stale).is_err());
        fs::write(p.join("file"),"unsaved\n").unwrap();
        assert!(run(&valid).is_err());
        assert_eq!(fs::read(p.join("file")).unwrap(),b"unsaved\n");
        fs::write(p.join("file"),"local\n").unwrap();
        let result=run(&valid).unwrap();
        let backup=result.split_whitespace().last().unwrap();
        GitService::checked_point(&p,backup).unwrap();
        assert!(git(&p,&["log","-1","--format=%B"]).unwrap().contains(backup));
        assert_eq!(git(&p,&["rev-parse","HEAD^{tree}"]).unwrap(),valid["plan"]["tree"]);
        assert_eq!(git(&p,&["rev-parse","HEAD^1"]).unwrap(),preview["ours"]);
        assert_eq!(git(&p,&["rev-parse","HEAD^2"]).unwrap(),preview["theirs"]);
        assert!(run(&valid).is_err());
    }
    #[test]
    fn binary_and_deleted_sides_are_distinct_and_choices_are_disposable() {
        let f = Fixture::new();
        let p = f.0.join("repo");
        git(&p, &["switch", "-c", "side"]).unwrap();
        fs::remove_file(p.join("file")).unwrap();
        fs::write(p.join("binary"), [0, 1, 2]).unwrap();
        git(&p, &["add", "-A"]).unwrap();
        git(&p, &["commit", "-m", "side"]).unwrap();
        git(&p, &["switch", "main"]).unwrap();
        fs::write(p.join("file"), "modified\n").unwrap();
        fs::write(p.join("binary"), [0, 2, 3]).unwrap();
        git(&p, &["add", "-A"]).unwrap();
        git(&p, &["commit", "-m", "main"]).unwrap();
        let before = git(&p, &["write-tree"]).unwrap();
        let review = GitService::simulate(&p, "refs/heads/side", "HEAD").unwrap();
        let bin = GitService::conflict_file(&p, &review, "binary").unwrap();
        assert_eq!(bin["ours"]["kind"], "Binary or non-text");
        assert_eq!(bin["base"]["kind"], "Absent");
        let deleted = GitService::conflict_file(&p, &review, "file").unwrap();
        assert_eq!(deleted["theirs"]["kind"], "Absent");
        let half = GitService::conflict_plan(&p, &review, &json!({"file":"theirs"})).unwrap();
        assert_eq!(half["remaining"], 1);
        let all =
            GitService::conflict_plan(&p, &review, &json!({"file":"theirs","binary":"theirs"}))
                .unwrap();
        assert_eq!(all["remaining"], 0);
        assert_eq!(all["tree"], git(&p, &["rev-parse", "side^{tree}"]).unwrap());
        assert_eq!(before, git(&p, &["write-tree"]).unwrap());
        assert!(git(&p, &["status", "--porcelain"]).unwrap().is_empty());
        git(&p, &["commit", "--allow-empty", "-m", "advanced"]).unwrap();
        assert!(GitService::conflict_plan(&p, &review, &json!({})).is_err());
    }
    #[test]
    fn preview_preserves_dirty_checkout_and_reports_conflicts() {
        let f = Fixture::new();
        let p = f.0.join("repo");
        let preview = || GitService::simulate(&p, "refs/heads/side", "refs/heads/main").unwrap();
        git(&p, &["switch", "-c", "side"]).unwrap();
        fs::write(p.join("file"), "side\n").unwrap();
        git(&p, &["commit", "-am", "side"]).unwrap();
        assert_eq!(preview()["kind"], "Fast-forward");
        GitService::switch_branch(&p, "main").unwrap();
        fs::write(p.join("file"), "main\n").unwrap();
        git(&p, &["commit", "-am", "main"]).unwrap();
        fs::write(p.join("file"), "dirty\n").unwrap();
        let before = || ["show-ref", "diff", "write-tree"].map(|arg| git(&p, &[arg]).unwrap());
        let saved = before();
        let result = preview();
        assert_eq!(result["kind"], "Conflicts");
        assert_eq!(result["conflicts"], json!(["file"]));
        let sides = GitService::conflict_file(&p, &result, "file").unwrap();
        assert_eq!(sides["base"]["text"], "base\n");
        assert_eq!(sides["ours"]["text"], "main\n");
        assert_eq!(sides["ours"]["ranges"],json!(["1"]));
        assert_eq!(sides["theirs"]["text"], "side\n");
        let plan = GitService::conflict_plan(&p, &result, &json!({"file":"theirs"})).unwrap();
        assert_eq!(plan["remaining"], 0);
        assert_eq!(
            plan["tree"],
            git(&p, &["rev-parse", "side^{tree}"]).unwrap()
        );
        assert!(GitService::conflict_plan(&p, &result, &json!({"other":"ours"})).is_err());
        assert_eq!(saved, before());
        assert!(GitService::switch_branch(&p, "side").is_err());
        assert_eq!(fs::read(p.join("file")).unwrap(), b"dirty\n");
        assert!(git(&p, &["stash", "list"]).unwrap().is_empty());
        assert_eq!(
            GitService::inspect(&p, "history", "100", "")
                .unwrap()
                .as_array()
                .unwrap()
                .len(),
            3
        );
    }

    #[test]
    fn lot1_01_1_crlf_no_trailing_newline_byte_identical_roundtrip() {
        let f = Fixture::new();
        let p = f.0.join("repo");
        // Version A (committed): CRLF + no trailing newline
        fs::write(p.join("crlf.txt"), b"line1\r\nline2").unwrap();
        git(&p, &["add", "crlf.txt"]).unwrap();
        git(&p, &["commit", "-m", "add crlf A"]).unwrap();
        // Version B (staged): CRLF + no trailing newline
        fs::write(p.join("crlf.txt"), b"line1-staged\r\nline2").unwrap();
        git(&p, &["add", "crlf.txt"]).unwrap();
        // Version C (working tree): CRLF + no trailing newline
        fs::write(p.join("crlf.txt"), b"line1-staged\r\nline2-work").unwrap();

        let diff_cached_before = git(&p, &["diff", "--cached", "--binary"]).unwrap();
        let diff_work_before = git(&p, &["diff", "--binary"]).unwrap();

        let point = GitService::checkpoint(&p, "CRLF test", false).unwrap();
        let recovered = GitService::recover(&p, &point).unwrap();
        let rpath = PathBuf::from(&recovered);

        let diff_cached_after = git(&rpath, &["diff", "--cached", "--binary"]).unwrap();
        let diff_work_after = git(&rpath, &["diff", "--binary"]).unwrap();
        assert_eq!(diff_cached_before, diff_cached_after);
        assert_eq!(diff_work_before, diff_work_after);
        assert_eq!(fs::read(rpath.join("crlf.txt")).unwrap(), b"line1-staged\r\nline2-work");
    }

    #[test]
    fn lot2_09_1_concurrent_provision_and_case_collision() {
        let f = Fixture::new();
        let p = f.0.join("repo");
        let head = git(&p, &["rev-parse", "HEAD"]).unwrap();
        let preview = GitService::worktree_preview(&p, &head, "NX-95").unwrap();

        // Two simultaneous provisions for the same issue yield at most ONE worktree
        let p1 = p.clone();
        let p2 = p.clone();
        let rev1 = preview.clone();
        let rev2 = preview.clone();
        let t1 = std::thread::spawn(move || GitService::provision_worktree(&p1, &rev1).is_ok());
        let t2 = std::thread::spawn(move || GitService::provision_worktree(&p2, &rev2).is_ok());
        let ok_count = usize::from(t1.join().unwrap()) + usize::from(t2.join().unwrap());
        assert_eq!(ok_count, 1, "Concurrent worktree provision must create exactly one worktree");

        // On Windows, a case-variant issue key ("nx-95" vs "NX-95") must be rejected
        if cfg!(windows) {
            assert!(GitService::worktree_preview(&p, &head, "nx-95").is_err());
        }
    }
}
