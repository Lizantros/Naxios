use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::redact_sensitive;

/// 11.2 (NX-106): Multilingual (EN/FR/DE) natural-language sprint & assignment parser.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum NlIntent {
    PlanNextWeekSprint {
        topic: String,
    },
    AssignBugs {
        count: usize,
        agent: String,
        requires_selection: bool,
    },
    Unknown,
}

pub fn parse_nl_command(input: &str, matching_bug_count: usize) -> NlIntent {
    let lower = input.trim().to_ascii_lowercase();
    let is_sprint = lower.contains("sprint")
        && (lower.contains("next week")
            || lower.contains("semaine prochaine")
            || lower.contains("nächste woche")
            || lower.contains("naechste woche"));
    if is_sprint {
        let topic = if lower.contains("auth") {
            "authentication"
        } else if lower.contains("git") {
            "git"
        } else {
            "general"
        };
        return NlIntent::PlanNextWeekSprint {
            topic: topic.to_string(),
        };
    }

    let is_assign = lower.contains("assign")
        || lower.contains("affecter")
        || lower.contains("attribuer")
        || lower.contains("weise");
    if is_assign && lower.contains("bug") {
        let count = lower
            .split_whitespace()
            .find_map(|tok| tok.parse::<usize>().ok())
            .unwrap_or(1);
        let agent = if lower.contains("codex") {
            "Codex"
        } else if lower.contains("claude") {
            "Claude Code"
        } else if lower.contains("gemini") {
            "Gemini CLI"
        } else {
            "Unassigned"
        };
        return NlIntent::AssignBugs {
            count,
            agent: agent.to_string(),
            requires_selection: matching_bug_count > count,
        };
    }

    NlIntent::Unknown
}

/// 15.3 (NX-125): Extract public API / Tauri endpoints from source files, excluding private routes
/// and redacting any credential-like examples.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ApiEndpointDoc {
    pub name: String,
    pub source_file: String,
    pub line: usize,
    pub signature: String,
}

pub fn extract_public_api_docs(files: &[(&str, &str)]) -> Vec<ApiEndpointDoc> {
    let mut endpoints = Vec::new();
    for &(path, content) in files {
        let lines: Vec<&str> = content.lines().collect();
        for (i, line) in lines.iter().enumerate() {
            let trimmed = line.trim();
            if trimmed == "#[tauri::command]" {
                if let Some(sig_line) = lines.get(i + 1) {
                    let sig = sig_line.trim();
                    if sig.contains("_private") || sig.contains("internal_") {
                        continue;
                    }
                    let name = sig
                        .split("fn ")
                        .nth(1)
                        .and_then(|s| s.split('(').next())
                        .unwrap_or("unknown")
                        .trim();
                    endpoints.push(ApiEndpointDoc {
                        name: name.to_string(),
                        source_file: path.to_string(),
                        line: i + 2,
                        signature: redact_sensitive(sig),
                    });
                }
            }
        }
    }
    endpoints
}

/// 15.5 (NX-127): Generate installation instructions from manifests and detect missing prerequisites.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InstallGuide {
    pub steps: Vec<String>,
    pub missing_prerequisites: Vec<String>,
    pub ready: bool,
}

pub fn generate_install_guide(
    has_cargo_toml: bool,
    has_ui_package_json: bool,
    available_tools: &[&str],
) -> InstallGuide {
    let has = |tool: &str| available_tools.iter().any(|t| t.eq_ignore_ascii_case(tool));
    let mut missing = Vec::new();
    let mut steps = Vec::new();
    if has_cargo_toml {
        if !has("cargo") {
            missing.push("cargo (Rust toolchain)".into());
        }
        steps.push("cargo test --workspace".into());
    }
    if has_ui_package_json {
        if !has("node") {
            missing.push("node (Node.js runtime)".into());
        }
        if !has("npm") {
            missing.push("npm (Node package manager)".into());
        }
        steps.push("npm --prefix ui ci".into());
        steps.push("npm --prefix ui run build".into());
    }
    if has_cargo_toml {
        steps.push("cargo build -p naxios-desktop -p naxios-mcp".into());
    }
    InstallGuide {
        steps,
        ready: missing.is_empty(),
        missing_prerequisites: missing,
    }
}

/// 18.4 (NX-142): Per-revision call graph explorer with cycle termination & dynamic-call flags.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CallGraphResult {
    pub edges: Vec<(String, String)>,
    pub cycle_detected: bool,
    pub unresolved_dynamic_callers: Vec<String>,
}

