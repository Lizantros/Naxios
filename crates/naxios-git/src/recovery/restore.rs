use super::*;
use std::{fs, io::Write, path::PathBuf};
use syn::spanned::Spanned;
const MAX: u64 = 524288;
fn io(e: std::io::Error) -> CoreError {
    CoreError::Git(e.to_string())
}

fn target(root: &Path, name: &str) -> CoreResult<PathBuf> {
    let mut path = root.to_owned();
    let mut components = name.split('/').peekable();
    while let Some(part) = components.next() {
        let stem = part.split('.').next().unwrap_or("").to_ascii_uppercase();
        if part.is_empty()
            || part.ends_with(['.', ' '])
            || part.contains(['\\', ':', '~', '\u{fffd}'])
            || part.chars().any(char::is_control)
            || part.eq_ignore_ascii_case(".git")
            || matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || ((stem.starts_with("COM") || stem.starts_with("LPT")) && stem.len() == 4)
        {
            return Err(invalid("Unsafe restore path"));
        }
        path.push(part);
        match fs::symlink_metadata(&path) {
            Ok(meta) => {
                #[cfg(windows)]
                {
                    use std::os::windows::fs::MetadataExt;
                    if meta.file_attributes() & 0x400 != 0 {
                        return Err(invalid("Linked path refused"));
                    }
                }
                if components.peek().is_some() {
                    if !meta.is_dir() || path.join(".git").exists() {
                        return Err(invalid("Select a directory in this repository"));
                    }
                } else if !meta.is_file() || meta.len() > MAX || meta.permissions().readonly() {
                    return Err(invalid("Choose a writable regular file up to 512 KiB"));
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && components.peek().is_none() => {}
            Err(e) => return Err(io(e)),
        }
    }
    Ok(path)
}
fn bytes(path: &Path) -> CoreResult<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(b) if b.len() <= MAX as usize => Ok(Some(b)),
        Ok(_) => Err(invalid("File exceeds 512 KiB")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(io(e)),
    }
}
fn hash(repo: &Path, content: Option<&[u8]>) -> CoreResult<String> {
    match content {
        Some(b) => Ok(
            GitService::run_git_stdin(repo, &["hash-object", "--stdin"], b)?
                .trim()
                .to_owned(),
        ),
        None => Ok("absent".into()),
    }
}
fn blob(repo: &Path, rev: &str, name: &str) -> CoreResult<Option<Vec<u8>>> {
    let entry = git(
        repo,
        &["--literal-pathspecs", "ls-tree", "-z", rev, "--", name],
    )?;
    if entry.is_empty() {
        return Ok(None);
    }
    let (meta, path) = entry.split_once('\t').ok_or(invalid("Invalid path"))?;
    if !meta.starts_with("100644 blob ") || path.strip_suffix('\0') != Some(name) {
        return Err(invalid("Only regular non-executable blobs are supported"));
    }
    let id = oid(meta.split_whitespace().last().unwrap_or(""))?;
    if git(repo, &["cat-file", "-s", id])?
        .parse::<u64>()
        .unwrap_or(u64::MAX)
        > MAX
    {
        return Err(invalid("File exceeds 512 KiB"));
    }
    let out = no_window(&mut Command::new("git"))
        .current_dir(repo)
        .args(["cat-file", "blob", id])
        .output()
        .map_err(io)?;
    if !out.status.success() {
        return Err(invalid("Missing blob"));
    }
    Ok(Some(out.stdout))
}
fn body(src: &str, symbol: &str) -> CoreResult<std::ops::Range<usize>> {
    let parsed = syn::parse_str::<syn::File>(src)
        .map_err(|_| invalid("Rust syntax error. No changes applied."))?;
    let mut matches = parsed.items.iter().filter_map(|item| match item {
        syn::Item::Fn(f) if f.sig.ident == symbol => Some(f.block.span().byte_range()),
        _ => None,
    });
    let span = matches
        .next()
        .ok_or(invalid("Choose a top-level Rust function in both files"))?;
    if matches.next().is_some()
        || !src
            .get(span.clone())
            .is_some_and(|s| s.starts_with('{') && s.ends_with('}'))
    {
        return Err(invalid("Ambiguous Rust function or source range"));
    }
    Ok(span)
}
fn transplant(old: &[u8], source: &[u8], symbol: &str) -> CoreResult<Vec<u8>> {
    let mut dest = String::from_utf8(old.to_vec()).map_err(|_| invalid("Expected UTF-8 Rust"))?;
    let src = std::str::from_utf8(source).map_err(|_| invalid("Expected UTF-8 Rust"))?;
    let region = body(&dest, symbol)?;
    let mut replacement = src[body(src, symbol)?].replace("\r\n", "\n");
    if dest.contains("\r\n") {
        replacement = replacement.replace('\n', "\r\n")
    }
    dest.replace_range(region, &replacement);
    body(&dest, symbol)?;
    if dest.len() > MAX as usize {
        return Err(invalid("Result too large"));
    }
    Ok(dest.into_bytes())
}
fn crlf(content: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for &b in content {
        if b == b'\n' && out.last() != Some(&b'\r') {
            out.push(b'\r')
        }
        out.push(b)
    }
    out
}
fn render(before: Option<&[u8]>, after: Option<&[u8]>) -> Option<String> {
    let left = std::str::from_utf8(before.unwrap_or_default()).ok()?;
    let right = std::str::from_utf8(after.unwrap_or_default()).ok()?;
    if left.contains('\0') || right.contains('\0') {
        return None;
    }
    let a: Vec<_> = left.split_inclusive('\n').collect();
    let b: Vec<_> = right.split_inclusive('\n').collect();
    let start = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let end = a[start..]
        .iter()
        .rev()
        .zip(b[start..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let mut out = format!("@@ line {} @@\n", start + 1);
    for (mark, lines) in [
        ('-', &a[start..a.len() - end]),
        ('+', &b[start..b.len() - end]),
    ] {
        for line in lines {
            out.push(mark);
            out.push_str(line);
            if !line.ends_with('\n') {
                out.push_str("\n\\ No newline at end of file\n")
            }
        }
    }
    Some(out)
}
struct Plan {
    view: Value,
    path: PathBuf,
    before: Option<Vec<u8>>,
    after: Option<Vec<u8>>,
}
fn plan(repo: &Path, spec: &Value) -> CoreResult<Plan> {
    let name = spec["path"].as_str().ok_or(invalid("Missing file"))?;
    let root = git(repo, &["rev-parse", "--show-toplevel"])?;
    let path = target(Path::new(&root), name)?;
    let before = bytes(&path)?;
    let head = resolve(repo, "HEAD")?;
    let index = git(
        repo,
        &[
            "--literal-pathspecs",
            "ls-files",
            "--stage",
            "-z",
            "--",
            name,
        ],
    )?;
    if !index.is_empty()
        && (!index.starts_with("100644 ")
            || index.split_once('\t').map(|x| x.1) != Some(format!("{name}\0").as_str())
            || !index.contains(" 0\t"))
    {
        return Err(invalid(
            "Resolve conflicts and check the exact tracked filename",
        ));
    }
    let from = hash(repo, before.as_deref())?;
    let key = hash(repo, Some(name.as_bytes()))?;
    let undo = spec["undo"].as_str();
    let (rev, after) = if let Some(point) = undo {
        GitService::checked_point(repo, point)?;
        let subject = git(repo, &["show", "-s", "--format=%s", point])?;
        let prefix = format!("Naxios restore {key} {from} ");
        let mode = subject
            .strip_prefix(&prefix)
            .and_then(|s| s.split_whitespace().next())
            .ok_or(invalid("Destination changed since restore"))?;
        let prior = blob(repo, point, name)?;
        let restored = match mode {
            "exact" => prior,
            "crlf" => prior.map(|b| crlf(&b)),
            _ => return Err(invalid("Unknown backup format")),
        };
        (point.to_string(), restored)
    } else {
        if before.is_some() && index.is_empty() {
            return Err(invalid("Move or stage the untracked file before restoring"));
        }
        let rev = explore::revision(repo, spec["revision"].as_str().unwrap_or(""))?;
        let mut after = blob(repo, &rev, name)?;
        if let Some(symbol) = spec.get("symbol") {
            if !name.ends_with(".rs") {
                return Err(invalid("Select a Rust source file"));
            }
            after = Some(transplant(
                before.as_deref().ok_or(invalid("Missing destination"))?,
                after.as_deref().ok_or(invalid("Missing historical file"))?,
                symbol.as_str().ok_or(invalid("Missing symbol"))?,
            )?);
        }
        (rev, after)
    };
    if before == after {
        return Err(invalid("No changes to restore"));
    }
    let to = hash(repo, after.as_deref())?;
    let kind = if before.is_none() {
        "Add"
    } else if after.is_none() {
        "Delete"
    } else {
        "Replace"
    };
    let patch = render(before.as_deref(), after.as_deref());
    let view = json!({"spec":spec,"head":head,"revision":rev,"index":index,"path":name,"kind":kind,"before":from,"after":to,"bytes":after.as_ref().map(Vec::len),"patch":patch,"key":key});
    Ok(Plan {
        view,
        path,
        before,
        after,
    })
}

impl GitService {
    pub fn restore_preview(repo: &Path, spec: &Value) -> CoreResult<Value> {
        Ok(plan(repo, spec)?.view)
    }
    pub fn restore_reviewed(repo: &Path, review: &Value) -> CoreResult<Value> {
        let spec = &review["spec"];
        let p = plan(repo, spec)?;
        if p.view != *review {
            return Err(invalid("Restore preview changed. Refresh first."));
        }
        let name = review["path"].as_str().unwrap();
        let mode = if p
            .before
            .as_ref()
            .is_some_and(|b| b.windows(2).any(|w| w == b"\r\n"))
        {
            "crlf"
        } else {
            "exact"
        };
        let reason = format!(
            "Naxios restore {} {} {mode}",
            review["key"].as_str().unwrap(),
            review["after"].as_str().unwrap()
        );
        let point = Self::checkpoint(repo, &reason, false)?;
        let backup = blob(repo, &point, name)?;
        let backup = if mode == "crlf" {
            backup.map(|b| crlf(&b))
        } else {
            backup
        };
        if backup != p.before {
            // Undo of an added, untracked file is safe only while its exact originating blob still exists.
            if !(spec["undo"].is_string()
                && p.after.is_none()
                && backup.is_none()
                && git(
                    repo,
                    &["cat-file", "-t", review["before"].as_str().unwrap()],
                )? == "blob")
            {
                return Err(invalid(
                    "Checkpoint cannot reproduce this file exactly. Restore cancelled.",
                ));
            }
        }
        if Self::restore_preview(repo, spec)? != *review {
            return Err(invalid("Destination changed during backup"));
        }
        if let Some(content) = p.after {
            let temp = TempIndex(
                p.path
                    .with_file_name(format!(".naxios-{}.tmp", uuid::Uuid::new_v4())),
            );
            let mut f = fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&temp.0)
                .map_err(io)?;
            f.write_all(&content).map_err(io)?;
            f.sync_all().map_err(io)?;
            drop(f);
            if p.before.is_some() {
                fs::set_permissions(&temp.0, fs::metadata(&p.path).map_err(io)?.permissions())
                    .map_err(io)?
            }
            if bytes(&p.path)? != p.before {
                return Err(invalid("Destination changed during write"));
            }
            if p.before.is_none() {
                fs::hard_link(&temp.0, &p.path).map_err(io)?
            } else {
                fs::rename(&temp.0, &p.path).map_err(io)?
            }
        } else {
            if bytes(&p.path)? != p.before {
                return Err(invalid("Destination changed before removal"));
            }
            fs::remove_file(&p.path).map_err(io)?;
        }
        Ok(json!({"checkpoint":point,"path":name,"kind":review["kind"]}))
    }
}
#[cfg(test)]
mod tests {
    use super::super::tests::Fixture;
    use super::*;
    #[test]
    fn restored_file_preserves_staging_and_undo_is_scoped() {
        let f = Fixture::new();
        let p = f.0.join("repo");
        let file = p.join("file");
        fs::write(&file, b"staged\n").unwrap();
        git(&p, &["add", "file"]).unwrap();
        let idx = git(&p, &["write-tree"]).unwrap();
        fs::write(&file, b"before\r\n").unwrap();
        let spec = json!({"revision":"HEAD","path":"file"});
        let stale = GitService::restore_preview(&p, &spec).unwrap();
        fs::write(&file, b"changed\r\n").unwrap();
        assert!(GitService::restore_reviewed(&p, &stale).is_err());
        assert_eq!(fs::read(&file).unwrap(), b"changed\r\n");
        let review = GitService::restore_preview(&p, &spec).unwrap();
        let done = GitService::restore_reviewed(&p, &review).unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"base\n");
        fs::write(p.join(".gitignore"), b"later\n").unwrap();
        let undo = json!({"undo":done["checkpoint"],"path":"file"});
        let back = GitService::restore_preview(&p, &undo).unwrap();
        GitService::restore_reviewed(&p, &back).unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"changed\r\n");
        assert_eq!(fs::read(p.join(".gitignore")).unwrap(), b"later\n");
        assert_eq!(idx, git(&p, &["write-tree"]).unwrap());
        assert!(GitService::restore_preview(&p, &undo).is_err());
    }
    #[test]
    fn rust_body_only_preserves_signature_and_adjacent_edits() {
        let f = Fixture::new();
        let p = f.0.join("repo");
        let file = p.join("code.rs");
        fs::write(&file, "fn amount() -> i32 { 4 }\nfn other() {}\n").unwrap();
        git(&p, &["add", "code.rs"]).unwrap();
        git(&p, &["commit", "-m", "source"]).unwrap();
        let spec = json!({"revision":"HEAD","path":"code.rs","symbol":"amount"});
        for bad in [
            "fn amount() {",
            "fn amount() {} fn amount() {}",
            "fn missing() {}",
        ] {
            fs::write(&file, bad).unwrap();
            assert!(GitService::restore_preview(&p, &spec).is_err())
        }
        fs::write(
            &file,
            "// café\npub fn amount() -> i32 { 2 }\nfn other() { println!(\"kept\"); }\n",
        )
        .unwrap();
        let review = GitService::restore_preview(&p, &spec).unwrap();
        GitService::restore_reviewed(&p, &review).unwrap();
        assert_eq!(
            fs::read_to_string(file).unwrap(),
            "// café\npub fn amount() -> i32 { 4 }\nfn other() { println!(\"kept\"); }\n"
        );
    }
    #[test]
    fn binary_add_delete_and_untracked_collisions() {
        let f = Fixture::new();
        let p = f.0.join("repo");
        let path = p.join("data.bin");
        let first = resolve(&p, "HEAD").unwrap();
        fs::write(&path, [1, 0, 255]).unwrap();
        git(&p, &["add", "data.bin"]).unwrap();
        git(&p, &["commit", "-m", "data"]).unwrap();
        let second = resolve(&p, "HEAD").unwrap();
        let del =
            GitService::restore_preview(&p, &json!({"revision":first,"path":"data.bin"})).unwrap();
        assert_eq!(del["kind"], "Delete");
        GitService::restore_reviewed(&p, &del).unwrap();
        assert!(!path.exists());
        git(&p, &["add", "-u"]).unwrap();
        git(&p, &["commit", "-m", "removed"]).unwrap();
        let spec = json!({"revision":second,"path":"data.bin"});
        fs::write(&path, b"private").unwrap();
        assert!(GitService::restore_preview(&p, &spec).is_err());
        fs::remove_file(&path).unwrap();
        let add = GitService::restore_preview(&p, &spec).unwrap();
        assert!(add["patch"].is_null());
        let result = GitService::restore_reviewed(&p, &add).unwrap();
        assert_eq!(fs::read(&path).unwrap(), [1, 0, 255]);
        let undo = GitService::restore_preview(
            &p,
            &json!({"path":"data.bin","undo":result["checkpoint"]}),
        )
        .unwrap();
        GitService::restore_reviewed(&p, &undo).unwrap();
        assert!(!path.exists());
        for bad in [
            ".git/config",
            "../file",
            "C:/test",
            "/absolute",
            "dir\\file",
            "a:ads",
        ] {
            assert!(
                GitService::restore_preview(&p, &json!({"path":bad,"revision":"HEAD"})).is_err()
            );
        }
    }
}
