//! Only update Naxios-managed stdio registrations. Never replace custom commands.
use super::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
fn err(e: std::io::Error) -> String {
    e.to_string()
}
fn write_new(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(err)?;
    f.write_all(bytes).and_then(|_| f.sync_all()).map_err(err)
}
fn managed(text: &str, root: &Path) -> Result<(PathBuf, String), String> {
    let doc: toml::Table = toml::from_str(text)
        .map_err(|_| "Could not parse Codex configuration. No changes made.")?;
    let entry = doc
        .get("mcp_servers")
        .and_then(|v| v.get("naxios"))
        .and_then(|v| v.as_table())
        .ok_or("No managed Naxios entry. Register Naxios with Codex first.")?;
    if entry
        .get("enabled")
        .is_some_and(|v| v.as_bool() != Some(true))
        || entry.get("url").is_some()
        || entry
            .get("args")
            .is_some_and(|v| v.as_array().is_none_or(|a| !a.is_empty()))
        || entry
            .get("env")
            .and_then(|e| e.get("NAXIOS_MCP_CLIENT"))
            .and_then(|v| v.as_str())
            != Some("codex")
    {
        return Err("Custom or disabled registration. No changes made.".into());
    }
    let path = PathBuf::from(
        entry
            .get("command")
            .and_then(|v| v.as_str())
            .ok_or("Missing server command")?,
    );
    let version = path
        .parent()
        .and_then(Path::file_name)
        .and_then(|v| v.to_str())
        .unwrap_or("")
        .to_owned();
    if version.len() != 16
        || !version.bytes().all(|c| c.is_ascii_hexdigit())
        || root.join(&version).join("naxios-mcp.exe") != path
        || text.matches(&version).count() != 1
    {
        return Err("Unrecognized or ambiguous Naxios path. No changes made.".into());
    }
    Ok((path, version))
}
fn probe(exe: &Path) -> Result<usize, String> {
    let mut cmd = Command::new(exe);
    cmd.current_dir(exe.parent().ok_or("Missing directory")?)
        .arg("--in-memory")
        .env("NAXIOS_MCP_CLIENT", "codex")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let (mut child, scope) = owned::spawn(&mut cmd).map_err(err)?;
    let mut input = child.stdin.take().unwrap();
    for request in [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"codex","version":"1"}}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized","params":{}}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}),
    ] {
        writeln!(input, "{request}").map_err(err)?;
    }
    drop(input);
    let pipe = child.stdout.take().unwrap();
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        pipe.take(2_000_000).read_to_string(&mut text).map(|_| text)
    });
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().map_err(err)? {
            if !status.success() {
                return Err(format!("MCP probe failed ({status})"));
            }
            break;
        }
        if start.elapsed() > Duration::from_secs(12) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("MCP probe timed out".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    drop(scope);
    let text = reader
        .join()
        .map_err(|_| "Could not read MCP reply")?
        .map_err(err)?;
    let messages: Vec<Value> = text
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    if !messages
        .iter()
        .any(|r| r["id"] == 1 && r["result"]["protocolVersion"].is_string())
    {
        return Err("MCP initialization failed".into());
    }
    messages
        .iter()
        .find(|r| r["id"] == 2)
        .and_then(|r| r["result"]["tools"].as_array())
        .map(Vec::len)
        .filter(|n| *n > 0)
        .ok_or("MCP returned no tools".into())
}
fn switch(config: &Path, root: &Path, before: &str, version: &str) -> Result<PathBuf, String> {
    let (_, previous) = managed(before, root)?;
    let after = before.replacen(&previous, version, 1);
    if managed(&after, root)?.1 != version {
        return Err("Unexpected server path".into());
    }
    let token = uuid::Uuid::new_v4();
    let backup = config.with_file_name(format!("config.toml.before-naxios-{token}.bak"));
    let temp = config.with_file_name(format!("config.toml.naxios-{token}.tmp"));
    if fs::read(config).map_err(err)? != before.as_bytes() {
        return Err("Configuration changed. Check again.".into());
    }
    write_new(&backup, before.as_bytes())?;
    write_new(&temp, after.as_bytes())?;
    let replace = || {
        if fs::read(config).map_err(err)? != before.as_bytes() {
            return Err("Configuration changed. Check again.".to_owned());
        }
        fs::rename(&temp, config).map_err(err)
    };
    if let Err(e) = replace() {
        let _ = fs::remove_file(&temp);
        return Err(e);
    }
    Ok(backup)
}
pub fn manage(action: &str, expected: &str) -> Result<Value, String> {
    #[cfg(not(windows))]
    return Err("Managed desktop updates currently require Windows.".into());
    #[cfg(windows)]
    {
        let profile = std::env::var_os("CODEX_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join(".codex")))
            .ok_or("Missing Codex home")?;
        let config = profile.join("config.toml");
        let root = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("Missing LocalAppData")?)
            .join("Naxios/mcp");
        manage_at(
            action,
            expected,
            root,
            config,
            &std::env::current_exe().map_err(err)?,
        )
    }
}
pub fn manage_at(
    action: &str,
    expected: &str,
    root: PathBuf,
    config: PathBuf,
    source: &Path,
) -> Result<Value, String> {
    if !root.is_absolute() || !config.is_absolute() {
        return Err("Expected absolute configuration paths".into());
    }
    let text = fs::read_to_string(&config).map_err(err)?;
    let (old, version) = managed(&text, &root)?;
    let bytes = fs::read(source).map_err(err)?;
    let hash = digest(&bytes);
    let bundled = naxios_mcp::McpServer::tool_definitions().len();
    let next = &hash[..16];
    let fingerprint = digest(text.as_bytes());
    let old_valid = old.is_file() && digest(&fs::read(&old).map_err(err)?).starts_with(&version);
    if old.exists() && !old_valid {
        return Err("Installed file does not match its version. No changes made.".into());
    }
    let current = old_valid && version == next;
    match action {
        "inspect" => {
            let count = if old_valid { probe(&old).ok() } else { None };
            Ok(
                json!({"registered":count,"bundled":bundled,"path":old,"current":current&&count==Some(bundled),"fingerprint":fingerprint,"version":next,"canUpdate":!current}),
            )
        }
        "update" if expected == fingerprint && !current => {
            let dir = root.join(next);
            fs::create_dir_all(&dir).map_err(err)?;
            if dir.canonicalize().map_err(err)?.parent()
                != Some(root.canonicalize().map_err(err)?.as_path())
            {
                return Err("Unexpected install directory".into());
            }
            let dest = dir.join("naxios-mcp.exe");
            if !dest.exists() {
                write_new(&dest, &bytes)?
            }
            if digest(&fs::read(&dest).map_err(err)?) != hash || probe(&dest)? != bundled {
                return Err("MCP verification failed. Registration unchanged.".into());
            }
            let backup = switch(&config, &root, &text, next)?;
            Ok(
                json!({"registered":bundled,"bundled":bundled,"current":true,"path":dest,"backup":backup,"version":next,"canUpdate":false}),
            )
        }
        _ => Err("Refresh the registration before updating.".into()),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn update_preserves_permissions_and_rejects_stale_or_custom_settings() {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::create_dir_all(&dir).unwrap();
        let config = dir.join("config.toml");
        let old = "1234567890abcdef";
        let next = "1234567890fedcba";
        let path = dir.join(old).join("naxios-mcp.exe");
        let text=format!("# keep\n[mcp_servers.other]\ncommand='example'\n[mcp_servers.naxios]\ncommand='{}'\nenabled=true\n[mcp_servers.naxios.env]\nNAXIOS_MCP_CLIENT='codex'\n[mcp_servers.naxios.tools.git_push]\napproval_mode='prompt'\n",path.display());
        write_new(&config, text.as_bytes()).unwrap();
        assert!(managed(&text.replace("enabled=true", "enabled=false"), &dir).is_err());
        assert!(managed(&text.replace("naxios-mcp.exe", "user.exe"), &dir).is_err());
        assert!(managed(&text.replace("enabled=true", "args=['custom']"), &dir).is_err());
        assert!(switch(&config, &dir, &format!("{text}\n"), next).is_err());
        let backup = switch(&config, &dir, &text, next).unwrap();
        assert_eq!(fs::read_to_string(backup).unwrap(), text);
        assert_eq!(fs::read_to_string(config).unwrap(), text.replace(old, next));
        fs::remove_dir_all(dir).unwrap();
    }
}
