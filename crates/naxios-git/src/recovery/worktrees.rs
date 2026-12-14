use super::*;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, OnceLock};

static WORKTREE_PROVISION_LOCKS: OnceLock<Mutex<HashMap<String, Arc<Mutex<()>>>>> = OnceLock::new();

fn worktree_lock_for(path: &Path) -> Arc<Mutex<()>> {
    let key = naxios_core::normalize_repo_path(&path.to_string_lossy());
    let table = WORKTREE_PROVISION_LOCKS.get_or_init(|| Mutex::new(HashMap::new()));
    table
        .lock()
        .unwrap()
        .entry(key)
        .or_insert_with(|| Arc::new(Mutex::new(())))
        .clone()
}

type Ranges = BTreeMap<String, Vec<(u64, u64)>>;

fn changed_ranges(path: &Path, base: &str) -> CoreResult<Ranges> {
    let mut ranges = Ranges::new();
    let files = GitService::run_git(
        path,
        &["diff", "--no-renames", "--name-only", "-z", base, "--"],
    )?;
    let new = GitService::run_git(path, &["ls-files", "--others", "--exclude-standard", "-z"])?;
    if files.contains('\u{fffd}') || new.contains('\u{fffd}') {
        return Err(invalid("Unsupported worktree path encoding"));
    }
    for file in new.split_terminator('\0') {
        ranges.insert(file.into(), vec![]);
    }
    if files.split_terminator('\0').count() > 150 {
        return Err(invalid(
            "More than 150 tracked paths changed. Narrow the comparison.",
        ));
    }
    for file in files.split_terminator('\0') {
        let diff = git(
            path,
            &[
                "--literal-pathspecs",
                "diff",
                "--no-color",
                "--no-renames",
                "--no-ext-diff",
                "--no-textconv",
                "-U0",
                base,
                "--",
                file,
            ],
        )?;
        let spans = diff
            .lines()
            .filter_map(|line| {
                let range = line.strip_prefix("@@ -")?.split_whitespace().next()?;
                let (start, count) = range.split_once(',').unwrap_or((range, "1"));
                let start = start.parse::<u64>().ok()?;
                let count = count.parse::<u64>().ok()?;
                Some((start, start + count.saturating_sub(1)))
            })
            .collect();
        ranges.insert(file.into(), spans);
    }
    Ok(ranges)
}

