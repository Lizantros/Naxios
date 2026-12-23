//! Sends issues that exist only in Naxios to the project's GitHub repository.
use naxios_core::*;
use naxios_storage::Storage;

/// Publishes the listed issues in order and closes those already done.
/// Issues linked in the meantime are skipped, and the first failure stops the
/// run, so it can be started again without creating duplicates.
pub fn publish(
    storage: &Storage,
    project_id: &str,
    issue_ids: &[String],
    create: impl Fn(&str, &str) -> CoreResult<(u64, String)>,
    close: impl Fn(u64) -> CoreResult<()>,
) -> (usize, CoreResult<()>) {
    let mut published = 0;
    for id in issue_ids {
        let step = || -> CoreResult<bool> {
            let issue = storage.get_issue(id)?;
            if issue.project_id != project_id {
                return Err(CoreError::InvalidInput(format!("{id} is not in this project")));
            }
            if issue.github_issue_number.is_some() {
                return Ok(false);
            }
            let (number, url) = create(&issue.github_title(), &issue.description)?;
            // Re-read: the issue may have been edited during the network call.
            let mut linked = storage.get_issue(id)?;
            linked.github_issue_number = Some(number);
            linked.github_url = Some(url);
            storage.upsert_issue(&linked)?;
            if linked.status == IssueStatus::Done {
                close(number).map_err(|e| {
                    CoreError::Git(format!("{id} was sent as #{number} but not closed: {e}"))
                })?;
            }
            Ok(true)
        };
        match step() {
            Ok(true) => published += 1,
            Ok(false) => {}
            Err(e) => return (published, Err(e)),
        }
    }
    (published, Ok(()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn publishes_unlinked_issues_once_and_resumes_after_a_failure() {
        let storage = Storage::open_in_memory().unwrap();
        let mut ids: Vec<String> = storage
            .list_issues("proj-pf")
            .unwrap()
            .into_iter()
            .take(3)
            .map(|i| i.id)
            .collect();
        ids.sort();
        for (id, status) in ids.iter().zip([IssueStatus::Done, IssueStatus::Todo, IssueStatus::Todo]) {
            let mut issue = storage.get_issue(id).unwrap();
            issue.status = status;
            issue.github_issue_number = None;
            storage.upsert_issue(&issue).unwrap();
        }
        let titles = RefCell::new(Vec::new());
        let closed = RefCell::new(Vec::new());
        let run = |limit: usize| {
            publish(
                &storage,
                "proj-pf",
                &ids,
                |title, _| {
                    if titles.borrow().len() >= limit {
                        return Err(CoreError::Git("offline".into()));
                    }
                    titles.borrow_mut().push(title.to_string());
                    let n = titles.borrow().len() as u64;
                    Ok((n, format!("https://github.com/example/example/issues/{n}")))
                },
                |n| {
                    closed.borrow_mut().push(n);
                    Ok(())
                },
            )
        };
        let (sent, result) = run(2);
        assert_eq!(sent, 2);
        assert!(result.unwrap_err().to_string().contains("offline"));
        let (sent, result) = run(10);
        assert_eq!(sent, 1);
        assert!(result.is_ok());
        assert_eq!(run(10).0, 0);

        assert_eq!(titles.borrow().len(), 3);
        assert!(titles.borrow()[0].starts_with(&format!("[{}] ", ids[0])));
        assert_eq!(*closed.borrow(), [1]);
        assert_eq!(storage.get_issue(&ids[2]).unwrap().github_issue_number, Some(3));
        assert!(publish(&storage, "other", &ids, |_, _| unreachable!(), |_| Ok(())).1.is_err());
    }
}
