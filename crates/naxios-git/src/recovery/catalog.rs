use super::{git, invalid, json, limit, oid, CoreResult, GitService, Path, Value};
use std::{
    collections::{BTreeMap, HashSet},
    time::{SystemTime, UNIX_EPOCH},
};

fn paths(repo: &Path, args: &[&str]) -> CoreResult<Vec<String>> {
    let raw = GitService::run_git(repo, args)?;
    if raw.contains('\u{fffd}') {
        return Err(invalid("A path cannot be displayed safely as UTF-8."));
    }
    Ok(raw.split_terminator('\0').map(String::from).collect())
}

impl GitService {
    pub fn capture_preview(repo: &Path) -> CoreResult<Value> {
        let root = git(repo, &["rev-parse", "--show-toplevel"])?;
        let root = Path::new(&root);
        let names = paths(root, &["ls-files", "--others", "--exclude-standard", "-z"])?;
        let ignored = paths(
            root,
            &[
                "ls-files",
                "--others",
                "--ignored",
                "--exclude-standard",
                "--directory",
                "-z",
            ],
        )?;
        let mut total = 0u64;
        let mut files = Vec::new();
        for name in names {
            let meta = std::fs::symlink_metadata(root.join(&name)).ok();
            let supported = meta.as_ref().is_some_and(|m| m.is_file());
            let bytes = meta.as_ref().map(|m| m.len()).unwrap_or(0);
            let modified = meta
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|t| t.as_nanos().to_string());
            if supported {
                total += bytes
            }
            files.push(json!({"path":name,"bytes":bytes,"supported":supported,"large":bytes>=50*1024*1024,"modified":modified}));
        }
        Ok(json!({"files":files,"ignored":ignored,"total":total}))
    }
    pub(super) fn point_files(repo: &Path, id: &str) -> CoreResult<Value> {
        Self::checked_point(repo, id)?;
        let mut map = BTreeMap::new();
        let head = format!("{id}^1");
        let index = format!("{id}^2");
        for (left, right, key) in [
            (&head[..], &index[..], "staged"),
            (&index[..], id, "working"),
        ] {
            let fields = paths(
                repo,
                &[
                    "diff",
                    "--name-status",
                    "--no-renames",
                    "-z",
                    left,
                    right,
                    "--",
                ],
            )?;
            for pair in fields.chunks_exact(2) {
                let row = map
                    .entry(pair[1].clone())
                    .or_insert_with(|| json!({"path":pair[1]}));
                row[key] = json!(pair[0]);
            }
        }
        Ok(json!(map.into_values().collect::<Vec<_>>()))
    }
    pub(super) fn point_diff(repo: &Path, id: &str, file: &str) -> CoreResult<Value> {
        Self::checked_point(repo, id)?;
        if file.is_empty() || file.contains('\0') {
            return Err(invalid("Choose a checkpoint file"));
        }
        let diff = |from: &str, to: &str| {
            git(
                repo,
                &[
                    "--literal-pathspecs",
                    "diff",
                    "--no-renames",
                    "--no-ext-diff",
                    "--no-textconv",
                    from,
                    to,
                    "--",
                    file,
                ],
            )
            .map(limit)
        };
        let index = format!("{id}^2");
        Ok(json!({"staged":diff(&format!("{id}^1"),&index)?,"working":diff(&index,id)?}))
    }
    pub(super) fn catalog(repo: &Path) -> CoreResult<Value> {
        let refs = git(
            repo,
            &[
                "for-each-ref",
                "--sort=-creatordate",
                "--format=%(refname)%09%(objectname)%09%(creatordate:unix)%09%(subject)",
                "refs/naxios/",
            ],
        )?;
        let pins: HashSet<_> = refs
            .lines()
            .filter_map(|l| l.split('\t').next()?.strip_prefix("refs/naxios/pins/"))
            .collect();
        let mut result = vec![];
        for line in refs.lines() {
            let mut fields = line.splitn(4, '\t');
            let name = fields.next().unwrap_or_default();
            let archived = name.starts_with("refs/naxios/archive/");
            if !archived && !name.starts_with("refs/naxios/checkpoints/") {
                continue;
            }
            let id = fields.next().unwrap_or_default();
            if oid(id).is_err() || name.rsplit('/').next() != Some(id) {
                continue;
            }
            let seconds = fields
                .next()
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0);
            result.push(json!({"id":id,"date":seconds,"title":fields.next().unwrap_or_default(),"pinned":pins.contains(id),"archived":archived}));
        }
        Ok(json!(result))
    }
    pub fn set_pin(repo: &Path, id: &str, pin: bool) -> CoreResult<String> {
        Self::checked_point(repo, id)?;
        let action = if pin { "create" } else { "delete" };
        let tx = format!(
            "verify refs/naxios/checkpoints/{id} {id}\n{action} refs/naxios/pins/{id} {id}\n"
        );
        Self::run_git_stdin(repo, &["update-ref", "--stdin"], tx.as_bytes())?;
        Ok(if pin {
            "Checkpoint pinned"
        } else {
            "Pin removed"
        }
        .into())
    }
    // Archiving moves refs atomically. A recovery already using the commit
    // retains access, and no Git objects are deleted or garbage collected.
    pub fn archive_points(repo: &Path, ids: &[String], days: u64) -> CoreResult<String> {
        if ids.is_empty() || !(1..=36500).contains(&days) {
            return Err(invalid("Choose checkpoints and a valid age"));
        }
        let rows = Self::catalog(repo)?;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let mut tx = String::new();
        for id in ids {
            oid(id)?;
            let row = rows
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["id"] == *id)
                .ok_or_else(|| invalid("Checkpoint missing. Refresh the list."))?;
            let created = row["date"].as_u64().unwrap_or(0);
            if row["archived"] == true
                || row["pinned"] == true
                || created == 0
                || now.saturating_sub(created) < days * 86400
            {
                return Err(invalid(
                    "Checkpoint is protected or too recent. Refresh the preview.",
                ));
            }
            tx.push_str(&format!("verify refs/naxios/pins/{id}\ncreate refs/naxios/archive/{id} {id}\ndelete refs/naxios/checkpoints/{id} {id}\n"));
        }
        Self::run_git_stdin(repo, &["update-ref", "--stdin"], tx.as_bytes())?;
        Ok(format!(
            "Archived {} checkpoints. Restore them from Archive.",
            ids.len()
        ))
    }
    pub fn unarchive_point(repo: &Path, id: &str) -> CoreResult<String> {
        oid(id)?;
        let tx = format!(
            "create refs/naxios/checkpoints/{id} {id}\ndelete refs/naxios/archive/{id} {id}\n"
        );
        Self::run_git_stdin(repo, &["update-ref", "--stdin"], tx.as_bytes())?;
        Ok("Returned checkpoint to the active list".into())
    }
}
