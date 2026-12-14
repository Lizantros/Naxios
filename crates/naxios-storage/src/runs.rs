use super::*;
use serde_json::{json, Value};
fn db(e: rusqlite::Error) -> CoreError {
    CoreError::Storage(e.to_string())
}
fn invalid(s: &str) -> CoreError {
    CoreError::InvalidInput(s.into())
}

impl Storage {
    pub(crate) fn migrate_runs(&self) -> CoreResult<()> {
        self.conn
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS agent_runs(
 id TEXT PRIMARY KEY,project TEXT NOT NULL,issue TEXT NOT NULL,provider TEXT NOT NULL,
 revision TEXT NOT NULL,started INTEGER NOT NULL,limit_s INTEGER NOT NULL,
 reserved INTEGER,charged INTEGER,status TEXT NOT NULL,elapsed INTEGER);
 CREATE INDEX IF NOT EXISTS agent_runs_project ON agent_runs(project,issue,started);",
            )
            .map_err(db)
    }
    pub fn begin_run(
        &self,
        issue: &Issue,
        revision: &str,
        limit: u64,
        reserved: Option<i64>,
    ) -> CoreResult<String> {
        let provider = issue
            .agent
            .as_deref()
            .ok_or(invalid("Assign an agent first"))?;
        let project = &issue.project_id;
        let id = &issue.id;
        if !(5..=900).contains(&limit)
            || !matches!(
                (provider, reserved),
                ("Claude Code", Some(1..=500)) | ("Codex" | "Gemini CLI", None)
            )
        {
            return Err(invalid("Incompatible provider limits"));
        }
        let tx = self.conn.unchecked_transaction().map_err(db)?;
        let run = uuid::Uuid::new_v4().to_string();
        let rows=tx.execute("INSERT INTO agent_runs(id,project,issue,provider,revision,started,limit_s,reserved,status)
 SELECT ?1,?2,?3,?4,?5,unixepoch(),?6,?7,'Running' WHERE NOT EXISTS(
 SELECT 1 FROM agent_runs WHERE project=?2 AND issue=?3 AND status='Running' AND started+limit_s+15>=unixepoch())",
 params![run,project,id,provider,revision,limit,reserved]).map_err(db)?;
        if rows != 1 {
            return Err(invalid("An agent is already running for this issue"));
        }
        if self.get_issue(id)? != *issue {
            return Err(invalid("Issue changed. Review the assignment again."));
        }
        if let Some(n) = reserved {
            self.reserve_budget(project, id, n)?
        } else if self.has_budget(project, id)? {
            return Err(invalid(
                "The assigned provider cannot enforce the issue cap",
            ));
        }
        tx.commit().map_err(db)?;
        Ok(run)
    }
    pub fn finish_run(
        &self,
        run: &str,
        status: &str,
        elapsed: u64,
        cost: Option<i64>,
    ) -> CoreResult<()> {
        if !matches!(
            status,
            "Completed" | "Stopped" | "Timed out" | "Failed" | "Proposed"
        ) {
            return Err(invalid("Invalid result"));
        }
        let tx = self.conn.unchecked_transaction().map_err(db)?;
        let (project,id,amount):(String,String,Option<i64>)=tx.query_row("UPDATE agent_runs SET status=?2,elapsed=?3,charged=?4 WHERE id=?1 AND status='Running' RETURNING project,issue,reserved",params![run,status,elapsed,cost],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).map_err(db)?;
        if let (Some(n), Some(actual)) = (amount, cost) {
            self.settle_budget(&project, &id, n, actual)?
        }
        tx.commit().map_err(db)
    }
    pub fn runs(&self, project: &str, issue: Option<&str>) -> CoreResult<Vec<Value>> {
        if let Some(id) = issue {
            if self.get_issue(id)?.project_id != project {
                return Err(invalid("Wrong project"));
            }
        }
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id,issue,provider,revision,started,limit_s,reserved,charged,
 CASE WHEN status='Running' AND started+limit_s+15<unixepoch() THEN 'Interrupted' ELSE status END,
 COALESCE(elapsed,MIN(limit_s,MAX(0,unixepoch()-started))) FROM agent_runs
 WHERE project=?1 AND (?2 IS NULL OR issue=?2) ORDER BY started DESC,rowid DESC LIMIT 100",
            )
            .map_err(db)?;
        let rows=stmt.query_map(params![project,issue],|r|Ok(json!({
 "id":r.get::<_,String>(0)?,"issue":r.get::<_,String>(1)?,"provider":r.get::<_,String>(2)?,
 "revision":r.get::<_,String>(3)?,"started":r.get::<_,i64>(4)?,"limit_seconds":r.get::<_,i64>(5)?,
 "reserved_cents":r.get::<_,Option<i64>>(6)?,"charged_cents":r.get::<_,Option<i64>>(7)?,
 "status":r.get::<_,String>(8)?,"seconds":r.get::<_,i64>(9)?
 }))).map_err(db)?;
        rows.collect::<Result<_, _>>().map_err(db)
    }
}
#[test]
fn two_clients_share_limits_without_leaking_prompts() {
    let file = std::env::temp_dir().join(format!("{}.db", uuid::Uuid::new_v4()));
    {
        let a = Storage::open(&file).unwrap();
        let b = Storage::open(&file).unwrap();
        let mut issue = a.get_issue("PF-024").unwrap();
        issue.agent = Some("Claude Code".into());
        issue.description = "private prompt".into();
        a.upsert_issue(&issue).unwrap();
        let p = &issue.project_id;
        let id = &issue.id;
        a.set_budget(p, id, 100).unwrap();
        let key = a.begin_run(&issue, "abc", 30, Some(60)).unwrap();
        assert!(b.begin_run(&issue, "abc", 30, Some(20)).is_err());
        assert_eq!(b.budget(p, id).unwrap(), (100, 60));
        assert!(b.runs("other", Some(id)).is_err());
        assert!(!format!("{:?}", b.runs(p, None).unwrap()).contains("private prompt"));
        a.finish_run(&key, "Completed", 8, Some(23)).unwrap();
        assert!(a.finish_run(&key, "Completed", 8, Some(0)).is_err());
        assert_eq!(b.budget(p, id).unwrap(), (100, 23));
        assert_eq!(b.runs(p, Some(id)).unwrap()[0]["charged_cents"], 23);
        assert!(a.begin_run(&issue, "abc", 30, Some(78)).is_err());
        let next = a.begin_run(&issue, "abc", 30, Some(77)).unwrap();
        a.conn
            .execute("UPDATE agent_runs SET started=1 WHERE id=?1", [next])
            .unwrap();
        assert!(b
            .runs(p, None)
            .unwrap()
            .iter()
            .any(|r| r["status"] == "Interrupted"));
        assert_eq!(b.budget(p, id).unwrap(), (100, 100));
    }
    std::fs::remove_file(file).unwrap();
}
