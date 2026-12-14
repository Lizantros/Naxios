use super::*;
use std::collections::{BTreeMap, HashMap};

fn eligible(name: &str) -> bool {
    !name.split('/').any(|p| {
        matches!(
            p,
            "vendor"
                | "node_modules"
                | "dist"
                | "build"
                | "coverage"
                | "target"
                | "generated"
                | ".next"
                | "out"
        )
    }) && !name.contains(".generated.")
        && !name.contains(".min.")
        && !name.ends_with(".d.ts")
        && (name.split('/').next_back() == Some("package.json")
            || matches!(
                name.rsplit('.').next(),
                Some("js" | "mjs" | "jsx" | "ts" | "tsx" | "vue" | "cjs" | "md")
            ))
}
fn linked(doc: &str, link: &str) -> Option<String> {
    let mut parts: Vec<_> = doc.split('/').collect();
    parts.pop();
    if link.contains(':') || link.starts_with('/') {
        return None;
    }
    for part in link.split('#').next()?.split('/') {
        match part {
            "." | "" => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}
pub(super) fn scan(path: &Path, head: &str) -> CoreResult<Value> {
    let tree = git(path, &["ls-tree", "-rzl", head])?;
    let mut entries = vec![];
    let mut bytes = 0;
    let mut skipped = 0;
    for row in tree.split_terminator('\0') {
        let Some((meta, name)) = row.split_once('\t') else {
            continue;
        };
        if !eligible(name) || !meta.starts_with("100") {
            continue;
        }
        let mut fields = meta.split_whitespace();
        let id = fields.nth(2).ok_or(invalid("Missing blob ID"))?;
        let size = fields
            .next()
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(usize::MAX);
        if size > 512000 || bytes + size > 12_000_000 || entries.len() >= 2000 {
            skipped += 1;
            continue;
        }
        entries.push((name, id, size));
        bytes += size;
    }
    let mut sources = BTreeMap::new();
    for chunk in entries.chunks(40) {
        let input = chunk
            .iter()
            .map(|(_, id, _)| format!("{id}\n"))
            .collect::<String>();
        let batch = GitService::run_git_stdin(path, &["cat-file", "--batch"], input.as_bytes())?;
        let mut tail = batch.as_str();
        for (name, id, size) in chunk {
            let (header, data) = tail.split_once('\n').ok_or(invalid("Missing blob"))?;
            if !header.starts_with(id) {
                return Err(invalid("Unexpected blob order"));
            }
            let body = data
                .get(..*size)
                .ok_or(invalid("Unsupported source encoding"))?;
            if body.contains('\0') || body.contains('\u{fffd}') {
                return Err(invalid("Non-text source"));
            }
            sources.insert(*name, body.to_owned());
            tail = data.get(size + 1..).unwrap_or("");
        }
    }
    let mut counts = HashMap::new();
    let mut functions = vec![];
    let mut packages = vec![];
    let mut docs = vec![];
    let mut links = 0;
    let mut dynamic = false;
    for (&file, text) in &sources {
        if file.ends_with(".md") || file.ends_with("package.json") {
            continue;
        }
        dynamic |= text.contains("import(") || text.contains("require(") || text.contains("eval(");
        for word in text.split(|c: char| !c.is_alphanumeric() && c != '_' && c != '$') {
            if word.len() > 1 {
                *counts.entry(word).or_insert(0usize) += 1;
            }
        }
    }
    for (&file, text) in &sources {
        if file.ends_with("package.json") {
            let manifest: Value =
                serde_json::from_str(text).map_err(|_| invalid("Invalid package manifest"))?;
            let prefix = file.trim_end_matches("package.json");
            for package in manifest["dependencies"]
                .as_object()
                .into_iter()
                .flat_map(|obj| obj.keys())
            {
                let used = sources.iter().any(|(name, body)| {
                    name.starts_with(prefix)
                        && !name.ends_with(".md")
                        && !name.ends_with("package.json")
                        && body.split(['\'', '"', '\x60']).any(|s| {
                            s == package
                                || s.strip_prefix(package)
                                    .is_some_and(|suffix| suffix.starts_with('/'))
                        })
                });
                if !used {
                    let line = text
                        .lines()
                        .position(|line| line.contains(&format!("\"{package}\"")))
                        .unwrap_or(0)
                        + 1;
                    packages.push(
                        json!({"kind":"No literal import","file":file,"line":line,"name":package}),
                    );
                }
            }
        } else if file.ends_with(".md") {
            for (n, line) in text.lines().enumerate() {
                for link in line
                    .split("](")
                    .skip(1)
                    .filter_map(|s| s.split_once(')').map(|p| p.0))
                {
                    let Some(src) = linked(file, link) else {
                        continue;
                    };
                    if !sources.contains_key(src.as_str()) || src.ends_with(".md") {
                        continue;
                    }
                    links += 1;
                    if links > 32 {
                        continue;
                    }
                    let doc_ref = git(
                        path,
                        &[
                            "--literal-pathspecs",
                            "log",
                            "-1",
                            "--format=%H",
                            head,
                            "--",
                            file,
                        ],
                    )?;
                    oid(&doc_ref)?;
                    if !git(
                        path,
                        &[
                            "--literal-pathspecs",
                            "diff",
                            "--name-only",
                            &doc_ref,
                            head,
                            "--",
                            &src,
                        ],
                    )?
                    .is_empty()
                    {
                        docs.push(json!({"kind":"Linked source changed","name":src,"file":file,"line":n+1}));
                    }
                }
            }
        } else {
            for (n, line) in text.lines().enumerate() {
                let line = line.trim_start();
                let Some(rest) = line
                    .strip_prefix("async ")
                    .unwrap_or(line)
                    .strip_prefix("function ")
                else {
                    continue;
                };
                let name = rest.split(['(', '<', ' ']).next().unwrap_or("");
                if counts.get(name) == Some(&1) {
                    functions.push(
                        json!({"kind":"Declaration only","name":name,"file":file,"line":n+1}),
                    );
                }
            }
        }
    }
    Ok(
        json!({"architecture":architecture(&sources),"files":sources.len(),"skipped":skipped,"dynamic":dynamic,"links":links.min(32),"more":links>32,"functions":functions,"packages":packages,"docs":docs}),
    )
}
fn architecture(sources: &BTreeMap<&str, String>) -> Value {
    let nodes: Vec<_> = sources
        .keys()
        .copied()
        .filter(|s| !s.ends_with(".md") && !s.ends_with("package.json"))
        .collect();
    let mut edges = Vec::new();
    let mut graph = vec![Vec::new(); nodes.len()];
    let mut missing = Vec::new();
    let mut truncated = false;
    'files: for (i, &file) in nodes.iter().enumerate() {
        let mut comment = false;
        for (n, line) in sources[file].lines().enumerate() {
            let mut s = line.trim();
            if comment {
                if let Some((_, tail)) = s.split_once("*/") {
                    comment = false;
                    s = tail.trim_start()
                } else {
                    continue;
                }
            }
            if s.starts_with("/*") {
                comment = !s.contains("*/");
                continue;
            }
            let quoted = if s.starts_with("import ") || s.starts_with("export ") {
                s.split_once(" from ")
                    .map(|(_, v)| v)
                    .or_else(|| s.strip_prefix("import "))
            } else if s.starts_with("const ") || s.starts_with("let ") || s.starts_with("var ") {
                s.split_once('=')
                    .and_then(|(_, v)| v.trim().strip_prefix("require("))
            } else {
                None
            };
            let Some(q) = quoted.map(str::trim_start) else {
                continue;
            };
            let Some(mark) = q.chars().next().filter(|c| matches!(c, '\'' | '"')) else {
                continue;
            };
            let Some((id, _)) = q[1..].split_once(mark) else {
                continue;
            };
            if !id.starts_with("./") && !id.starts_with("../") {
                continue;
            }
            if edges.len() + missing.len() >= 4000 {
                truncated = true;
                break 'files;
            }
            let Some(base) = linked(file, id) else {
                continue;
            };
            let mut found = nodes.binary_search(&base.as_str()).ok();
            for ext in ["ts", "tsx", "js", "jsx", "mjs", "cjs", "vue"] {
                if found.is_some() {
                    break;
                }
                found = nodes
                    .binary_search(&format!("{base}.{ext}").as_str())
                    .ok()
                    .or_else(|| {
                        nodes
                            .binary_search(&format!("{base}/index.{ext}").as_str())
                            .ok()
                    });
            }
            if let Some(j) = found {
                graph[i].push(j);
                edges.push((i, j, n + 1));
            } else {
                missing.push(json!({"file":file,"line":n+1}))
            }
        }
    }
    // Cache reachability per destination. A return path marks an edge in a cycle.
    let mut cache = HashMap::new();
    let links: Vec<_> = edges
        .into_iter()
        .map(|(i, j, line)| {
            let seen = cache.entry(j).or_insert_with(|| {
                let mut seen = vec![false; nodes.len()];
                let mut stack = vec![j];
                while let Some(k) = stack.pop() {
                    if !seen[k] {
                        seen[k] = true;
                        stack.extend(graph[k].iter().copied())
                    }
                }
                seen
            });
            json!({"file":nodes[i],"line":line,"target":nodes[j],"cycle":seen[i]})
        })
        .collect();
    json!({"nodes":nodes,"edges":links,"unresolved":missing,"truncated":truncated})
}
#[test]
fn architecture_refreshes_cycles_and_sources() {
    let mut sources = BTreeMap::from([
        (
            "a.ts",
            "// import './fake'\nimport { b } from './lib'".to_string(),
        ),
        ("lib/index.ts", "export {a} from '../a'".into()),
        ("other.js", "const a = require('./a')".into()),
    ]);
    let map = architecture(&sources);
    assert_eq!(map["nodes"].as_array().unwrap().len(), 3);
    assert_eq!(
        map["edges"][0],
        json!({"file":"a.ts","target":"lib/index.ts","line":2,"cycle":true})
    );
    assert_eq!(map["edges"][1]["cycle"], true);
    assert_eq!(map["edges"][2]["cycle"], false);
    sources.remove("lib/index.ts");
    let fresh = architecture(&sources);
    assert_eq!(fresh["nodes"], json!(["a.ts", "other.js"]));
    assert_eq!(fresh["edges"].as_array().unwrap().len(), 1);
    assert_eq!(fresh["unresolved"][0]["line"], 2);
}
