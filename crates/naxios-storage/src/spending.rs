use super::*;
use rusqlite::OptionalExtension;
fn db(e: rusqlite::Error) -> CoreError {
    CoreError::Storage(e.to_string())
}
impl Storage {
    pub fn has_budget(&self, project: &str, id: &str) -> CoreResult<bool> {
        self.conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM issue_spending WHERE project=?1 AND issue=?2)",
                params![project, id],
                |r| r.get(0),
            )
            .map_err(db)
    }
    pub fn budget(&self, project: &str, id: &str) -> CoreResult<(i64, i64)> {
        self.conn
            .query_row(
                "SELECT cap,used FROM issue_spending WHERE project=?1 AND issue=?2",
                params![project, id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map(|v| v.unwrap_or_default())
            .map_err(db)
    }
    pub fn set_budget(&self, project: &str, id: &str, cap: i64) -> CoreResult<()> {
        if !(0..=10000).contains(&cap) {
            return Err(CoreError::InvalidInput(
                "Choose a cap between 0 and 10000 US cents".into(),
            ));
        }
        let rows = self
            .conn
            .execute(
                "INSERT INTO issue_spending(project,issue,cap) VALUES(?1,?2,?3)
 ON CONFLICT(project,issue) DO UPDATE SET cap=excluded.cap WHERE used<=excluded.cap",
                params![project, id, cap],
            )
            .map_err(db)?;
        if rows != 1 {
            return Err(CoreError::InvalidInput(
                "Budget below existing charges and reservations".into(),
            ));
        }
        Ok(())
    }
    pub fn reserve_budget(&self, project: &str, id: &str, amount: i64) -> CoreResult<()> {
        let rows=self.conn.execute("UPDATE issue_spending SET used=used+?3 WHERE project=?1 AND issue=?2 AND ?3>0 AND ?3<=cap-used",params![project,id,amount]).map_err(db)?;
        if rows != 1 {
            return Err(CoreError::InvalidInput(
                "Request exceeds remaining issue budget".into(),
            ));
        }
        Ok(())
    }
    // Unknown costs keep the entire reservation, including after restart.
    pub fn settle_budget(
        &self,
        project: &str,
        id: &str,
        reserved: i64,
        charged: i64,
    ) -> CoreResult<()> {
        let rows=self.conn.execute("UPDATE issue_spending SET used=used-?3+?4 WHERE project=?1 AND issue=?2 AND used>=?3 AND ?3>0 AND ?4>=0",params![project,id,reserved,charged]).map_err(db)?;
        if rows != 1 {
            return Err(CoreError::InvalidInput("Invalid charge".into()));
        }
        Ok(())
    }
}
#[test]
fn budget_rejects_unfunded_and_excess_requests() {
    let s = Storage::open_in_memory().unwrap();
    let reserve = |n| s.reserve_budget("a", "i", n);
    assert!(!s.has_budget("a", "i").unwrap());
    s.set_budget("a", "i", 0).unwrap();
    assert!(s.has_budget("a", "i").unwrap());
    assert!(reserve(1).is_err());
    s.set_budget("a", "i", 100).unwrap();
    reserve(80).unwrap();
    assert!(reserve(21).is_err());
    assert!(s.set_budget("a", "i", 50).is_err());
    assert!(s.reserve_budget("b", "i", 1).is_err());
    s.settle_budget("a", "i", 80, 23).unwrap();
    reserve(77).unwrap();
    assert!(reserve(1).is_err());
    assert_eq!(s.budget("a", "i").unwrap(), (100, 100));
}
