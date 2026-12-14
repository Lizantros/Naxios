use super::*;

struct PrivateIndex(TempIndex);
impl PrivateIndex {
    fn new(path: &Path) -> CoreResult<Self> {
        let dir = git(path, &["rev-parse", "--absolute-git-dir"])?;
        Ok(Self(TempIndex(
            Path::new(&dir).join(format!("nx-{}.index", uuid::Uuid::new_v4())),
        )))
    }
    fn run(&self, path: &Path, args: &[&str]) -> CoreResult<String> {
        let out = no_window(&mut Command::new("git"))
            .current_dir(path)
            .env("GIT_INDEX_FILE", &self.0 .0)
            .args(args)
            .output()
            .map_err(|e| CoreError::Git(e.to_string()))?;
        if !out.status.success() {
            return Err(CoreError::Git(
                String::from_utf8_lossy(&out.stderr).into_owned(),
            ));
        }
        Ok(String::from_utf8_lossy(&out.stdout).trim_end().to_owned())
    }
}

impl GitService {
    pub fn file_review(path: &Path, file: &str) -> CoreResult<Value> {
        let status = Self::status(path)?;
        if file.contains('\u{fffd}') || !status.files.iter().any(|f| f.path == file) {
            return Err(invalid("Choose an exact changed path from Git status."));
        }
        let root = git(path, &["rev-parse", "--show-toplevel"])?;
        let full = Path::new(&root).join(file);
        let content = match std::fs::symlink_metadata(&full) {
            Ok(m) if m.is_file() => Some(git(
                Path::new(&root),
                &["hash-object", "--no-filters", "--", file],
            )?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            _ => return Err(invalid("Choose a regular file or deletion.")),
        };
        Ok(
            json!({"head":resolve(path,"HEAD")?,"branch":status.branch,"index":git(path,&["write-tree"])?,"path":file,"content":content}),
        )
    }
    pub fn stage_reviewed_file(path: &Path, review: &Value, stage: bool) -> CoreResult<String> {
        let file = review["path"]
            .as_str()
            .ok_or_else(|| invalid("Missing path"))?;
        let verify = || -> CoreResult<()> {
            if Self::file_review(path, file)? != *review {
                return Err(invalid("Changed file or index. Preview again."));
            }
            Ok(())
        };
        verify()?;
        Self::checkpoint(
            path,
            if stage {
                "Before file stage"
            } else {
                "Before file unstage"
            },
            false,
        )?;
        verify()?;
        let literal = format!(":(top,literal){file}");
        if stage {
            git(path, &["add", "--", &literal])?;
        } else {
            git(path, &["reset", "HEAD", "--", &literal])?;
        }
        Ok(file.into())
    }
    pub fn reviewed_branch(
        path: &Path,
        branch: &str,
        head: &str,
        create: bool,
    ) -> CoreResult<String> {
        if branch.starts_with('-')
            || branch.starts_with("@{")
            || branch.starts_with("naxios-retired/")
            || git(path, &["check-ref-format", "--branch", branch])? != branch
        {
            return Err(invalid("Invalid local branch name."));
        }
        let verify = || -> CoreResult<()> {
            if resolve(path, "HEAD")? != oid(head)?
                || !git(path, &["status", "--porcelain"])?.is_empty()
            {
                return Err(invalid("HEAD changed or checkout is dirty."));
            }
            if !create {
                resolve(path, &format!("refs/heads/{branch}"))?;
            }
            Ok(())
        };
        verify()?;
        Self::checkpoint(path, "Before branch switch", false)?;
        verify()?;
        if create {
            git(
                path,
                &["switch", "--no-overwrite-ignore", "-c", branch, head],
            )
        } else {
            git(
                path,
                &[
                    "switch",
                    "--no-overwrite-ignore",
                    "--no-guess",
                    "--",
                    branch,
                ],
            )
        }
    }
    pub(super) fn action_history(path: &Path) -> CoreResult<Value> {
        let head = resolve(path, "HEAD")?;
        let dirty = !git(path, &["status", "--porcelain"])?.is_empty();
        let mut rows = vec![];
        let log = git(
            path,
            &[
                "reflog",
                "show",
                "--all",
                "--date=unix",
                "--format=%gD%x09%H%x09%gs",
                "-300",
            ],
        )?;
        for line in log.lines() {
            let fields: Vec<_> = line.splitn(3, '\t').collect();
            if fields.len() != 3 {
                continue;
            }
            let Some((name, time)) = fields[0].rsplit_once("@{") else {
                continue;
            };
            if !name.starts_with("refs/heads/") {
                continue;
            }
            let date = time
                .trim_end_matches('}')
                .parse::<u64>()
                .unwrap_or_default();
            let status = if name.starts_with("refs/heads/naxios-retired/") {
                "See local branch recovery"
            } else if fields[1] != head {
                "HEAD moved · review in History"
            } else if dirty {
                "Local changes · clean up before revert"
            } else {
                "Review in History"
            };
            rows.push(json!({"id":fields[1],"date":date,"title":fields[2],"detail":name.trim_start_matches("refs/heads/"),"status":status}));
        }
        let points = git(
            path,
            &[
                "for-each-ref",
                "--sort=-creatordate",
                "--count=200",
                "--format=%(objectname)%09%(creatordate:unix)%09%(parent)%09%(subject)",
                "refs/naxios/checkpoints/",
            ],
        )?;
        for line in points.lines() {
            let fields: Vec<_> = line.splitn(4, '\t').collect();
            if fields.len() != 4 {
                continue;
            }
            let same = fields[2].split_whitespace().next() == Some(head.as_str());
            rows.push(json!({"id":fields[0],"date":fields[1].parse::<u64>().unwrap_or_default(),"title":fields[3],"detail":"Checkpoint","point":true,"status":if same {"Review staging or recover separately"} else {"HEAD moved · separate worktree only"}}));
        }
        rows.sort_by_key(|r| std::cmp::Reverse(r["date"].as_u64().unwrap_or(0)));
        Ok(json!(rows))
    }

    // Resolve unmerged entries in the private index only. Keep stage-zero
    // resolutions separate from later working edits, including marker edits.
    pub(super) fn pending_merge(path: &Path) -> CoreResult<Value> {
        let file = path.join(git(path, &["rev-parse", "--git-path", "MERGE_HEAD"])?);
        if !file.exists() {
            return Ok(Value::Null);
        }
        let other = std::fs::read_to_string(file).map_err(|e| CoreError::Git(e.to_string()))?;
        let head = resolve(path, "HEAD")?;
        let index = PrivateIndex::new(path)?;
        let live = path.join(git(path, &["rev-parse", "--git-path", "index"])?);
        std::fs::copy(live, &index.0 .0).map_err(|e| CoreError::Git(e.to_string()))?;
        let unmerged = Self::run_git(path, &["diff", "--name-only", "--diff-filter=U", "-z"])?;
        if unmerged.contains('\u{fffd}') {
            return Err(invalid("Unsupported conflict path"));
        }
        let names: Vec<_> = unmerged.split_terminator('\0').collect();
        for file in &names {
            index.run(path, &["--literal-pathspecs", "add", "-u", "--", file])?;
        }
        let staged = index.run(path, &["write-tree"])?;
        index.run(path, &["add", "-u", "--", ":/"])?;
        let work = index.run(path, &["write-tree"])?;
        let patch = git(
            path,
            &[
                "diff",
                "--stat",
                "--no-ext-diff",
                "--no-textconv",
                &head,
                &work,
                "--",
            ],
        )?;
        Ok(
            json!({"head":head,"other":other.trim(),"branch":git(path,&["rev-parse","--abbrev-ref","HEAD"])?,"staged":staged,"work":work,"conflicts":names,"patch":limit(patch)}),
        )
    }

    pub fn abort_reviewed(path: &Path, review: &Value) -> CoreResult<String> {
        if review.is_null() || Self::pending_merge(path)? != *review {
            return Err(invalid("Merge changed. Refresh before aborting."));
        }
        let head = review["head"].as_str().unwrap();
        let index = commit_tree(
            path,
            review["staged"].as_str().unwrap(),
            &[head],
            "Naxios index",
        )?;
        let id = commit_tree(
            path,
            review["work"].as_str().unwrap(),
            &[head, &index],
            &format!(
                "Before aborting merge · {}",
                review["branch"].as_str().unwrap()
            ),
        )?;
        git(
            path,
            &["update-ref", &format!("refs/naxios/checkpoints/{id}"), &id],
        )?;
        if Self::pending_merge(path)? != *review {
            return Err(invalid("Merge changed during backup. Review again."));
        }
        git(path, &["merge", "--abort"])
            .map_err(|e| CoreError::Git(format!("Check Git status. Backup {id}. {e}")))?;
        Ok(format!(
            "Merge aborted. Tracked files saved in checkpoint {}",
            id
        ))
    }
}

impl GitService {
    pub(super) fn conflict_plan(path: &Path, review: &Value, choices: &Value) -> CoreResult<Value> {
        let source = review["source"].as_str().unwrap_or("");
        let target = review["target"].as_str().unwrap_or("");
        let simulation = Self::simulate(path, source, target)?;
        if simulation != *review || simulation["kind"] != "Conflicts" {
            return Err(invalid("Preview changed. Simulate again."));
        }
        let choices = choices
            .as_object()
            .ok_or_else(|| invalid("Expected a map of file choices"))?;
        let files = simulation["conflicts"].as_array().unwrap();
        if choices.keys().any(|k| !files.iter().any(|f| f == k)) {
            return Err(invalid("Unknown conflict path"));
        }
        let index = PrivateIndex::new(path)?;
        let tree = simulation["tree"].as_str().unwrap();
        index.run(path, &["read-tree", tree])?;
        let mut unresolved = files.len();
        for (file, choice) in choices {
            let side = match choice.as_str() {
                Some("ours") => "ours",
                Some("theirs") => "theirs",
                _ => return Err(invalid("Select a valid side")),
            };
            let entry = &simulation["stages"][file][side];
            if entry.is_null() {
                index.run(
                    path,
                    &[
                        "--literal-pathspecs",
                        "update-index",
                        "--force-remove",
                        "--",
                        file,
                    ],
                )?;
            } else {
                let mode = entry["mode"].as_str().unwrap();
                let hash = entry["id"].as_str().unwrap();
                index.run(
                    path,
                    &["update-index", "--add", "--cacheinfo", mode, hash, file],
                )?;
            }
            unresolved -= 1;
        }
        let result = index.run(path, &["write-tree"])?;
        let patch = git(
            path,
            &[
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "--stat",
                "--patch",
                simulation["ours"].as_str().unwrap(),
                &result,
                "--",
            ],
        )?;
        Ok(json!({"tree":result,"remaining":unresolved,"patch":limit(patch)}))
    }

