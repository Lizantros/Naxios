use std::io::{self, BufRead, Write};

use naxios_mcp::McpServer;
use naxios_storage::Storage;

fn main() {
    let storage = match std::env::args().nth(1).as_deref() {
        None => Storage::open_default(),
        Some("--in-memory") => Storage::open_in_memory(),
        Some(_) => {
            eprintln!("Usage: naxios-mcp [--in-memory]");
            std::process::exit(2);
        }
    }.unwrap_or_else(|error| {
        eprintln!("Naxios MCP could not open storage: {error}");
        std::process::exit(1);
    });
    let client_id = std::env::var("NAXIOS_MCP_CLIENT").unwrap_or_else(|_| "claude-code".into());
    let server = McpServer::new(storage, client_id);

    let stdin = io::stdin();
    let mut stdout = io::stdout();

    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = server.handle_line(&line) {
            let _ = writeln!(stdout, "{reply}");
            let _ = stdout.flush();
        }
    }
}