fn worktree_rows(repo: &Path) -> CoreResult<Vec<Value>> {
    let raw = GitService::run_git(repo, &["worktree", "list", "--porcelain", "-z"])?;
    let mut rows = vec![];
    for record in raw.split("\0\0").filter(|s| !s.is_empty()) {
        let field = |key: &str| {
            record
                .split('\0')
                .find_map(|s| s.strip_prefix(key))
                .unwrap_or("")
        };
        let dir = field("worktree ");
        let branch = field("branch refs/heads/");
        let locked = record
            .split('\0')
            .any(|s| s == "locked" || s.starts_with("locked "));
        let task = branch
            .strip_prefix("naxios-")
            .and_then(|s| s.rsplit_once('-'))
            .map(|s| s.0);
        let missing = !Path::new(dir).join(".git").exists() || dir.contains('\u{fffd}');
        rows.push(json!({"path":dir,"branch":branch,"head":field("HEAD "),"locked":locked,"primary":rows.is_empty(),"task":task,"missing":missing}));
    }
    Ok(rows)
}
impl GitService {
    pub fn worktree_preview(path: &Path, base: &str, label: &str) -> CoreResult<Value> {
        if !label
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-')
            || label.is_empty()
            || label.len() > 64
        {
            return Err(invalid("Invalid issue key"));
        }
        let id = oid(base)?;
        if git(
            path,
            &["rev-parse", "--verify", &format!("{id}^{{commit}}")],
        )? != base
        {
            return Err(invalid("Choose an existing commit"));
        }
        let name = format!("naxios-{label}-{}", &base[..8]);
        let root = git(path, &["rev-parse", "--show-toplevel"])?;
        let dest = Path::new(&root).with_file_name(&name);
        let existing_branches = git(path, &["for-each-ref", "--format=%(refname:short)", "refs/heads/"])?;
        let branch_collision = existing_branches.lines().any(|b| {
            if cfg!(windows) {
                b.eq_ignore_ascii_case(&name)
            } else {
                b == name
            }
        });
        let sibling_collision = dest
            .parent()
            .and_then(|parent| std::fs::read_dir(parent).ok())
            .is_some_and(|entries| {
                entries.flatten().any(|e| {
                    let fname = e.file_name().to_string_lossy().into_owned();
                    if cfg!(windows) {
                        fname.eq_ignore_ascii_case(&name)
                    } else {
                        fname == name
                    }
                })
            });
        if dest
            .try_exists()
            .map_err(|e| CoreError::Git(e.to_string()))?
            || branch_collision
            || sibling_collision
        {
            return Err(invalid(
                "Branch or destination exists (including case-insensitive Windows collision). Inspect the worktree list.",
            ));
        }
        Ok(json!({"base":base,"label":label,"branch":name,"destination":dest}))
    }
    pub fn provision_worktree(path: &Path, review: &Value) -> CoreResult<String> {
        let lock = worktree_lock_for(path);
        let _guard = lock
            .lock()
            .map_err(|_| CoreError::Git("Worktree provision lock poisoned".into()))?;
        let base = review["base"].as_str().unwrap_or("");
        let plan = Self::worktree_preview(path, base, review["label"].as_str().unwrap_or(""))?;
        if plan != *review {
            return Err(invalid("Worktree plan changed"));
        }
        let dir = plan["destination"]
            .as_str()
            .ok_or_else(|| invalid("Unsupported destination"))?;
        git(
            path,
            &[
                "worktree",
                "add",
                "-b",
                plan["branch"].as_str().unwrap(),
                dir,
                base,
            ],
        )?;
        Ok(dir.to_owned())
    }
    pub(super) fn worktree_inventory(path: &Path) -> CoreResult<Value> {
        let mut rows = worktree_rows(path)?;
        let target = resolve(path, "HEAD")?;
        for row in &mut rows {
            if row["missing"] == true {
                continue;
            }
            let dir = Path::new(row["path"].as_str().unwrap());
            let inspect = || -> CoreResult<Value> {
                let status = GitService::run_git(
                    dir,
                    &[
                        "status",
                        "--porcelain",
                        "-z",
                        "--no-renames",
                        "--untracked-files=all",
                    ],
                )?;
                let recent=git(dir,&["log","-6","--format=%h %s"])?;
                let changed = status.split_terminator('\0').count();
                let last = git(dir, &["log", "-1", "--format=%ct"])?;
                let ahead = git(dir, &["rev-list", "--count", &format!("{target}..HEAD")])?;
                Ok(
                    json!({"recent":recent.lines().collect::<Vec<_>>(),"changed":changed,"last":last,"ahead":ahead,"summary":status.split_terminator('\0').take(50).collect::<Vec<_>>()}),
                )
            };
            match inspect() {
                Ok(detail) => row["detail"] = detail,
                Err(e) => row["error"] = json!(e.to_string()),
            }
        }
        Ok(json!(rows))
    }
    pub(super) fn overlaps(path: &Path) -> CoreResult<Value> {
        let rows = worktree_rows(path)?;
        let mut pairs = vec![];
        for (i, left) in rows.iter().enumerate() {
            if left["missing"] == true {
                continue;
            }
            for right in &rows[i + 1..] {
                if right["missing"] == true {
                    continue;
                }
                let a = left["head"].as_str().unwrap();
                let b = right["head"].as_str().unwrap();
                let base = git(path, &["merge-base", oid(a)?, oid(b)?])?;
                let l = changed_ranges(Path::new(left["path"].as_str().unwrap()), &base)?;
                let r = changed_ranges(Path::new(right["path"].as_str().unwrap()), &base)?;
                for (file, ls) in &l {
                    let Some(rs) = r.get(file) else { continue };
                    let opaque = ls.is_empty() || rs.is_empty();
                    let shared: Vec<_> = ls
                        .iter()
                        .flat_map(|x| {
                            rs.iter().filter_map(move |y| {
                                let start = x.0.max(y.0);
                                let end = x.1.min(y.1);
                                (start <= end).then_some([start, end])
                            })
                        })
                        .collect();
                    if opaque || !shared.is_empty() {
                        pairs.push(json!({"left":left["branch"],"right":right["branch"],"file":file,"base":base,"ranges":shared,"opaque":opaque}));
                    }
                }
            }
        }
        Ok(json!(pairs))
    }
}

impl GitService {
    // Only the primary checkout may retire a Naxios-created sibling.
    // Preserve its branch and never force removal, even after approval.
    pub fn retire_worktree(path: &Path, review: &Value) -> CoreResult<String> {
        let rows = Self::worktree_inventory(path)?;
        let rows = rows.as_array().unwrap();
        let row = rows
            .iter()
            .find(|r| *r == review)
            .ok_or_else(|| invalid("Worktree changed. Inspect again."))?;
        if row["primary"] != false
            || row["locked"] != false
            || row["missing"] != false
            || !row["task"].is_string()
            || row["detail"]["changed"] != 0
            || row["detail"]["ahead"] != "0"
        {
            return Err(invalid(
                "Only a clean, unlocked, fully integrated task worktree can be removed.",
            ));
        }
        let canonical = |p: &Path| p.canonicalize().map_err(|e| CoreError::Git(e.to_string()));
        let main = canonical(Path::new(rows[0]["path"].as_str().unwrap()))?;
        let dir = Path::new(row["path"].as_str().unwrap());
        let branch = row["branch"].as_str().unwrap();
        if canonical(path)? != main
            || dir.file_name().and_then(|v| v.to_str()) != Some(branch)
            || canonical(dir)? != main.with_file_name(branch)
            || dir.is_symlink()
        {
            return Err(invalid(
                "Use the primary repository and original sibling directory.",
            ));
        }
        if !git(
            dir,
            &[
                "status",
                "--porcelain",
                "--ignored",
                "--untracked-files=normal",
            ],
        )?
        .is_empty()
        {
            return Err(invalid(
                "Move or back up ignored or changed files before cleanup.",
            ));
        }
        for marker in [
            "MERGE_HEAD",
            "CHERRY_PICK_HEAD",
            "REVERT_HEAD",
            "rebase-apply",
            "rebase-merge",
            "sequencer",
            "index.lock",
        ] {
            if dir
                .join(git(dir, &["rev-parse", "--git-path", marker])?)
                .exists()
            {
                return Err(invalid("Finish the active operation first."));
            }
        }
        git(path, &["worktree", "remove", "--", dir.to_str().unwrap()])?;
        Ok(format!("Removed worktree. Branch {branch} retained."))
    }
}