pub fn explore_call_graph(functions: &[(&str, &str)], root: &str) -> CallGraphResult {
    let names: BTreeSet<&str> = functions.iter().map(|(n, _)| *n).collect();
    let mut adj: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut dynamic_callers = BTreeSet::new();

    for &(name, body) in functions {
        if body.contains("eval(") || body.contains("getattr(") || body.contains("call_dynamic(") {
            dynamic_callers.insert(name.to_string());
        }
        let mut callees = Vec::new();
        for &candidate in &names {
            if candidate != name && body.contains(&format!("{candidate}(")) {
                callees.push(candidate);
            }
        }
        adj.insert(name, callees);
    }

    let mut visited = BTreeSet::new();
    let mut stack = BTreeSet::new();
    let mut edges = Vec::new();
    let mut cycle_detected = false;

    fn dfs<'a>(
        node: &'a str,
        adj: &BTreeMap<&'a str, Vec<&'a str>>,
        visited: &mut BTreeSet<&'a str>,
        stack: &mut BTreeSet<&'a str>,
        edges: &mut Vec<(String, String)>,
        cycle: &mut bool,
    ) {
        visited.insert(node);
        stack.insert(node);
        if let Some(children) = adj.get(node) {
            for &child in children {
                edges.push((node.to_string(), child.to_string()));
                if stack.contains(child) {
                    *cycle = true;
                } else if !visited.contains(child) {
                    dfs(child, adj, visited, stack, edges, cycle);
                }
            }
        }
        stack.remove(node);
    }

    if names.contains(root) {
        dfs(root, &adj, &mut visited, &mut stack, &mut edges, &mut cycle_detected);
    }

    CallGraphResult {
        edges,
        cycle_detected,
        unresolved_dynamic_callers: dynamic_callers.into_iter().collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lot6_11_2_multilingual_nl_sprint_and_selection_guard() {
        assert_eq!(
            parse_nl_command("Plan next week's auth sprint", 0),
            NlIntent::PlanNextWeekSprint { topic: "authentication".into() }
        );
        assert_eq!(
            parse_nl_command("Planifier le sprint auth de la semaine prochaine", 0),
            NlIntent::PlanNextWeekSprint { topic: "authentication".into() }
        );
        assert_eq!(
            parse_nl_command("Plane den auth sprint nächste Woche", 0),
            NlIntent::PlanNextWeekSprint { topic: "authentication".into() }
        );
        // 3 bugs requested among 5 matching -> requires_selection = true
        assert_eq!(
            parse_nl_command("Affecter 3 bugs à Codex", 5),
            NlIntent::AssignBugs {
                count: 3,
                agent: "Codex".into(),
                requires_selection: true,
            }
        );
    }

    #[test]
    fn lot6_15_3_and_15_5_api_docs_and_install_guide() {
        let src = "#[tauri::command]\nfn list_items(token: &str) {}\n#[tauri::command]\nfn internal_debug() {}";
        let docs = extract_public_api_docs(&[("main.rs", src)]);
        assert_eq!(docs.len(), 1);
        assert_eq!(docs[0].name, "list_items");
        assert_eq!(docs[0].line, 2);

        let missing_node = generate_install_guide(true, true, &["cargo"]);
        assert!(!missing_node.ready);
        assert!(missing_node.missing_prerequisites.iter().any(|m| m.contains("node")));
        let ready = generate_install_guide(true, true, &["cargo", "node", "npm"]);
        assert!(ready.ready);
    }

    #[test]
    fn lot6_18_4_call_graph_terminates_on_cycles_and_flags_dynamic_calls() {
        let rev1 = vec![
            ("alpha", "beta(); call_dynamic();"),
            ("beta", "alpha();"),
        ];
        let g1 = explore_call_graph(&rev1, "alpha");
        assert!(g1.cycle_detected);
        assert_eq!(g1.unresolved_dynamic_callers, vec!["alpha"]);
        assert_eq!(g1.edges.len(), 2);

        // Adding caller C in rev2 changes only rev2's graph
        let rev2 = vec![
            ("alpha", "beta(); call_dynamic();"),
            ("beta", "alpha();"),
            ("gamma", "alpha();"),
        ];
        let g2 = explore_call_graph(&rev2, "gamma");
        assert!(g2.edges.iter().any(|(a, b)| a == "gamma" && b == "alpha"));
    }
}
