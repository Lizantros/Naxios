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
        if boundaries.is_empty()
            || header.lines().any(|l| {
                l.contains(" mode ") || l.starts_with("rename from ") || l.starts_with("copy from ")
            })
        {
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
use super::no_window;
use std::{collections::HashSet, process::Command};
fn invalid(s: &str) -> CoreError {
    CoreError::InvalidInput(s.into())
}
fn git(path: &Path, args: &[&str]) -> CoreResult<String> {
    GitService::run_git(path, args).map(|s| s.trim_end().to_owned())
}
struct Scratch(std::path::PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
impl Scratch {
    fn new(path: &Path) -> CoreResult<Self> {
        Ok(Self(
            Path::new(&git(path, &["rev-parse", "--absolute-git-dir"])?)
                .join(format!("nx-plan-{}", uuid::Uuid::new_v4())),
        ))
    }
    fn run(&self, path: &Path, args: &[&str], patch: Option<&str>) -> CoreResult<String> {
        let mut cmd = Command::new("git");
        no_window(&mut cmd)
            .current_dir(path)
            .env("GIT_INDEX_FILE", &self.0)
            .args(args);
        let io = |e: std::io::Error| CoreError::Git(e.to_string());
        let input;
        if let Some(text) = patch {
            input = Self::new(path)?;
            std::fs::write(&input.0, text).map_err(io)?;
            cmd.stdin(std::fs::File::open(&input.0).map_err(io)?);
        }
        let result = cmd.output().map_err(io)?;
        if !result.status.success() {
            return Err(CoreError::Git(
                String::from_utf8_lossy(&result.stderr).into_owned(),
            ));
        }
        Ok(String::from_utf8_lossy(&result.stdout)
            .trim_end()
            .to_owned())
    }
}
#[derive(Clone)]
struct PendingSequence {
    review: Value,
    backup: String,
    completed: Vec<String>,
}
static PENDING: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<std::path::PathBuf, PendingSequence>>,
> = std::sync::LazyLock::new(Default::default);

struct Source {
    version: String,
    head: String,
    index: String,
    work: String,
    branch: String,
    raw: String,
    files: Vec<String>,
}
impl Source {
    fn read(path: &Path, new_files: bool) -> CoreResult<Self> {
        let head = git(path, &["rev-parse", "--verify", "HEAD"])?;
        let branch = git(path, &["rev-parse", "--abbrev-ref", "HEAD"])?;
        let index = git(path, &["write-tree"])?;
        let tmp = Scratch::new(path)?;
        tmp.run(path, &["read-tree", &index], None)?;
        tmp.run(path, &["add", "-u", "--", ":/"], None)?;
        if new_files {
            let scan = GitService::capture_preview(path)?;
            let mut bytes = 0;
            let mut specs = String::new();
            for f in scan["files"].as_array().unwrap() {
                if f["supported"] != true {
                    return Err(invalid("Unsupported new file. Use tracked-only mode."));
                }
                bytes += f["bytes"].as_u64().unwrap_or_default();
                if bytes > 4_000_000 {
                    return Err(invalid("New files exceed 4 MB. Use tracked-only mode."));
                }
                let name = f["path"].as_str().unwrap();
                specs.push_str(":(top,literal)");
                specs.push_str(name);
                specs.push('\0');
            }
            if !specs.is_empty() {
                tmp.run(
                    path,
                    &["add", "--pathspec-from-file=-", "--pathspec-file-nul"],
                    Some(&specs),
                )?;
            }
            if GitService::capture_preview(path)? != scan {
                return Err(invalid("New files changed during review."));
            }
        }
        let work = tmp.run(path, &["write-tree"], None)?;
        let raw = GitService::run_git(
            path,
            &[
                "diff",
                "--no-color",
                "--binary",
                "--find-renames",
                "--no-ext-diff",
                "--no-textconv",
                "--src-prefix=a/",
                "--dst-prefix=b/",
                &index,
                &work,
                "--",
            ],
        )?;
        if raw.contains('\u{fffd}') || raw.len() > 4_000_000 {
            return Err(invalid(
                "Use file staging for non-UTF8 or large changes over 4 MB.",
            ));
        }
        let paths = GitService::run_git(
            path,
            &[
                "diff",
                "--find-renames",
                "--name-only",
                "-z",
                &index,
                &work,
                "--",
            ],
        )?;
        let files: Vec<_> = paths.split_terminator('\0').map(str::to_string).collect();
        if paths.contains('\u{fffd}')
            || files.len() != raw.lines().filter(|s| s.starts_with("diff --git ")).count()
        {
            return Err(invalid("Cannot safely match diff paths."));
        }
        let hash = GitService::run_git_stdin(path, &["hash-object", "--stdin"], raw.as_bytes())?;
        let version = format!(
            "{}-{head}-{index}-{}-{branch}",
            if new_files { "all" } else { "tracked" },
            hash.trim()
        );
        Ok(Self {
            version,
            head,
            index,
            work,
            branch,
            raw,
            files,
        })
    }
    fn check(path: &Path, version: &str) -> CoreResult<Self> {
        let src = Self::read(path, version.starts_with("all-"))?;
        if src.version != version {
            return Err(invalid("Changes are stale. Review a fresh plan."));
        }
        Ok(src)
    }
    fn patch(&self, ids: &HashSet<usize>) -> CoreResult<String> {
        let blocks = parts(&self.raw);
        if ids.is_empty() || ids.iter().any(|i| *i >= blocks.len()) {
            return Err(invalid("Invalid block selection"));
        }
        let mut patch = String::new();
        let mut prev = None;
        for (id, p) in blocks.iter().enumerate() {
            if !ids.contains(&id) {
                continue;
            }
            if prev != Some(p.file) {
                patch.push_str(p.header)
            }
            patch.push_str(p.body);
            prev = Some(p.file);
        }
        Ok(patch)
    }
}
impl GitService {
    pub fn group_preview(path: &Path) -> CoreResult<Value> {
        Self::group_plan(path, false)
    }
    pub fn group_plan(path: &Path, new_files: bool) -> CoreResult<Value> {
        let src = Source::read(path, new_files)?;
        let mut imports = std::collections::BTreeMap::new();
        let mut incomplete = Vec::new();
        let staged_files = git(
            path,
            &[
                "diff",
                "--name-only",
                "-z",
                "--no-renames",
                &src.head,
                &src.index,
                "--",
            ],
        )?;
        let paths = src
            .files
            .iter()
            .map(|s| (s.as_str(), false))
            .chain(staged_files.split_terminator('\0').map(|s| (s, true)));
        for (position, (file, index)) in paths
            .filter(|(file, _)| {
                matches!(
                    file.rsplit('.').next(),
                    Some("js" | "ts" | "jsx" | "tsx" | "rs" | "py" | "mjs" | "cjs")
                )
            })
            .enumerate()
        {
            if position >= 80 {
                incomplete.push(file);
                continue;
            }
            let object = format!("{}:{file}", if index { &src.index } else { &src.work });
            if git(path, &["cat-file", "-s", &object])
                .ok()
                .and_then(|size| size.parse::<usize>().ok())
                .unwrap_or(usize::MAX)
                > 512000
            {
                incomplete.push(file);
                continue;
            }
            let Ok(raw) = git(path, &["cat-file", "blob", &object]) else {
                incomplete.push(file);
                continue;
            };
            let lines: Vec<_> = raw
                .lines()
                .filter(|line| {
                    let s = line.trim_start();
                    ["import ", "from ", "use ", "pub use "]
                        .iter()
                        .any(|prefix| s.starts_with(prefix))
                })
                .take(101)
                .map(str::to_owned)
                .collect();
            if lines.len() > 100 || lines.iter().any(|s| s.len() >= 512) {
                incomplete.push(file);
                continue;
            }
            if !lines.is_empty() {
                imports.insert(
                    if index {
                        format!(":{file}")
                    } else {
                        file.to_string()
                    },
                    lines,
                );
            }
        }
        let groups:Vec<_>=parts(&src.raw).iter().enumerate().map(|(id,p)|{
            let file=&src.files[p.file];
            let binary=p.body.contains("\nGIT binary patch\n");
            let text=if binary{"Binary file (whole file)"}else{p.body};
            let kind=if p.body.contains("\nnew file mode "){"added"}else if p.body.contains("\ndeleted file mode "){"deleted"}else if p.body.contains("\nrename from "){"renamed"}else{"modified"};
            let identity=if binary{p.body.lines().find(|line|line.starts_with("index ")).unwrap_or("")}else{p.body};
            json!({"id":id,"file":file,"kind":kind,"binary":binary,"staged":false,"patch":text,"identity":if binary{identity}else{""}})
        }).collect();
        let staged = git(
            path,
            &[
                "diff",
                "--cached",
                "--no-ext-diff",
                "--no-textconv",
                "--no-color",
                "--no-renames",
                "--",
            ],
        )?;
        Ok(
            json!({"version":src.version,"branch":src.branch,"blocks":groups,"incomplete":incomplete,"imports":imports,"staged":if staged.len()<1_000_000{Some(staged)}else{None}}),
        )
    }
    pub fn stage_group(path: &Path, version: &str, ids: &[usize]) -> CoreResult<usize> {
        let src = Source::check(path, version)?;
        let chosen: HashSet<_> = ids.iter().copied().collect();
        if chosen.len() != ids.len() {
            return Err(invalid("Duplicate block"));
        }
        let patch = src.patch(&chosen)?;
        Self::run_git_stdin(
            path,
            &["apply", "--cached", "--check", "--whitespace=nowarn", "-"],
            patch.as_bytes(),
        )?;
        Self::protect(path, "Before group staging")?;
        Source::check(path, version)?;
        Self::run_git_stdin(
            path,
            &["apply", "--cached", "--whitespace=nowarn", "-"],
            patch.as_bytes(),
        )?;
        Ok(ids.len())
    }
    pub fn sequence_preview(path: &Path, version: &str, drafts: &Value) -> CoreResult<Value> {
        let src = Source::check(path, version)?;
        if src.branch == "HEAD" || git(path, &["rev-parse", "HEAD^{tree}"])? != src.index {
            return Err(invalid("Use a local branch with an empty staging area."));
        }
        Self::require_idle(path)?;
        Self::preview_steps(path, src, version, drafts)
    }
    fn require_idle(path: &Path) -> CoreResult<()> {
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
    }
    fn preview_steps(path: &Path, src: Source, version: &str, drafts: &Value) -> CoreResult<Value> {
        let drafts = drafts
            .as_array()
            .filter(|d| !d.is_empty() && d.len() <= 50)
            .ok_or_else(|| invalid("Choose 1–50 drafts"))?;
        let tmp = Scratch::new(path)?;
        let mut chosen = HashSet::new();
        let mut steps = vec![];
        let mut before = src.index.clone();
        for draft in drafts {
            let message = draft["message"]
                .as_str()
                .map(str::trim)
                .filter(|m| !m.is_empty() && !m.contains('\0'))
                .ok_or_else(|| invalid("Enter every commit message"))?;
            let ids: Vec<usize> = serde_json::from_value(draft["ids"].clone())
                .map_err(|_| invalid("Invalid selection"))?;
            if ids.is_empty() || ids.iter().any(|id| !chosen.insert(*id)) {
                return Err(invalid("Empty or repeated selection"));
            }
            tmp.run(path, &["read-tree", &src.index], None)?;
            tmp.run(
                path,
                &["apply", "--cached", "--whitespace=nowarn", "-"],
                Some(&src.patch(&chosen)?),
            )?;
            let tree = tmp.run(path, &["write-tree"], None)?;
            if tree == before {
                return Err(invalid("Empty commit"));
            }
            let patch = GitService::run_git(
                path,
                &[
                    "diff",
                    "--no-color",
                    "--no-ext-diff",
                    "--no-textconv",
                    &before,
                    &tree,
                    "--",
                ],
            )?;
            steps.push(
                json!({"message":message,"ids":ids,"before":before,"tree":tree,"patch":patch}),
            );
            before = tree;
        }
        Ok(
            json!({"version":version,"head":src.head,"branch":src.branch,"work":src.work,"drafts":drafts,"steps":steps}),
        )
    }
    pub fn commit_sequence(path: &Path, review: &Value) -> CoreResult<Value> {
        let version = review["version"]
            .as_str()
            .ok_or_else(|| invalid("Missing review"))?;
        let verify = || -> CoreResult<()> {
            if Self::sequence_preview(path, version, &review["drafts"])? != *review {
                return Err(invalid("Review changed. Refresh before committing."));
            }
            Ok(())
        };
        verify()?;
        let backup = Self::checkpoint(path, "Before ordered commits", false)?;
        verify()?;
        PENDING.lock().unwrap().remove(path);
        Self::run_sequence(path, review, backup, Vec::new(), false)
    }
    pub fn resume_sequence(path: &Path, review: &Value) -> CoreResult<Value> {
        let saved = PENDING
            .lock()
            .unwrap()
            .get(path)
            .filter(|s| s.review == *review)
            .cloned()
            .ok_or(invalid("No matching interrupted sequence in this session"))?;
        Self::run_sequence(path, review, saved.backup, saved.completed, true)
    }
    fn run_sequence(
        path: &Path,
        review: &Value,
        backup: String,
        mut completed: Vec<String>,
        mut retry: bool,
    ) -> CoreResult<Value> {
        let version = review["version"].as_str().unwrap();
        let mut head = completed
            .last()
            .cloned()
            .unwrap_or_else(|| review["head"].as_str().unwrap().to_owned());
        for step in review["steps"]
            .as_array()
            .unwrap()
            .iter()
            .skip(completed.len())
        {
            let run = || -> CoreResult<String> {
                Self::require_idle(path)?;
                let state = Source::read(path, version.starts_with("all-"))?;
                if state.head != head
                    || state.branch != review["branch"]
                    || state.index != step[if retry { "tree" } else { "before" }]
                    || git(path, &["rev-parse", "HEAD^{tree}"])? != step["before"]
                    || state.work != review["work"]
                {
                    return Err(invalid("Repository changed. Review remaining work."));
                }
                let tree = step["tree"].as_str().unwrap();
                if !retry {
                    git(path, &["read-tree", tree])?;
                }
                if let Err(err) = git(
                    path,
                    &[
                        "commit",
                        "--cleanup=verbatim",
                        "-m",
                        step["message"].as_str().unwrap(),
                    ],
                ) {
                    PENDING.lock().unwrap().insert(
                        path.to_path_buf(),
                        PendingSequence {
                            review: review.clone(),
                            backup: backup.clone(),
                            completed: completed.clone(),
                        },
                    );
                    return Err(CoreError::Git(format!(
                        "Retry available for unchanged staging. {err}"
                    )));
                }
                let id = git(path, &["rev-parse", "HEAD"])?;
                if git(path, &["rev-parse", "HEAD^{tree}"])? != tree
                    || git(path, &["rev-parse", "HEAD^"])? != head
                    || git(path, &["log", "-1", "--format=%B"])? != step["message"]
                {
                    return Err(CoreError::Git(format!(
                        "Commit {id} differs from preview. Inspect hooks and HEAD."
                    )));
                }
                Ok(id)
            };
            match run(){
                Ok(id)=>{retry=false;PENDING.lock().unwrap().remove(path);head=id.clone();completed.push(id)}
                Err(e)=>return Err(CoreError::Git(format!("Stopped at step {}. Completed [{}]. Inspect staging before continuing. Backup {backup}. {e}",completed.len()+1,completed.join(", ")))),
            }
        }
        Ok(json!({"commits":completed,"backup":backup}))
    }
}

impl GitService {
    pub fn draft_checkout_preview(path: &Path, version: &str, draft: &Value) -> CoreResult<Value> {
        let label = draft["label"]
            .as_str()
            .filter(|name| {
                !name.is_empty()
                    && name.len() <= 64
                    && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            })
            .ok_or_else(|| invalid("Use letters, digits or hyphens for the task name"))?;
        let review = Self::sequence_preview(path, version, &json!([draft]))?;
        let tree = review["steps"][0]["tree"].as_str().unwrap();
        let branch = format!("naxios-{label}-{}", &tree[..8]);
        let root = git(path, &["rev-parse", "--show-toplevel"])?;
        let dest = Path::new(&root).with_file_name(&branch);
        if dest
            .try_exists()
            .map_err(|e| CoreError::Git(e.to_string()))?
            || !git(
                path,
                &[
                    "for-each-ref",
                    "--format=%(refname)",
                    &format!("refs/heads/{branch}"),
                ],
            )?
            .is_empty()
        {
            return Err(invalid(
                "Destination or branch already exists. Inspect your worktrees.",
            ));
        }
        Ok(
            json!({"review":review,"branch":branch,"destination":dest,"draft":draft,"version":version}),
        )
    }
    pub fn prepare_draft(path: &Path, plan: &Value) -> CoreResult<Value> {
        let current = Self::draft_checkout_preview(
            path,
            plan["version"].as_str().unwrap_or(""),
            &plan["draft"],
        )?;
        if current != *plan {
            return Err(invalid("Draft changed. Preview again."));
        }
        let base = current["review"]["head"].as_str().unwrap();
        let dest = current["destination"]
            .as_str()
            .ok_or_else(|| invalid("Invalid destination"))?;
        let branch = current["branch"].as_str().unwrap();
        let tree = current["review"]["steps"][0]["tree"].as_str().unwrap();
        git(path, &["worktree", "add", "-b", branch, dest, base])?;
        let apply = || -> CoreResult<()> {
            let root = Path::new(dest);
            if git(root, &["rev-parse", "HEAD"])? != base
                || !git(root, &["status", "--porcelain", "--ignored"])?.is_empty()
            {
                return Err(invalid("Checkout changed before staging"));
            }
            git(root, &["read-tree", "-m", "-u", base, tree])?;
            if git(root, &["write-tree"])? != tree {
                return Err(invalid("Unexpected staged tree"));
            }
            Ok(())
        };
        apply().map_err(|e| {
            CoreError::Git(format!(
                "Worktree created at {dest}. Inspect it before continuing. {e}"
            ))
        })?;
        Ok(json!({"destination":dest,"branch":branch,"tree":tree}))
    }
}
