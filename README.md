# Naxios

Native Rust desktop application uniting **intelligent Git management**, **agile project management**, **AI feature planning**, and a **local-first MCP (Model Context Protocol) server** so both humans and external AI agents (Claude Code, Codex, Gemini CLI) work on the same projects with granular permissions and audit logging.

## Architecture

Cargo workspace organized into modular crates:

- `crates/naxios-core` — Domain models, permission policies, and shared types
- `crates/naxios-storage` — Local-first SQLite persistence, migrations, and audit log
- `crates/naxios-git` — Real Git operations (`status`, `diff`, `stage`, `commit`, `fetch`, `push`, branches) and file watcher
- `crates/naxios-mcp` — Local MCP JSON-RPC 2.0 server (`stdio`) exposing all core operations with permission enforcement
- `crates/naxios-design` — Dark Graphite & Lime design system and Liquid Glass components (matching Figma)
- `crates/naxios-ui` — Native GPU-accelerated desktop UI built with Iced + wgpu

## Running

```bash
# Run the desktop application
cargo run -p naxios-ui

# Run the local MCP server (stdio)
cargo run -p naxios-mcp

# Run all tests
cargo test --workspace
```
