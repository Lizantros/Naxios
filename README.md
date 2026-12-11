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

## Running the Tauri desktop (Git workspace and Connected Clients)

From the repository root, rebuild the web assets before running the desktop.
The checked-in dist directory may be older than the sources.

```powershell
npm --prefix ui ci
npm --prefix ui run build
cargo run -p naxios-desktop
```

## MCP access

Use one stdio process per client and set `NAXIOS_MCP_CLIENT` in its launch
environment. Use `tools/list` for the full schemas. Tool arguments cannot
switch identities. Approve a pending action in MCP & Agents, then repeat the
matching request once. A retry consumes the approval even if the operation fails.
The agent cannot approve its own actions or modify its own permissions.

- Use `git_status`, `git_diff`, `git_stage` or `git_stage_lines`, then
  `git_commit`. Only staged changes enter the commit. Use an absolute
  `repo_path` pointing at the worktree root.
- `git_push` pushes the current branch. An optional branch argument is a
  guard. Linked projects' enabled required checks run first.
- `git_merge_from_base` fetches the specified branch from origin. Resolve
  conflicts with `git_conflicts` and `git_resolve_conflict`, then commit.
- `link_issue_branch` and `ship_issue_pr` work with a linked project.
  Shipping requires a clean worktree, the issue branch checked out, GitHub CLI,
  and permission to edit issues, push and merge. It squash-merges and deletes
  the feature branch.
- Managing or running checks and attaching a repository are separately
  controlled and blocked by default. Checks execute local commands.
  Only enable these permissions for trusted clients.

## Running the Iced desktop

```bash
# Run the desktop application
cargo run -p naxios-ui

# Run the local MCP server (stdio)
cargo run -p naxios-mcp

# Run all tests
cargo test --workspace
```
