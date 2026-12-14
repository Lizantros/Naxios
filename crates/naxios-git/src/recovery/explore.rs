use super::*;

pub(super) fn revision(p: &Path, id: &str) -> CoreResult<String> {
    if id == "HEAD" || id.starts_with("refs/") {
        return resolve(p, id);
    }
    oid(id)?;
    let commit = git(p, &["rev-parse", "--verify", &format!("{id}^{{commit}}")])?;
    if git(
        p,
        &[
            "for-each-ref",
            "--count=1",
            "--contains",
            &commit,
            "--format=%(refname)",
            "refs/heads",
            "refs/tags",
            "refs/remotes",
        ],
    )?
    .is_empty()
        && resolve(p, "HEAD")? != commit
    {
        return Err(invalid("Select a reachable commit"));
    }
    Ok(commit)
}

fn file(p: &Path, rev: &str, name: &str) -> CoreResult<Value> {
    if name.is_empty()
        || name.contains('\0')
        || name.split('/').any(|x| matches!(x, "" | "." | ".."))
    {
        return Err(invalid("Select a repository file"));
    }
    let row = git(
        p,
        &["--literal-pathspecs", "ls-tree", "-z", rev, "--", name],
    )?;
    let Some((info, path)) = row.split_once('\t') else {
        return Err(invalid("File absent from this revision"));
    };
    let parts: Vec<_> = info.split_whitespace().collect();
    if parts.len() != 3 || parts[1] != "blob" || path.strip_suffix('\0') != Some(name) {
        return Err(invalid("Expected one tracked blob"));
    }
    let id = oid(parts[2])?;
    let size = git(p, &["cat-file", "-s", id])?
        .parse::<usize>()
        .map_err(|_| invalid("Unknown file size"))?;
    let mut result = json!({"path":name,"revision":rev,"oid":id,"bytes":size,"mode":parts[0]});
    if size > 524288 {
        result["notice"] = json!("Preview limited to 512 KiB");
        return Ok(result);
    }
    let mut cmd = Command::new("git");
    no_window(&mut cmd);
    let out = cmd
        .current_dir(p)
        .args(["cat-file", "blob", id])
        .output()
        .map_err(|e| invalid(&e.to_string()))?;
    if !out.status.success() || out.stdout.len() != size {
        return Err(invalid("Could not read blob"));
    }
    match String::from_utf8(out.stdout) {
        Ok(s) if !s.contains('\0') => result["text"] = json!(s),
        _ => result["notice"] = json!("Binary or non-UTF-8"),
    }
    Ok(result)
}

pub(super) fn browse(p: &Path, action: &str, a: &str, b: &str) -> CoreResult<Value> {
    let rev = revision(p, a)?;
    match action {
        "revision_tree" => {
            let raw = git(p, &["ls-tree", "-rz", "--name-only", &rev])?;
            let mut files = raw.split_terminator('\0').filter(|x| x.contains(b));
            let rows: Vec<_> = files.by_ref().take(500).collect();
            Ok(json!({"revision":rev,"files":rows,"more":files.next().is_some()}))
        }
        "revision_file" => file(p, &rev, b),
        "revision_compare" => {
            let spec: Value =
                serde_json::from_str(b).map_err(|_| invalid("Expected comparison options"))?;
            let other = revision(
                p,
                spec["revision"]
                    .as_str()
                    .ok_or(invalid("Missing revision"))?,
            )?;
            let before = file(p, &rev, spec["before"].as_str().unwrap_or(""))?;
            let after = file(p, &other, spec["after"].as_str().unwrap_or(""))?;
            let patch = if before["text"].is_string() && after["text"].is_string() {
                Some(GitService::run_git(
                    p,
                    &[
                        "diff",
                        "--no-color",
                        "--no-ext-diff",
                        "--no-textconv",
                        before["oid"].as_str().unwrap(),
                        after["oid"].as_str().unwrap(),
                        "--",
                    ],
                )?)
            } else {
                None
            };
            Ok(json!({"before":before,"after":after,"patch":patch}))
        }
        "symbol_history" => {
            let spec: Value =
                serde_json::from_str(b).map_err(|_| invalid("Expected symbol options"))?;
            let name = spec["path"].as_str().unwrap_or("");
            let symbol = spec["symbol"].as_str().unwrap_or("");
            if symbol.is_empty()
                || symbol.len() > 100
                || !symbol
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'_')
                || name.contains(['\n', '\r', ':'])
            {
                return Err(invalid("Select a simple function name and path"));
            }
            let blob = file(p, &rev, name)?;
            let src = blob["text"]
                .as_str()
                .ok_or(invalid("Select a readable source file"))?;
            let mut hits = src.lines().enumerate().filter(|(_, line)| {
                let Some((head, _)) = line.split_once('(') else {
                    return false;
                };
                let mut tokens = head.split_whitespace().rev();
                tokens.next() == Some(symbol)
                    && matches!(tokens.next(), Some("fn" | "function" | "def"))
            });
            let (start, line) = hits
                .next()
                .ok_or(invalid("No matching fn, def or function declaration"))?;
            if hits.next().is_some() {
                return Err(invalid(
                    "Multiple declarations. Choose an unambiguous symbol",
                ));
            }
            let indent = line.len() - line.trim_start().len();
            let length = src
                .lines()
                .skip(start + 1)
                .take_while(|l| {
                    l.trim().is_empty()
                        || l.len() - l.trim_start().len() > indent
                        || matches!(l.trim(), "}" | "};")
                })
                .count()
                + 1;
            let range = format!("-L{},{}:{}", start + 1, start + length, name);
            let log = git(
                p,
                &[
                    "log",
                    "--no-color",
                    "--no-ext-diff",
                    "--no-textconv",
                    "-50",
                    "--format=%H %aI %an %s",
                    &range,
                    &rev,
                ],
            )?;
            if log.len() > 1_000_000 {
                return Err(invalid("History exceeds preview limit"));
            }
            Ok(json!({"revision":rev,"start":start+1,"end":start+length,"log":log}))
        }
        _ => Err(invalid("Unknown revision action")),
    }
}

