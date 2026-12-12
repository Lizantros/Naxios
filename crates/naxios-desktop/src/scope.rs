//! The provider gets text only. Naxios owns the path and writes one reviewed replacement.
use super::*;
use serde_json::{json, Value};
use std::{fs, io::Write, path::Path};

fn safe_file(root: &Path, name: &str) -> Result<PathBuf, String> {
    if name.len() > 500
        || name.contains(['\\', ':', '\0'])
        || name
            .split('/')
            .any(|s| s.is_empty() || s.starts_with('.') || s.ends_with([' ', '.']))
    {
        return Err("Choose a repository-relative path without hidden components".into());
    }
    let base = root.canonicalize().map_err(|e| e.to_string())?;
    let mut path = base.clone();
    for part in name.split('/') {
        path.push(part);
        let m = fs::symlink_metadata(&path).map_err(|_| "File missing. Relink it in Focus.")?;
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if m.file_attributes() & 0x400 != 0 {
                return Err("Junctions and links are outside the edit scope".into());
            }
        }
        if m.file_type().is_symlink() {
            return Err("Links are outside the edit scope".into());
        }
    }
    let path = path.canonicalize().map_err(|e| e.to_string())?;
    if !path.starts_with(&base) || !path.is_file() {
        return Err("Select a regular file inside the checkout".into());
    }
    Ok(path)
}
pub fn read(root: &Path, name: &str) -> Result<String, String> {
    let target = safe_file(root, name)?;
    if target.metadata().map_err(|e| e.to_string())?.len() > 64000 {
        return Err("Choose a text file under 64 KB".into());
    }
    let text = fs::read_to_string(&target).map_err(|_| "Choose a UTF-8 file")?;
    if text.contains('\0') {
        return Err("Binary file".into());
    }
    Ok(text)
}
pub fn propose(name: &str, source: &str, output: &str) -> Result<Value, String> {
    let value: Value = serde_json::from_str(output).map_err(|_| "Expected a JSON replacement")?;
    let before = value["before"].as_str().ok_or("Missing original text")?;
    let after = value["after"].as_str().ok_or("Missing replacement")?;
    if before.is_empty()
        || before == after
        || source.matches(before).count() != 1
        || after.contains('\0')
        || after.len() > 32000
        || output.contains("[redacted]")
    {
        return Err("Ambiguous, redacted or invalid replacement".into());
    }
    Ok(json!({"file":name,"original":source,"before":before,"after":after}))
}
fn write(root: &Path, edit: &Value) -> Result<(), String> {
    let name = edit["file"].as_str().ok_or("Missing scope")?;
    let path = safe_file(root, name)?;
    let current = read(root, name)?;
    if edit["original"] != current {
        return Err("File changed. Request a fresh proposal.".into());
    }
    let replacement = current.replacen(
        edit["before"].as_str().ok_or("Missing original")?,
        edit["after"].as_str().ok_or("Missing edit")?,
        1,
    );
    let temp = path.with_file_name(format!(".nx-edit-{}", uuid::Uuid::new_v4()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(|e| e.to_string())?;
    let update = || -> Result<(), String> {
        file.write_all(replacement.as_bytes())
            .and_then(|_| file.sync_all())
            .map_err(|e| e.to_string())?;
        drop(file);
        let permissions = fs::metadata(&path)
            .map_err(|e| e.to_string())?
            .permissions();
        fs::set_permissions(&temp, permissions).map_err(|e| e.to_string())?;
        if safe_file(root, name)? != path || read(root, name)? != current {
            return Err("File changed during review".into());
        }
        fs::rename(&temp, &path).map_err(|e| e.to_string())
    };
    let result = update();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}
pub fn checkout(
    state: &BackendState,
    id: &str,
    p: &Value,
    isolated: bool,
) -> Result<PathBuf, String> {
    let issue = state.storage.get_issue(id).map_err(|e| e.to_string())?;
    if issue.project_id != state.active_project_id {
        return Err("Issue moved".into());
    }
    let repo = state.active_repo_path().ok_or("No repository")?;
    let rows =
        GitService::inspect(&repo, "worktree_inventory", "", "").map_err(|e| e.to_string())?;
    let dir = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|r| {
            r["path"] == p["path"]
                && r["head"] == p["head"]
                && r["detail"].is_object()
                && (!isolated
                    || (r["primary"] == false && r["task"] == id && r["detail"]["changed"] == 0))
        })
        .and_then(|r| r["path"].as_str())
        .ok_or("Refresh the checkout. Proposals require a clean isolated issue branch.")?;
    Ok(PathBuf::from(dir))
}
pub fn apply(state: &BackendState, id: &str, job: &Value, p: &Value) -> Result<Value, String> {
    let edit = &job["edit"];
    if !edit.is_object()
        || p["edit"] != *edit
        || p["path"] != job["path"]
        || p["head"] != job["head"]
        || job["applied"] == true
    {
        return Err("No matching pending edit".into());
    }
    let dir = checkout(state, id, p, true)?;
    write(&dir, edit)?;
    Ok(json!(true))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refuses_directory_link_escape() {
        let outer = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let dir = outer.join("task");
        fs::create_dir_all(&dir).unwrap();
        fs::write(outer.join("private.ts"), "outside").unwrap();
        let link = dir.join("alias");
        #[cfg(windows)]
        {
            let status = std::process::Command::new("powershell.exe")
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    "New-Item -Type Junction -Path $env:NX_LINK -Target $env:NX_OUTER | Out-Null",
                ])
                .env("NX_LINK", &link)
                .env("NX_OUTER", &outer)
                .status()
                .unwrap();
            assert!(status.success() && link.exists());
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(&outer, &link).unwrap();
        assert!(read(&dir, "alias/private.ts").is_err());
        #[cfg(windows)]
        fs::remove_dir(link).unwrap();
        #[cfg(unix)]
        fs::remove_file(link).unwrap();
        fs::remove_dir_all(outer).unwrap();
    }
    #[test]
    fn one_file_only_and_reject_drift() {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("a.ts"), "old").unwrap();
        fs::write(dir.join("b.ts"), "other").unwrap();
        for bad in ["../b.ts", "a.ts:stream", ".git/config", "/a.ts", "..\\a.ts"] {
            assert!(safe_file(&dir, bad).is_err())
        }
        let edit = propose(
            "a.ts",
            "old",
            r#"{"file":"b.ts","before":"old","after":"new"}"#,
        )
        .unwrap();
        write(&dir, &edit).unwrap();
        assert_eq!(read(&dir, "a.ts").unwrap(), "new");
        assert_eq!(read(&dir, "b.ts").unwrap(), "other");
        assert!(write(&dir, &edit).is_err());
        assert!(propose("a.ts", "aa", r#"{"before":"a","after":"b"}"#).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
