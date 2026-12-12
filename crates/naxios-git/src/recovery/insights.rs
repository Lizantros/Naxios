use super::*;
impl GitService {
    pub fn check_revision(path: &Path) -> String {
        let Ok(sha) = resolve(path, "HEAD") else {
            return "unknown".into();
        };
        let state = match git(path, &["status", "--porcelain"]) {
            Ok(s) if s.is_empty() => "",
            Ok(_) => " + local edits",
            Err(_) => " + unknown working state",
        };
        format!("{sha}{state}")
    }
    pub(super) fn since_tag(path: &Path, tag: &str) -> CoreResult<Value> {
        let start = resolve(path, &format!("refs/tags/{tag}"))
            .map_err(|_| invalid("Tag not found in this repository"))?;
        let end = resolve(path, "HEAD")?;
        if git(path, &["merge-base", &start, &end])? != start {
            return Err(invalid("This tag is outside the current history"));
        }
        let log = git(
            path,
            &[
                "log",
                "-201",
                "--format=%H%x09%P%x09%s",
                &format!("{start}..{end}"),
                "--",
            ],
        )?;
        let changes:Vec<_>=log.lines().take(200).map(|l|{
 let mut f=l.splitn(3,'\t');
 json!({"sha":f.next(),"parent":f.next().unwrap_or("").split_whitespace().next(),"subject":f.next().unwrap_or("")})
 }).collect();
        Ok(json!({"start":start,"end":end,"changes":changes,"more":log.lines().count()>200}))
    }
    pub(super) fn health(path: &Path) -> CoreResult<Value> {
        let head = resolve(path, "HEAD")?;
        let branches: Vec<_> = git(
            path,
            &[
                "for-each-ref",
                "--format=%(refname:strip=2)%09%(committerdate:unix)%09%(objectname)",
                "refs/heads",
            ],
        )?
        .lines()
        .filter_map(|line| {
            let mut f = line.split('\t');
            Some(json!({"name":f.next()?,"time":f.next()?.parse::<u64>().ok()?,"sha":f.next()?}))
        })
        .collect();
        let mut cmd = Command::new("git");
        no_window(&mut cmd);
        let output = cmd
            .current_dir(path)
            .args([
                "grep",
                "--no-color",
                "-n",
                "-z",
                "-I",
                "-o",
                "-E",
                r"\b(TODO|FIXME)\b",
                &head,
                "--",
                "*.ts",
                "*.tsx",
                "*.js",
                "*.mjs",
                "*.rs",
                "*.py",
                "*.go",
                "*.java",
                "*.vue",
                "*.cs",
                "*.cpp",
                ":(glob,exclude)**/dist/**",
                ":(glob,exclude)**/node_modules/**",
                ":(glob,exclude)**/vendor/**",
                ":(glob,exclude)**/target/**",
                ":(glob,exclude)**/build/**",
                ":(glob,exclude)**/out/**",
                ":(glob,exclude)**/generated/**",
                ":(glob,exclude)**/coverage/**",
                ":(glob,exclude)**/.next/**",
                ":(glob,exclude)**/*.min.*",
                ":(glob,exclude)**/*.generated.*",
            ])
            .output();
        let markers = output
            .ok()
            .filter(|o| matches!(o.status.code(), Some(0 | 1)))
            .map(|o| {
                let data = String::from_utf8_lossy(&o.stdout);
                let mut rows = Vec::new();
                let mut rest = data.as_ref();
                while let Some((name, tail)) = rest.split_once('\0') {
                    let Some((line, tail)) = tail.split_once('\0') else {
                        break;
                    };
                    let Some((kind, next)) = tail.split_once('\n') else {
                        break;
                    };
                    rest = next;
                    rows.push(
                        json!({"file":name.split_once(':').map(|(_,s)|s),"line":line,"kind":kind}),
                    );
                    if rows.len() > 500 {
                        break;
                    }
                }
                rows
            });
        let maintenance = maintenance::scan(path, &head).ok();
        Ok(json!({"head":head,"branches":branches,"markers":markers,"maintenance":maintenance}))
    }
    pub(super) fn source_lines(path: &Path, rev: &str, file: &str) -> CoreResult<Value> {
        oid(rev)?;
        if resolve(path, "HEAD")? != rev {
            return Err(invalid("HEAD changed. Scan again."));
        }
        let spec = format!("{rev}:{file}");
        if git(path, &["cat-file", "-s", &spec])?
            .parse::<usize>()
            .unwrap_or(usize::MAX)
            > 512000
        {
            return Err(invalid("File too large for inline preview"));
        }
        Ok(Value::String(git(path, &["cat-file", "blob", &spec])?))
    }
}
