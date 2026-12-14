use super::*;
use serde_json::{json, Value};
use std::{
    collections::{HashMap, VecDeque},
    io::{BufRead, BufReader, Read},
    process::{Command, Stdio},
    sync::OnceLock,
    time::{Duration, Instant},
};

struct Process {
    start: Instant,
    heartbeat: Instant,
    status: String,
    stop: bool,
    clean_start: bool,
    seconds: u64,
    log: VecDeque<String>,
    head: String,
    path: String,
    command: String,
}
type Handle = Arc<Mutex<Process>>;
type Key = (String, String, String, String);
static JOBS: OnceLock<Mutex<HashMap<Key, Handle>>> = OnceLock::new();
fn record(h: &Handle, s: String) {
    let mut job = h.lock().unwrap();
    if job.log.len() >= 250 {
        job.log.pop_front();
    }
    job.log.push_back(s)
}
fn stream(
    pipe: impl Read + Send + 'static,
    tag: &'static str,
    h: Handle,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut input = BufReader::new(pipe);
        loop {
            let mut bytes = Vec::new();
            if input
                .by_ref()
                .take(16384)
                .read_until(b'\n', &mut bytes)
                .unwrap_or(0)
                == 0
            {
                break;
            }
            let line = String::from_utf8_lossy(&bytes);
            let lower = line.to_ascii_lowercase();
            let msg = if bytes.len() >= 16384
                || [
                    "token",
                    "password",
                    "api_key",
                    "api-key",
                    "secret",
                    "authorization",
                    "bearer ",
                    "ghp_",
                    "github_pat_",
                    "sk-",
                    "private key",
                ]
                .iter()
                .any(|s| lower.contains(s))
            {
                "[redacted]".into()
            } else {
                line.trim_end().chars().take(700).collect::<String>()
            };
            record(&h, format!("{tag} {msg}"));
            if bytes.len() == 16384 && !bytes.ends_with(b"\n") {
                let _ = input.skip_until(b'\n');
            }
        }
    })
}
fn monitor(cmd: &mut Command, h: &Handle) -> Result<String, String> {
    let (mut child, scope) = owned::spawn(
        cmd.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped()),
    )
    .map_err(|e| e.to_string())?;
    let out = stream(child.stdout.take().unwrap(), "out", h.clone());
    let err = stream(child.stderr.take().unwrap(), "err", h.clone());
    let status = loop {
        match child.try_wait() {
            Ok(Some(code)) => {
                break if code.success() {
                    "Passed (0)".to_owned()
                } else {
                    format!("Failed ({code})")
                }
            }
            Ok(None) => {
                let stop = {
                    let j = h.lock().unwrap();
                    j.stop || j.heartbeat.elapsed() > Duration::from_secs(90)
                };
                if !stop {
                    std::thread::sleep(Duration::from_millis(100));
                    continue;
                }
                let _ = child.kill();
                let _ = child.wait();
                break "Stopped".into();
            }
            Err(e) => break format!("Failed ({e})"),
        }
    };
    drop(scope);
    let _ = out.join();
    let _ = err.join();
    Ok(status)
}
fn new_job(head: String, path: String, command: String) -> Handle {
    Arc::new(Mutex::new(Process {
        head,
        path,
        command,
        start: Instant::now(),
        heartbeat: Instant::now(),
        status: "Running".into(),
        seconds: 0,
        log: VecDeque::new(),
        stop: false,
        clean_start: false,
    }))
}
fn eligible(j: &Process, path: &str, head: &str) -> bool {
    j.status == "Passed (0)" && j.clean_start && j.head == head && j.path == path
}
pub fn dispatch(state: &BackendState, action: &str, p: &Value) -> Result<Value, String> {
    let field = |name: &str| {
        p[name]
            .as_str()
            .filter(|v| !v.is_empty())
            .ok_or_else(|| format!("Missing {name}"))
    };
    let project = &state.active_project_id;
    let id = field("id")?;
    let session = field("session")?;
    let mut jobs = JOBS.get_or_init(Default::default).lock().unwrap();
    if action == "focus_poll" || action == "focus_stop" {
        let mut result = serde_json::Map::new();
        jobs.retain(|(pid,issue,owner,slot),h|{
 let mut j=h.lock().unwrap();
 if pid!=project||issue!=id||owner!=session{return j.status=="Running"||j.heartbeat.elapsed()<Duration::from_secs(180)}
 j.heartbeat=Instant::now();
 if action=="focus_stop"&&p["slot"].as_str().is_none_or(|v|v==slot){j.stop=true}
 let seconds=if j.status=="Running"{j.start.elapsed().as_secs()}else{j.seconds};
 result.insert(slot.clone(),json!({"status":j.status,"seconds":seconds,"log":j.log,"path":j.path,"head":j.head,"command":j.command}));
 !(action=="focus_stop"&&p["slot"].is_null())
 });
        return Ok(Value::Object(result));
    }
    if action == "focus_review" || action == "focus_merge" {
        let issue = state.storage.get_issue(id).map_err(|e| e.to_string())?;
        if issue.project_id != *project
            || !matches!(
                issue.agent.as_deref(),
                Some("Codex" | "Claude Code" | "Gemini CLI")
            )
        {
            return Err("Requires a separate agent assignment and human reviewer".into());
        }
        let repo = state.active_repo_path().ok_or("No repository")?;
        let path = field("path")?;
        let head = field("head")?;
        let rows =
            GitService::inspect(&repo, "worktree_inventory", "", "").map_err(|e| e.to_string())?;
        let row = rows
            .as_array()
            .unwrap()
            .iter()
            .find(|r| {
                r["path"] == path
                    && r["head"] == head
                    && r["task"] == id
                    && r["primary"] == false
                    && r["detail"]["changed"] == 0
            })
            .ok_or("Refresh and choose a clean isolated task checkout")?;
        let branch = row["branch"].as_str().ok_or("No branch")?;
        let preview = GitService::simulate(&repo, &format!("refs/heads/{branch}"), "HEAD")
            .map_err(|e| e.to_string())?;
        if preview["theirs"] != head {
            return Err("Source changed. Refresh first.".into());
        }
        let (cap, used) = state
            .storage
            .budget(project, id)
            .map_err(|e| e.to_string())?;
        let test = jobs
            .get(&(
                project.clone(),
                id.to_owned(),
                session.to_owned(),
                "Test".into(),
            ))
            .and_then(|h| {
                let j = h.lock().unwrap();
                eligible(&j, path, head).then(|| j.command.clone())
            });
        let review =
            json!({"preview":preview,"agent":issue.agent,"test":test,"configured":state.storage.has_budget(project,id).map_err(|e|e.to_string())?,"cap":cap,"used":used});
        if action == "focus_review" {
            return Ok(review);
        }
        if test.is_none()
            || review != p["review"]
            || p["approved"] != head
            || p["independent"] != true
            || preview["patch"]
                .as_str()
                .is_none_or(|s| s.contains("[Preview truncated") || s.contains("Binary files "))
        {
            return Err("Run a passing test on the clean revision, then review the full current diff and confirm.".into());
        }
        if jobs.values().any(|v| {
            let j = v.lock().unwrap();
            j.path == path && j.status == "Running"
        }) {
            return Err("Stop running processes before integration".into());
        }
        if tasks::running(project, id) {
            return Err("Wait for the agent to finish".into());
        }
        let result = GitService::apply_preview(&repo, &preview).map_err(|e| e.to_string())?;
        let note = format!(
            "Human review of {head} from {branch} after passing {}. {}",
            test.unwrap(),
            p["notes"].as_str().unwrap_or("")
        );
        let saved = state
            .storage
            .add_comment(id, "Human reviewer", note)
            .is_ok();
        return Ok(json!({"result":result,"saved":saved}));
    }
    let slot = field("slot")?;
    if action != "focus_start" || !matches!(slot, "Server" | "Test") {
        return Err("Unknown command".into());
    }
    let key = (
        project.clone(),
        id.to_owned(),
        session.to_owned(),
        slot.to_owned(),
    );
    if jobs
        .get(&key)
        .is_some_and(|h| h.lock().unwrap().status == "Running")
    {
        return Err("Stop the current process first".into());
    }
    let issue = state.storage.get_issue(id).map_err(|e| e.to_string())?;
    if issue.project_id != *project {
        return Err("Issue moved".into());
    }
    let command = field("command")?;
    let preset = matches!(
        (slot, command),
        ("Server", "npm run dev" | "cargo run" | "npm start")
            | ("Test", "cargo test" | "npm test" | "node --test")
    );
    if !preset || p["check"] != "preset" {
        state
            .storage
            .list_checks(project)
            .map_err(|e| e.to_string())?
            .into_iter()
            .find(|c| c.enabled && c.id == p["check"] && c.command == p["command"])
            .ok_or("Command changed or disabled. Refresh first.")?;
    }
    let repo = state.active_repo_path().ok_or("No repository")?;
    let rows =
        GitService::inspect(&repo, "worktree_inventory", "", "").map_err(|e| e.to_string())?;
    let path = field("path")?;
    let head = field("head")?;
    if !rows.as_array().unwrap().iter().any(|r| {
        r["path"] == path
            && r["head"] == head
            && r["detail"].is_object()
            && (r["primary"] == true
                || r["task"] == id
                || issue.branch.as_deref().is_some_and(|b| r["branch"] == b))
    }) {
        return Err("Select the main or linked checkout and refresh its revision.".into());
    }
    let mut cmd = if cfg!(windows) {
        let mut c = Command::new("cmd.exe");
        c.args(["/D", "/C", command]);
        c
    } else {
        let mut c = Command::new("/bin/sh");
        c.args(["-c", command]);
        c
    };
    cmd.current_dir(path);
    let h = new_job(head.into(), path.into(), command.into());
    h.lock().unwrap().clean_start = rows
        .as_array()
        .unwrap()
        .iter()
        .any(|r| r["path"] == path && r["detail"]["changed"] == 0);
    jobs.insert(key, h.clone());
    std::thread::spawn(move || {
        let result = monitor(&mut cmd, &h).unwrap_or_else(|e| format!("Failed to start: {e}"));
        let mut j = h.lock().unwrap();
        j.status = result;
        j.seconds = j.start.elapsed().as_secs();
    });
    Ok(json!(true))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn passing_test_is_bound_to_the_clean_checkout_and_commit() {
        let h = new_job("old".into(), "task".into(), "cargo test".into());
        let mut j = h.lock().unwrap();
        j.status = "Passed (0)".into();
        assert!(!eligible(&j, "task", "old"));
        j.clean_start = true;
        assert!(eligible(&j, "task", "old"));
        assert!(!eligible(&j, "task", "new"));
        assert!(!eligible(&j, "another", "old"));
        j.status = "Failed".into();
        assert!(!eligible(&j, "task", "old"));
    }
    #[test]
    fn isolated_process_output_and_exit() {
        let mut cmd = Command::new(std::env::current_exe().unwrap());
        cmd.args(["--exact", "focus::tests::fixture", "--nocapture"])
            .env("NX_FIXTURE", "on");
        let h = new_job(String::new(), String::new(), String::new());
        assert_eq!(monitor(&mut cmd, &h).unwrap(), "Passed (0)");
        let log = format!("{:?}", h.lock().unwrap().log);
        assert!(
            log.contains("out marker")
                && log.contains("err [redacted]")
                && !log.contains("unsafevalue"),
            "{log}"
        );
    }
    #[test]
    fn fixture() {
        if std::env::var_os("NX_FIXTURE").is_some() {
            println!("marker");
            eprintln!("token=unsafevalue")
        }
    }
    #[test]
    fn stopping_one_session_leaves_another_untouched() {
        let h = new_job(String::new(), String::new(), String::new());
        let other = new_job(String::new(), String::new(), String::new());
        let mut cmd = Command::new(std::env::current_exe().unwrap());
        cmd.args(["--exact", "tasks::tests::child_sleeper"])
            .env("NAXIOS_CHILD_SLEEP", "1");
        h.lock().unwrap().stop = true;
        assert_eq!(monitor(&mut cmd, &h).unwrap(), "Stopped");
        assert!(!other.lock().unwrap().stop)
    }
}
