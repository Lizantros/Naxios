use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};

use crate::{CoreError, CoreResult, Issue};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScheduleTask {
    pub id: String,
    /// `None` represents an unknown duration; the scheduler must never fabricate a guaranteed date.
    pub duration_days: Option<u32>,
    pub depends_on: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScheduledItem {
    pub id: String,
    pub earliest_start_day: Option<u32>,
    pub earliest_finish_day: Option<u32>,
    pub uncertain: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScheduleReport {
    pub items: Vec<ScheduledItem>,
    pub critical_path_days: Option<u32>,
    pub guaranteed: bool,
    pub uncertain_task_ids: Vec<String>,
}

/// Compute topological order, detect dependency cycles, and derive the minimum critical-path duration.
/// Any task with `duration_days == None` (or depending on one) is marked uncertain and forbids a guaranteed date.
pub fn compute_schedule(tasks: &[ScheduleTask]) -> CoreResult<ScheduleReport> {
    let mut by_id: BTreeMap<&str, &ScheduleTask> = BTreeMap::new();
    for t in tasks {
        if by_id.insert(t.id.as_str(), t).is_some() {
            return Err(CoreError::InvalidInput(format!("Duplicate task id: {}", t.id)));
        }
    }

    let mut indegree: BTreeMap<&str, usize> = BTreeMap::new();
    let mut dependents: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for t in tasks {
        indegree.entry(t.id.as_str()).or_insert(0);
        for dep in &t.depends_on {
            if !by_id.contains_key(dep.as_str()) {
                return Err(CoreError::InvalidInput(format!(
                    "Task {} depends on unknown task {}",
                    t.id, dep
                )));
            }
            if dep == &t.id {
                return Err(CoreError::InvalidInput(format!(
                    "Dependency cycle detected: {} -> {}",
                    t.id, t.id
                )));
            }
            *indegree.entry(t.id.as_str()).or_insert(0) += 1;
            dependents.entry(dep.as_str()).or_default().push(t.id.as_str());
        }
    }

    let mut queue: VecDeque<&str> = indegree
        .iter()
        .filter_map(|(k, &deg)| (deg == 0).then_some(*k))
        .collect();
    let mut order: Vec<&str> = Vec::with_capacity(tasks.len());
    while let Some(node) = queue.pop_front() {
        order.push(node);
        if let Some(children) = dependents.get(node) {
            for &child in children {
                let deg = indegree.get_mut(child).unwrap();
                *deg -= 1;
                if *deg == 0 {
                    queue.push_back(child);
                }
            }
        }
    }

    if order.len() != tasks.len() {
        let cycle_nodes: Vec<&str> = indegree
            .into_iter()
            .filter_map(|(k, deg)| (deg > 0).then_some(k))
            .collect();
        return Err(CoreError::InvalidInput(format!(
            "Dependency cycle detected involving: {}",
            cycle_nodes.join(" <-> ")
        )));
    }

    let mut finish: BTreeMap<&str, Option<u32>> = BTreeMap::new();
    let mut items = Vec::with_capacity(tasks.len());
    let mut uncertain_ids = BTreeSet::new();

    for &id in &order {
        let task = by_id[id];
        let mut dep_uncertain = false;
        let mut max_dep_finish = 0u32;
        for dep in &task.depends_on {
            match finish[dep.as_str()] {
                Some(d) => max_dep_finish = max_dep_finish.max(d),
                None => dep_uncertain = true,
            }
        }
        let (es, ef, uncertain) = match (dep_uncertain, task.duration_days) {
            (false, Some(dur)) => (
                Some(max_dep_finish),
                Some(max_dep_finish.saturating_add(dur)),
                false,
            ),
            _ => {
                uncertain_ids.insert(id.to_string());
                (None, None, true)
            }
        };
        finish.insert(id, ef);
        items.push(ScheduledItem {
            id: id.to_string(),
            earliest_start_day: es,
            earliest_finish_day: ef,
            uncertain,
        });
    }

    let guaranteed = uncertain_ids.is_empty();
    let critical_path_days = if guaranteed {
        Some(finish.values().filter_map(|v| *v).max().unwrap_or(0))
    } else {
        None
    };

    Ok(ScheduleReport {
        items,
        critical_path_days,
        guaranteed,
        uncertain_task_ids: uncertain_ids.into_iter().collect(),
    })
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SprintCapacityReport {
    pub capacity_hours: u32,
    pub committed_hours: u32,
    pub excess_hours: u32,
    pub remaining_capacity_hours: u32,
    pub unknown_estimate_issue_ids: Vec<String>,
}

impl SprintCapacityReport {
    /// Compute sprint capacity vs committed open hours, keeping `estimate_hours == 0` distinct as unknown
    /// and excluding already-completed (`Done`) issues from remaining commitment.
    pub fn compute(capacity_hours: u32, issues: &[Issue]) -> Self {
        let mut committed = 0u32;
        let mut unknown = Vec::new();
        for issue in issues {
            if issue.status == crate::IssueStatus::Done {
                continue;
            }
            if issue.estimate_hours == 0 {
                unknown.push(issue.id.clone());
            } else {
                committed = committed.saturating_add(issue.estimate_hours);
            }
        }
        let excess_hours = committed.saturating_sub(capacity_hours);
        let remaining_capacity_hours = capacity_hours.saturating_sub(committed);
        Self {
            capacity_hours,
            committed_hours: committed,
            excess_hours,
            remaining_capacity_hours,
            unknown_estimate_issue_ids: unknown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Difficulty, IssueStatus, Priority};

    #[test]
    fn x13_critical_path_cycle_rejection_and_unknown_duration() {
        // A (2d) -> B (3d), C (4d) in parallel => minimum 5 days
        let tasks = vec![
            ScheduleTask { id: "A".into(), duration_days: Some(2), depends_on: vec![] },
            ScheduleTask { id: "B".into(), duration_days: Some(3), depends_on: vec!["A".into()] },
            ScheduleTask { id: "C".into(), duration_days: Some(4), depends_on: vec![] },
        ];
        let report = compute_schedule(&tasks).unwrap();
        assert!(report.guaranteed);
        assert_eq!(report.critical_path_days, Some(5));

        // Adding A -> B when B -> A exists must reject the cycle with explanation
        let cyclic = vec![
            ScheduleTask { id: "A".into(), duration_days: Some(2), depends_on: vec!["B".into()] },
            ScheduleTask { id: "B".into(), duration_days: Some(3), depends_on: vec!["A".into()] },
        ];
        let err = compute_schedule(&cyclic).unwrap_err().to_string();
        assert!(err.contains("cycle"), "Expected cycle error, got: {err}");

        // Unknown duration forbids a guaranteed date
        let unknown = vec![
            ScheduleTask { id: "A".into(), duration_days: None, depends_on: vec![] },
            ScheduleTask { id: "B".into(), duration_days: Some(3), depends_on: vec!["A".into()] },
        ];
        let urep = compute_schedule(&unknown).unwrap();
        assert!(!urep.guaranteed);
        assert_eq!(urep.critical_path_days, None);
        assert_eq!(urep.uncertain_task_ids, vec!["A", "B"]);
    }

    #[test]
    fn x12_sprint_capacity_excess_and_unknown_estimates() {
        let mk = |id: &str, hrs: u32| Issue {
            id: id.into(),
            project_id: "proj-1".into(),
            sprint_id: Some("sp-1".into()),
            title: id.into(),
            description: "".into(),
            status: IssueStatus::Todo,
            priority: Priority::Medium,
            difficulty: Difficulty::Medium,
            estimate_hours: hrs,
            assignee: "You".into(),
            epic: None,
            branch: None,
            agent: None,
            labels: vec![],
            criteria: vec![],
            github_issue_number: None,
            github_url: None,
        };
        let issues = vec![mk("I-1", 16), mk("I-2", 20), mk("I-3", 0)];
        let cap = SprintCapacityReport::compute(30, &issues);
        assert_eq!(cap.committed_hours, 36);
        assert_eq!(cap.excess_hours, 6);
        assert_eq!(cap.remaining_capacity_hours, 0);
        assert_eq!(cap.unknown_estimate_issue_ids, vec!["I-3"]);
    }
}