    pub(super) fn conflict_file(path: &Path, review: &Value, file: &str) -> CoreResult<Value> {
        let current = Self::simulate(
            path,
            review["source"].as_str().unwrap_or(""),
            review["target"].as_str().unwrap_or(""),
        )?;
        if current != *review || current["stages"][file].is_null() {
            return Err(invalid("Refresh the conflict preview."));
        }
        let mut sides = json!({});
        for side in ["base", "ours", "theirs"] {
            let entry = &current["stages"][file][side];
            let Some(id) = entry["id"].as_str() else {
                sides[side] = json!({"kind":"Absent"});
                continue;
            };
            let size = git(path, &["cat-file", "-s", id])?
                .parse::<usize>()
                .unwrap_or(usize::MAX);
            let mut item = json!({"kind":"Binary or non-text","id":id,"bytes":size});
            if entry["mode"] == "160000" {
                item["kind"] = json!("Submodule")
            } else if size > 256000 {
                item["kind"] = json!("Large file")
            } else {
                let raw = Self::run_git(path, &["cat-file", "blob", id])?;
                if !raw.contains(['\0', '\u{fffd}']) {
                    item["kind"] = json!("Text");
                    item["text"] = json!(raw);
                    if side != "base" {
                        if let Some(base) = current["stages"][file]["base"]["id"].as_str() {
                            let diff = git(path,&["diff","--no-ext-diff","--no-textconv","--no-color","--unified=0",oid(base)?,oid(id)?,"--"])?;
                            let ranges:Vec<_>=diff.lines().filter(|line|line.starts_with("@@ -"))
                                .filter_map(|line|line.split_whitespace().nth(2))
                                .map(|span|span.trim_start_matches('+')).collect();
                            item["ranges"]=json!(ranges);
                        }
                    }
                }
            }
            sides[side] = item;
        }
        Ok(sides)
    }
}