fn bump(tag: &str, level: u8) -> Option<String> {
    let prefix = if tag.starts_with('v') { "v" } else { "" };
    let mut parts = tag.strip_prefix(prefix)?.split('.').map(|s| {
        if s.is_empty()
            || s.len() > 1 && s.starts_with('0')
            || !s.bytes().all(|c| c.is_ascii_digit())
        {
            None
        } else {
            s.parse::<u64>().ok()
        }
    });
    let mut v = [parts.next()??, parts.next()??, parts.next()??];
    if parts.next().is_some() || !(1..=3).contains(&level) {
        return None;
    }
    let i = 3 - level as usize;
    v[i] = v[i].checked_add(1)?;
    v[i + 1..].fill(0);
    Some(format!("{prefix}{}.{}.{}", v[0], v[1], v[2]))
}

pub(super) fn release(p: &Path, tag: &str, end: &str) -> CoreResult<Value> {
    let end = revision(p, if end.is_empty() { "HEAD" } else { end })?;
    let start = resolve(p, &format!("refs/tags/{tag}"))
        .map_err(|_| invalid("Select an existing base tag or choose the version manually"))?;
    if git(p, &["merge-base", &start, &end])? != start {
        return Err(invalid("Tag outside this history"));
    }
    let range = format!("{start}..{end}");
    let raw = git(
        p,
        &[
            "log",
            "--no-merges",
            "--reverse",
            "-501",
            "--format=%H%x00%s%x00%b%x00",
            &range,
            "--",
        ],
    )?;
    let mut changes = vec![];
    let mut highest = 0;
    let mut uncertain = false;
    let mut entries = raw.split('\0');
    while let (Some(sha), Some(subject), Some(body)) =
        (entries.next(), entries.next(), entries.next())
    {
        if changes.len() == 500 {
            return Err(invalid("Over 500 changes. Select a narrower range"));
        }
        let kind = subject.split_once(':').map(|x| x.0).unwrap_or("");
        let (level, reason) = if kind.ends_with('!')
            || body
                .lines()
                .any(|l| l.starts_with("BREAKING CHANGE:") || l.starts_with("BREAKING-CHANGE:"))
        {
            (3, "Breaking change")
        } else {
            match kind.split('(').next().unwrap_or("") {
                "feat" => (2, "Feature"),
                "fix" | "perf" => (1, "Fix or performance"),
                "test" | "docs" | "build" | "chore" | "ci" | "style" | "refactor" => {
                    (0, "Maintenance")
                }
                _ => {
                    uncertain = true;
                    (0, "Review manually")
                }
            }
        };
        highest = highest.max(level);
        changes.push(json!({"sha":sha.trim(),"subject":subject,"reason":reason}));
    }
    let mut next = bump(tag, highest).filter(|_| !uncertain);
    if let Some(ref version) = next {
        if !git(p, &["tag", "--list", version])?.is_empty() {
            next = None
        }
    }
    Ok(json!({"start":start,"end":end,"changes":changes,"suggested":next}))
}
