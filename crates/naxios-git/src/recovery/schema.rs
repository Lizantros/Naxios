use super::*;
use rusqlite::{
    hooks::{AuthAction::*, AuthContext, Authorization},
    Connection,
};
fn restrict(ctx: AuthContext<'_>) -> Authorization {
    match ctx.action {
        CreateTable { .. }
        | CreateIndex { .. }
        | AlterTable { .. }
        | Read { .. }
        | Reindex { .. } => Authorization::Allow,
        Insert {
            table_name: "sqlite_master",
        }
        | Update {
            table_name: "sqlite_master",
            ..
        } => Authorization::Allow,
        Function {
            function_name:
                "printf"
                | "substr"
                | "length"
                | "quote"
                | "sqlite_rename_column"
                | "sqlite_rename_table"
                | "sqlite_rename_test"
                | "sqlite_rename_quotefix",
        } => Authorization::Allow,
        _ => Authorization::Deny,
    }
}
fn tables(db: &Connection) -> rusqlite::Result<Vec<Value>> {
    let mut names=db.prepare("SELECT name FROM sqlite_master WHERE type='table' AND name NOT GLOB 'sqlite_*' ORDER BY name")?;
    let mut out = vec![];
    let mut columns =
        db.prepare("SELECT name,type,pk,\"notnull\" FROM pragma_table_xinfo(?1) ORDER BY cid")?;
    let mut refs = db.prepare(
        "SELECT \"from\",\"table\",\"to\",id,seq FROM pragma_foreign_key_list(?1) ORDER BY id,seq",
    )?;
    for n in names.query_map([], |r| r.get::<_, String>(0))? {
        let name = n?;
        let cols=columns.query_map([&name],|r|Ok(json!({"name":r.get::<_,String>(0)?,"type":r.get::<_,String>(1)?,"pk":r.get::<_,i64>(2)?,"required":r.get::<_,bool>(3)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
        let links=refs.query_map([&name],|r|Ok(json!({"column":r.get::<_,String>(0)?,"table":r.get::<_,String>(1)?,"target":r.get::<_,Option<String>>(2)?,"id":r.get::<_,i64>(3)?,"seq":r.get::<_,i64>(4)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
        out.push(json!({"name":name,"columns":cols,"references":links}));
    }
    Ok(out)
}
fn replay(files: Vec<(String, String)>) -> CoreResult<Value> {
    let fail = |_: rusqlite::Error| invalid("Could not inspect the in-memory schema");
    let mut db = Connection::open_in_memory().map_err(fail)?;
    db.execute_batch(
        "PRAGMA trusted_schema=OFF; PRAGMA temp_store=MEMORY; PRAGMA max_page_count=4096;",
    )
    .map_err(fail)?;
    db.set_limit(rusqlite::limits::Limit::SQLITE_LIMIT_LENGTH, 2_000_000);
    let mut applied = vec![];
    let mut failed = None;
    for (path, sql) in files {
        let tx = db.transaction().map_err(fail)?;
        tx.authorizer(Some(restrict));
        let mut ticks = 0;
        tx.progress_handler(
            1000,
            Some(move || {
                ticks += 1;
                ticks > 1000
            }),
        );
        let ok = !sql.contains('\0') && tx.execute_batch(&sql).is_ok();
        tx.authorizer(None::<fn(AuthContext<'_>) -> Authorization>);
        tx.progress_handler(0, None::<fn() -> bool>);
        if !ok {
            failed = Some(path);
            break;
        }
        tx.commit().map_err(fail)?;
        applied.push(path);
    }
    Ok(json!({"tables":tables(&db).map_err(fail)?,"applied":applied,"failed":failed}))
}
pub(super) fn inspect(repo: &Path, folder: &str) -> CoreResult<Value> {
    let head = resolve(repo, "HEAD")?;
    if folder.is_empty()
        || folder.contains(['\\', '\0'])
        || folder.split('/').any(|s| matches!(s, "" | "." | ".."))
    {
        return Err(invalid("Choose a repository-relative migrations directory"));
    }
    let prefix = format!("{folder}/");
    let tree = git(
        repo,
        &[
            "--literal-pathspecs",
            "ls-tree",
            "-rzl",
            &head,
            "--",
            folder,
        ],
    )?;
    let mut files = vec![];
    let mut total = 0;
    for line in tree.split_terminator('\0') {
        let (meta, path) = line
            .split_once('\t')
            .ok_or(invalid("Invalid migration path"))?;
        if !path.starts_with(&prefix)
            || !path.ends_with(".sql")
            || path.ends_with(".down.sql")
            || path.ends_with("/down.sql")
        {
            continue;
        }
        let mut fields = meta.split_whitespace();
        let id = fields.nth(2).ok_or(invalid("Missing migration"))?;
        let size = fields
            .next()
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(usize::MAX);
        if !meta.starts_with("100") || size > 256000 || total + size > 2000000 || files.len() >= 100
        {
            return Err(invalid(
                "Select up to 100 regular migrations, 256 KB each and 2 MB combined",
            ));
        }
        total += size;
        let sql = GitService::run_git(repo, &["cat-file", "blob", oid(id)?])?;
        if sql.contains('\u{fffd}') {
            return Err(invalid("Expected UTF-8 SQL"));
        }
        files.push((path.to_owned(), sql));
    }
    if files.is_empty() {
        return Err(invalid("No committed SQL migrations found here"));
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let mut result = replay(files)?;
    result["head"] = json!(head);
    Ok(result)
}
#[test]
fn relationships_and_rollback() {
    let a: (String, String) = (
        "01".into(),
        "CREATE TABLE team(id INTEGER PRIMARY KEY);CREATE TABLE member(id INTEGER PRIMARY KEY);"
            .into(),
    );
    let b: (String, String) = (
        "02".into(),
        "ALTER TABLE member ADD COLUMN team_id INTEGER REFERENCES team(id);".into(),
    );
    let first = replay(vec![a.clone()]).unwrap();
    assert_eq!(first["tables"][0]["references"], json!([]));
    let next = replay(vec![a.clone(), b.clone()]).unwrap();
    assert_eq!(
        next["tables"][0]["references"][0]["table"], "team",
        "{next}"
    );
    for sql in [
        "ATTACH ':memory:' AS other",
        "CREATE VIRTUAL TABLE t USING fts5(x)",
        "COMMIT",
        "invalid ddl",
        "PRAGMA writable_schema=ON",
        "INSERT INTO team VALUES(1)",
    ] {
        let result = replay(vec![
            a.clone(),
            b.clone(),
            ("03".into(), format!("CREATE TABLE rollback_me(id);{sql}")),
            ("04".into(), "CREATE TABLE later(id);".into()),
        ])
        .unwrap();
        assert_eq!(result["tables"], next["tables"]);
        assert_eq!(result["failed"], "03");
    }
}
#[test]
fn committed_migrations_only() {
    use crate::recovery::tests::Fixture;
    let f = Fixture::new();
    let p = f.0.join("repo");
    let dir = p.join("migrations");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(
        dir.join("01.sql"),
        "CREATE TABLE team(id INTEGER PRIMARY KEY);",
    )
    .unwrap();
    std::fs::write(dir.join("02.down.sql"), "DROP TABLE team;").unwrap();
    git(&p, &["add", "migrations"]).unwrap();
    git(&p, &["commit", "-m", "schema"]).unwrap();
    std::fs::write(dir.join("01.sql"), "CREATE TABLE dirty(id);").unwrap();
    let data = GitService::inspect(&p, "schema_docs", "migrations", "").unwrap();
    assert_eq!(data["tables"][0]["name"], "team");
    assert_eq!(data["applied"], json!(["migrations/01.sql"]));
    assert!(inspect(&p, "../").is_err());
    assert!(inspect(&p, "missing").is_err());
}
