use super::*;
const PREFIX: &str = "naxios-retired/";

impl GitService {
    pub fn push_named_branch(path: &Path, branch: &str) -> CoreResult<String> {
        let name = if branch == "HEAD" {
            git(path, &["symbolic-ref", "--short", "HEAD"])?
        } else {
            branch.to_owned()
        };
        if name.starts_with('-')
            || name.starts_with("@{")
            || name.starts_with(PREFIX)
            || git(path, &["check-ref-format", "--branch", &name])? != name
        {
            return Err(invalid("Expected an active local branch name"));
        }
        let reference = format!("refs/heads/{name}");
        let tip = resolve(path, &reference)?;
        git(path, &["push", "origin", &format!("{tip}:{reference}")])
    }
    pub(super) fn branch_inventory(path: &Path) -> CoreResult<Value> {
        let raw = GitService::run_git(
            path,
            &[
                "for-each-ref",
                "--format=%(refname:strip=2)%09%(objectname)%09%(upstream:short)%09%(worktreepath)",
                "refs/heads/",
            ],
        )?;
        let mut rows = vec![];
        for line in raw.lines() {
            let f: Vec<_> = line.splitn(4, '\t').collect();
            if let [name, tip, upstream, checkout] = f.as_slice() {
                let original = name
                    .strip_prefix(PREFIX)
                    .and_then(|s| s.split_once('/'))
                    .map(|(_, n)| n);
                rows.push(json!({"name":name,"tip":tip,"upstream":upstream,"busy":!checkout.is_empty(),"original":original}));
            }
        }
        Ok(json!(rows))
    }

    pub fn move_local_branch(path: &Path, review: &Value, destination: &str) -> CoreResult<String> {
        let rows = Self::branch_inventory(path)?;
        let row = rows
            .as_array()
            .unwrap()
            .iter()
            .find(|r| *r == review && r["busy"] == false)
            .ok_or_else(|| invalid("Branch changed or checked out. Refresh the list."))?;
        let name = row["name"].as_str().unwrap();
        let target = if row["original"].is_string() {
            if destination.is_empty() || destination.starts_with(PREFIX) {
                return Err(invalid("Choose a new local branch name."));
            }
            destination.to_owned()
        } else {
            if !destination.is_empty() || name.starts_with(PREFIX) {
                return Err(invalid("Invalid retirement request"));
            }
            format!("{PREFIX}{}/{name}", uuid::Uuid::new_v4())
        };
        if target.starts_with('-')
            || target.starts_with("@{")
            || git(path, &["check-ref-format", "--branch", &target])? != target
        {
            return Err(invalid("Invalid branch name"));
        }
        if rows.as_array().unwrap().iter().any(|r| r["name"] == target) {
            return Err(invalid("Branch name in use. Choose another name."));
        }
        // Non-forcing rename preserves the reflog and branch configuration.
        git(path, &["branch", "-m", "--", name, &target])?;
        Ok(format!("Moved {name} to {target}"))
    }

    pub(super) fn revert_preview(path: &Path, id: &str, parent: &str) -> CoreResult<Value> {
        let head = resolve(path, "HEAD")?;
        let branch = git(path, &["symbolic-ref", "-q", "HEAD"])
            .map_err(|_| invalid("Check out a local branch first."))?;
        let id = oid(id)?;
        git(path, &["merge-base", "--is-ancestor", id, &head])
            .map_err(|_| invalid("Commit is outside the current branch."))?;
        let parents = git(path, &["show", "-s", "--format=%P", id])?;
        let list: Vec<_> = parents.split_whitespace().collect();
        let mainline = list
            .iter()
            .position(|p| *p == parent)
            .ok_or_else(|| invalid("Select an original parent."))?
            + 1;
        let out = no_window(&mut Command::new("git"))
            .current_dir(path)
            .args([
                "merge-tree",
                "--write-tree",
                "--name-only",
                "-z",
                &format!("--merge-base={id}"),
                &head,
                parent,
            ])
            .output()
            .map_err(|e| CoreError::Git(e.to_string()))?;
        if !matches!(out.status.code(), Some(0 | 1)) {
            return Err(CoreError::Git(
                String::from_utf8_lossy(&out.stderr).into_owned(),
            ));
        }
        let raw = String::from_utf8_lossy(&out.stdout);
        let mut fields = raw.split('\0');
        let tree = oid(fields.next().unwrap_or(""))?;
        let conflicts: Vec<_> = fields.take_while(|s| !s.is_empty()).collect();
        let patch = git(
            path,
            &[
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "--stat",
                "--patch",
                &head,
                tree,
                "--",
            ],
        )?;
        let dirty = !git(path, &["status", "--porcelain", "--untracked-files=normal"])?.is_empty();
        let blocked = if dirty {
            "Commit or stash local changes first."
        } else if !out.status.success() {
            "Resolve conflicts manually before reverting."
        } else if patch.is_empty() {
            "No changes to revert."
        } else {
            ""
        };
        Ok(
            json!({"branch":branch,"head":head,"id":id,"parent":parent,"mainline":if list.len()>1{mainline}else{0},"tree":tree,"conflicts":conflicts,"blocked":blocked,"patch":limit(patch)}),
        )
    }

    pub fn apply_revert(path: &Path, review: &Value) -> CoreResult<String> {
        let id = review["id"].as_str().unwrap_or("");
        let parent = review["parent"].as_str().unwrap_or("");
        let verify = || -> CoreResult<()> {
            if review["blocked"] != "" || Self::revert_preview(path, id, parent)? != *review {
                return Err(invalid("Blocked or stale revert. Preview again."));
            }
            for marker in [
                "MERGE_HEAD",
                "CHERRY_PICK_HEAD",
                "REVERT_HEAD",
                "sequencer",
                "rebase-merge",
                "rebase-apply",
            ] {
                if path
                    .join(git(path, &["rev-parse", "--git-path", marker])?)
                    .exists()
                {
                    return Err(invalid("Finish the current Git operation first."));
                }
            }
            Ok(())
        };
        verify()?;
        let backup = Self::checkpoint(path, "Before revert", false)?;
        verify()?;
        let n = review["mainline"].to_string();
        let mut args = vec!["revert", "--no-edit"];
        if n != "0" {
            args.extend(["-m", &n]);
        }
        args.push(id);
        git(path, &args).map_err(|e| {
            CoreError::Git(format!(
                "Check git status before retrying. Checkpoint {backup}. {e}"
            ))
        })?;
        if review["tree"] != git(path, &["rev-parse", "HEAD^{tree}"])? {
            return Err(invalid(
                "Revert committed but differs from preview. Inspect HEAD.",
            ));
        }
        Ok(format!("Created local revert {}. Checkpoint {backup}", resolve(path, "HEAD")?))
    }
}
