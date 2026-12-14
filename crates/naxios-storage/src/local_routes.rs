use super::*;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LocalRoute {
    pub operation: String,
    pub provider: String,
    pub port: u16,
    pub model: String,
    #[serde(default)]
    pub allow_mcp: bool,
}

impl Storage {
    pub fn local_routes(&self, project: &str) -> CoreResult<Vec<LocalRoute>> {
        let db = |e: rusqlite::Error| CoreError::Storage(e.to_string());
        let mut stmt=self.conn.prepare("SELECT operation,provider,port,model,allow_mcp FROM local_routes WHERE project=?1 ORDER BY operation").map_err(db)?;
        let rows = stmt
            .query_map([project], |r| {
                Ok(LocalRoute {
                    operation: r.get(0)?,
                    provider: r.get(1)?,
                    port: r.get(2)?,
                    model: r.get(3)?,
                    allow_mcp: r.get(4)?,
                })
            })
            .map_err(db)?;
        rows.collect::<Result<_, _>>().map_err(db)
    }

    pub fn save_local_route(&self, project: &str, r: &LocalRoute) -> CoreResult<()> {
        self.conn.execute("INSERT INTO local_routes(project,operation,provider,port,model,allow_mcp) VALUES(?1,?2,?3,?4,?5,?6)
          ON CONFLICT(project,operation) DO UPDATE SET provider=excluded.provider,port=excluded.port,model=excluded.model,allow_mcp=excluded.allow_mcp",
          params![project,r.operation,r.provider,r.port,r.model,r.allow_mcp]).map_err(|e|CoreError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn clear_local_route(&self, project: &str, op: &str) -> CoreResult<()> {
        self.conn
            .execute(
                "DELETE FROM local_routes WHERE project=?1 AND operation=?2",
                params![project, op],
            )
            .map_err(|e| CoreError::Storage(e.to_string()))?;
        Ok(())
    }
}
