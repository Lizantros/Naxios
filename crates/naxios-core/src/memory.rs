use serde::{Deserialize, Serialize};

/// X16: Project memory and architectural decision records with superseding links
/// and strict per-project isolation.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DecisionRecord {
    pub id: String,
    pub project_id: String,
    pub topic: String,
    pub summary: String,
    pub decided_at: String, // ISO-8601 YYYY-MM-DD
    pub code_revision: String,
    pub supersedes_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DecisionQueryResult {
    pub latest: Option<DecisionRecord>,
    pub superseded: Vec<DecisionRecord>,
}

pub fn query_project_decisions(
    records: &[DecisionRecord],
    project_id: &str,
    topic: &str,
) -> DecisionQueryResult {
    let topic_low = topic.trim().to_ascii_lowercase();
    let mut matching: Vec<DecisionRecord> = records
        .iter()
        .filter(|r| {
            r.project_id == project_id
                && (r.topic.to_ascii_lowercase().contains(&topic_low)
                    || r.summary.to_ascii_lowercase().contains(&topic_low))
        })
        .cloned()
        .collect();
    // Sort newest first by ISO date, breaking ties by id
    matching.sort_by(|a, b| b.decided_at.cmp(&a.decided_at).then_with(|| b.id.cmp(&a.id)));
    if matching.is_empty() {
        return DecisionQueryResult {
            latest: None,
            superseded: vec![],
        };
    }
    let latest = matching.remove(0);
    DecisionQueryResult {
        latest: Some(latest),
        superseded: matching,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lot7_x16_superseding_decisions_and_project_isolation() {
        let records = vec![
            DecisionRecord {
                id: "adr-1".into(),
                project_id: "proj-a".into(),
                topic: "ui-framework".into(),
                summary: "Use Iced for desktop".into(),
                decided_at: "2026-01-10".into(),
                code_revision: "sha-old".into(),
                supersedes_id: None,
            },
            DecisionRecord {
                id: "adr-2".into(),
                project_id: "proj-a".into(),
                topic: "ui-framework".into(),
                summary: "Use Tauri + React for desktop".into(),
                decided_at: "2026-06-15".into(),
                code_revision: "sha-new".into(),
                supersedes_id: Some("adr-1".into()),
            },
            DecisionRecord {
                id: "adr-b1".into(),
                project_id: "proj-b".into(),
                topic: "ui-framework".into(),
                summary: "Project B secret decision".into(),
                decided_at: "2026-12-01".into(),
                code_revision: "sha-b".into(),
                supersedes_id: None,
            },
        ];

        let res = query_project_decisions(&records, "proj-a", "ui-framework");
        assert_eq!(res.latest.as_ref().unwrap().id, "adr-2");
        assert_eq!(res.latest.as_ref().unwrap().supersedes_id.as_deref(), Some("adr-1"));
        assert_eq!(res.superseded.len(), 1);
        assert_eq!(res.superseded[0].id, "adr-1");
        // Project B's decision never leaks into Project A
        assert!(!res.superseded.iter().any(|r| r.project_id == "proj-b"));

        // Unknown topic returns None (never invents rationale)
        let unknown = query_project_decisions(&records, "proj-a", "quantum-compiler");
        assert!(unknown.latest.is_none());
    }
}
