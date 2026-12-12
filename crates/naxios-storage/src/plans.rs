use super::*;
impl Storage {
    pub fn apply_plan(
        &self,
        project: &str,
        items: &[Issue],
        agent: Option<&str>,
        sprint: Option<(&str, &str)>,
    ) -> CoreResult<()> {
        let invalid = |s: &str| CoreError::InvalidInput(s.to_owned());
        if items.is_empty() || agent.is_some() == sprint.is_some() {
            return Err(invalid("Choose one operation and at least one issue"));
        }
        let db = |e: rusqlite::Error| CoreError::Storage(e.to_string());
        let tx = self.conn.unchecked_transaction().map_err(db)?;
        let mut seen = std::collections::HashSet::new();
        let id = uuid::Uuid::new_v4().to_string();
        if let Some((name, range)) = sprint {
            if name.trim().is_empty()
                || range.trim().is_empty()
                || self
                    .list_sprints(project)?
                    .iter()
                    .any(|s| s.name == name && s.date_range == range)
            {
                return Err(invalid("Missing or duplicate sprint"));
            }
            self.upsert_sprint(&Sprint {
                id: id.clone(),
                project_id: project.into(),
                name: name.into(),
                date_range: range.into(),
                goal: name.into(),
                active: false,
            })?;
        }
        for item in items {
            if item.project_id != project
                || !seen.insert(&item.id)
                || item.status == IssueStatus::Done
                || self.get_issue(&item.id)? != *item
            {
                return Err(invalid(
                    "Issue changed or duplicated. Refresh the selection.",
                ));
            }
            let mut next = item.clone();
            let label = if let Some(person) = agent {
                next.agent = if person == "Me" {
                    None
                } else {
                    Some(person.to_owned())
                };
                next.assignee = person.to_owned();
                person
            } else {
                next.sprint_id = Some(id.clone());
                sprint.unwrap().0
            };
            self.upsert_issue(&next)?;
            self.record_activity(
                project,
                ActivityKind::Planning,
                format!("Assigned {} to {label}", item.id),
                "Desktop",
            )?;
        }
        tx.commit().map_err(db)
    }
}
#[test]
fn reviewed_plans_roll_back_stale_selections() {
    let s = Storage::open(Path::new(":memory:")).unwrap();
    let mut i = s.get_issue("PF-024").unwrap();
    i.status = IssueStatus::Todo;
    s.upsert_issue(&i).unwrap();
    let p = &i.project_id;
    let count = s.list_sprints(p).unwrap().len();
    assert!(s
        .apply_plan(
            p,
            &[i.clone(), i.clone()],
            None,
            Some(("Login", "Next week"))
        )
        .is_err());
    assert_eq!(s.list_sprints(p).unwrap().len(), count);
    assert_eq!(s.get_issue(&i.id).unwrap(), i);
    s.apply_plan(p, &[i.clone()], Some("Codex"), None).unwrap();
    assert!(s
        .apply_plan(p, &[i.clone()], None, Some(("Login", "Next week")))
        .is_err());
    let updated = s.get_issue(&i.id).unwrap();
    assert_eq!(updated.agent.as_deref(), Some("Codex"));
    s.apply_plan(p, &[updated], None, Some(("Login", "Next week")))
        .unwrap();
    assert_eq!(s.list_sprints(p).unwrap().len(), count + 1);
}
