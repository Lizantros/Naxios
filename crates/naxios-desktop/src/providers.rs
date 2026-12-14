use super::*;
use serde_json::{json, Value};
use std::process::Command;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agent {
    Claude,
    Codex,
    Gemini,
}
pub const NAMES: [&str; 3] = ["Claude Code", "Codex", "Gemini CLI"];
pub struct Client {
    pub agent: Agent,
    exe: PathBuf,
    script: Option<PathBuf>,
}
pub fn find(name: &str) -> Option<PathBuf> {
    let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    std::env::split_paths(&std::env::var_os("PATH")?)
        .filter(|d| d.is_absolute())
        .map(|d| d.join(&file))
        .find(|p| p.is_file())
}
#[cfg(windows)]
fn packaged_codex() -> Option<PathBuf> {
    use std::os::windows::process::CommandExt;
    let ps = PathBuf::from(std::env::var_os("SystemRoot")?)
        .join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let out=Command::new(ps).creation_flags(0x08000000).args(["-NonInteractive","-NoProfile","-Command",
 "$app=Get-AppxPackage -Name OpenAI.Codex | Select-Object -First 1; if($app){Join-Path $app.InstallLocation 'app\\resources\\codex.exe'}"]).output().ok()?;
    let path = PathBuf::from(std::str::from_utf8(&out.stdout).ok()?.trim());
    (out.status.success() && path.is_absolute() && path.is_file()).then_some(path)
}
#[cfg(not(windows))]
fn packaged_codex() -> Option<PathBuf> {
    None
}
fn npm_gemini() -> Option<PathBuf> {
    let mut dirs = std::env::split_paths(&std::env::var_os("PATH")?).collect::<Vec<_>>();
    if let Some(base) = std::env::var_os("APPDATA") {
        dirs.push(PathBuf::from(base).join("npm"))
    }
    dirs.into_iter()
        .filter(|p| p.is_absolute())
        .map(|p| p.join("node_modules/@google/gemini-cli/dist/index.js"))
        .find(|p| p.is_file())
}
pub fn provider(name: &str) -> Result<Client, String> {
    let agent = match name {
        "Claude Code" => Agent::Claude,
        "Codex" => Agent::Codex,
        "Gemini CLI" => Agent::Gemini,
        _ => return Err("Unknown provider".into()),
    };
    let exe = match agent {
        Agent::Claude => find("claude"),
        Agent::Codex => find("codex").or_else(packaged_codex),
        Agent::Gemini => find("gemini"),
    };
    if let Some(exe) = exe {
        return Ok(Client {
            agent,
            exe,
            script: None,
        });
    }
    if agent == Agent::Gemini {
        if let (Some(exe), Some(script)) = (find("node"), npm_gemini()) {
            return Ok(Client {
                agent,
                exe,
                script: Some(script),
            });
        }
    }
    let tip = match agent {
        Agent::Claude => "Install Claude Code and add claude to PATH.",
        Agent::Codex => "Install Codex desktop on Windows or add the Codex CLI to PATH.",
        Agent::Gemini => "Install Node.js and the official @google/gemini-cli package.",
    };
    Err(format!("{tip} Refresh detection before assigning."))
}
pub fn inventory() -> Value {
    let items = NAMES.map(|name| match provider(name) {
        Ok(c) => {
            json!({"name":name,"available":true,"location":c.script.as_ref().unwrap_or(&c.exe)})
        }
        Err(e) => json!({"name":name,"available":false,"message":e}),
    });
    json!(items)
}
impl Client {
    pub fn command(&self, dir: &str, cents: Option<i64>) -> Result<Command, String> {
        let mut c = Command::new(&self.exe);
        c.current_dir(dir);
        if let Some(script) = &self.script {
            c.arg(script);
        }
        match (self.agent, cents) {
            (Agent::Claude, Some(amount)) if (1..=500).contains(&amount) => {
                c.args([
                    "--bare",
                    "-p",
                    "--no-session-persistence",
                    "--output-format",
                    "json",
                    "--tools",
                    "",
                    "--strict-mcp-config",
                    "--max-budget-usd",
                    &format!("{:.2}", amount as f64 / 100.0),
                ]);
            }
            (Agent::Codex, None) => {
                c.args([
                    "exec",
                    "--sandbox",
                    "read-only",
                    "--ephemeral",
                    "--ignore-user-config",
                    "--json",
                    "-",
                ]);
            }
            (Agent::Gemini, None) => {
                c.args([
                    "--approval-mode",
                    "plan",
                    "--output-format",
                    "json",
                    "-p",
                    "Review the issue brief on stdin. Respond with analysis only.",
                ]);
            }
            _ => return Err("Provider cannot enforce this spending limit".into()),
        }
        Ok(c)
    }
}
pub fn funding(agent: Agent, p: &Value, has_cap: bool) -> Result<Option<i64>, String> {
    if agent == Agent::Claude {
        return p["cents"]
            .as_i64()
            .filter(|n| (1..=500).contains(n))
            .map(Some)
            .ok_or("Choose 1-500 cents per run".into());
    }
    if has_cap || !p["cents"].is_null() || p["acceptUncapped"] != true {
        return Err("This adapter cannot enforce a dollar cap. Use Claude Code for capped work. Uncapped requests require a separate confirmation each time.".into());
    }
    if agent == Agent::Gemini && !p["file"].is_null() {
        return Err("Gemini is available for planning only.".into());
    }
    Ok(None)
}
pub fn parse(agent: Agent, bytes: &[u8]) -> Value {
    let invalid = || json!({"is_error":true});
    if agent == Agent::Codex {
        let Ok(text) = std::str::from_utf8(bytes) else {
            return invalid();
        };
        let mut message = None;
        let mut completed = false;
        for line in text.lines().filter(|s| !s.trim().is_empty()) {
            let Ok(v) = serde_json::from_str::<Value>(line) else {
                return invalid();
            };
            match v["type"].as_str() {
                Some("turn.started") => {
                    completed = false;
                    message = None
                }
                Some("item.completed") if v["item"]["type"] == "agent_message" => {
                    message = v["item"]["text"].as_str().map(String::from);
                }
                Some("turn.failed" | "error") => return invalid(),
                Some("turn.completed") => completed = true,
                _ => {}
            }
        }
        return json!({"is_error":!completed||message.is_none(),"result":message});
    }
    let Ok(v) = serde_json::from_slice::<Value>(bytes) else {
        return invalid();
    };
    if agent == Agent::Gemini {
        return json!({"is_error":!v["error"].is_null()||!v["response"].is_string(),"result":v["response"]});
    }
    v
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inventory_reports_supported_clients() {
        let items = inventory();
        assert_eq!(items.as_array().unwrap().len(), 3);
        for client in items.as_array().unwrap() {
            println!("{} detected {}", client["name"], client["available"]);
            assert!(client["location"].is_string() || client["message"].is_string())
        }
    }
    #[test]
    fn limits_fail_closed() {
        for agent in [Agent::Codex, Agent::Gemini] {
            let request = json!({"acceptUncapped":true});
            assert!(funding(agent, &request, true).is_err());
            assert!(funding(agent, &json!({}), false).is_err());
            assert!(funding(agent, &json!({"acceptUncapped":true,"cents":1}), false).is_err());
            assert_eq!(funding(agent, &request, false).unwrap(), None);
        }
        assert!(funding(
            Agent::Gemini,
            &json!({"acceptUncapped":true,"file":"a.ts"}),
            false
        )
        .is_err());
        assert!(funding(Agent::Claude, &json!({"acceptUncapped":true}), false).is_err());
    }
    #[test]
    fn parse_only_finished_turns() {
        let events="{\"type\":\"item.completed\",\"item\":{\"type\":\"agent_message\",\"text\":\"review\"}}\n";
        assert_eq!(parse(Agent::Codex, events.as_bytes())["is_error"], true);
        assert_eq!(
            parse(
                Agent::Codex,
                format!("{events}{{\"type\":\"turn.completed\"}}").as_bytes()
            )["result"],
            "review"
        );
        assert_eq!(
            parse(
                Agent::Codex,
                format!("{events}{{\"type\":\"turn.failed\"}}").as_bytes()
            )["is_error"],
            true
        );
        assert_eq!(
            parse(Agent::Gemini, br#"{"response":"review"}"#)["result"],
            "review"
        );
        assert_eq!(
            parse(
                Agent::Gemini,
                br#"{"response":"review","error":{"message":"no"}}"#
            )["is_error"],
            true
        );
    }
    #[test]
    fn command_scope_and_directory() {
        for agent in [Agent::Codex, Agent::Gemini, Agent::Claude] {
            let cli = Client {
                agent,
                exe: "fixture".into(),
                script: None,
            };
            let cmd = cli
                .command(
                    "isolated",
                    if agent == Agent::Claude {
                        Some(25)
                    } else {
                        None
                    },
                )
                .unwrap();
            let args = cmd.get_args().collect::<Vec<_>>();
            assert_eq!(
                cmd.get_current_dir().unwrap(),
                std::path::Path::new("isolated")
            );
            assert!(args.iter().any(|a| *a
                == match agent {
                    Agent::Claude => "0.25",
                    Agent::Codex => "read-only",
                    Agent::Gemini => "plan",
                }))
        }
    }
}
