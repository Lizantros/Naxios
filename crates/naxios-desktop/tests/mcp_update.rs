#![cfg(windows)]
use std::{
    fs,
    path::{Path, PathBuf},
};
#[path = "../src/owned.rs"]
mod owned;
#[allow(dead_code)]
#[path = "../src/registration.rs"]
mod registration;
#[test]
fn actual_desktop_installs_a_working_server_into_disposable_profile() {
    let base = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    let root = base.join("Naxios").join("mcp");
    fs::create_dir_all(&root).unwrap();
    let config = base.join("config.toml");
    let path = root.join("1234567890abcdef").join("naxios-mcp.exe");
    let original = format!(
        "[mcp_servers.naxios]\ncommand='{}'\n[mcp_servers.naxios.env]\nNAXIOS_MCP_CLIENT='codex'\n",
        path.display()
    );
    fs::write(&config, &original).unwrap();
    let call = |action, expected| {
        registration::manage_at(
            action,
            expected,
            root.clone(),
            config.clone(),
            Path::new(env!("CARGO_BIN_EXE_naxios-desktop")),
        )
    };
    let plan = call("inspect", "").unwrap();
    assert!(call("update", "stale").is_err());
    let done = call("update", plan["fingerprint"].as_str().unwrap()).unwrap();
    assert_eq!(
        fs::read_to_string(done["backup"].as_str().unwrap()).unwrap(),
        original
    );
    let check = call("inspect", "").unwrap();
    assert_eq!(
        check["registered"],
        naxios_mcp::McpServer::tool_definitions().len()
    );
    assert_eq!(check["current"], true);
    assert!(call("update", check["fingerprint"].as_str().unwrap()).is_err());
    fs::remove_dir_all(base).unwrap();
}
