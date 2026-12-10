# Naxios — User Guide / Guide d'utilisation / Benutzerhandbuch

Naxios is a calm, local-first native Rust desktop workspace uniting **Git management**, **agile project tracking**, and a **local MCP (Model Context Protocol) server** with granular permissions.

---

## Quick Start (EN / FR / DE)

```powershell
# Launch the desktop app
cargo run -p naxios-ui

# Run the local MCP server (stdio)
cargo run -p naxios-mcp
```

Switch languages anytime in **Settings** (`English`, `Français`, `Deutsch`) or toggle between **Aurora Liquid Glass** and **Dark Obsidian Glass**.

---

## Core Screens & Workflows

### 1. Overview (Aperçu / Übersicht)
- **Sprint Progress Medallion (left)**: Displays overall sprint completion percentage and active sprint summary.
- **2×2 Frosted Glass Bento Grid (right)**:
  - **Sprint Progress**: Remaining hours and segmented progress bar.
  - **Active Issues**: Quick access to issues currently in progress.
  - **Working Tree**: Live local Git changes and active branch.
  - **Local MCP**: Server status, connected clients, and pending approvals.

### 2. Kanban Board & Issues (Tableau & Tâches / Board & Aufgaben)
- View all issues across 5 columns (`Backlog`, `To do`, `In progress`, `In review`, `Done`) or switch to List view.
- Filter live by keyword or priority (`Urgent`, `High`, `Medium`, `Low`).
- Click `+` on any column or `+ New issue` to create a task.
- Click `→` on a card to advance its status immediately.

### 3. Issue Detail & Focus Mode (Détail & Mode Focus / Details & Fokus-Modus)
- Click any issue to inspect its description, properties, and linked Git branch.
- Click **Edit issue** to edit the title, description, or estimate inline.
- Check off or add new **Acceptance criteria** with live completion tracking.
- Click **Focus** to enter distraction-free **Focus Mode** showing only the current issue, its checklist, and its branch.

### 4. Git Workspace (Espace Git / Git-Bereich)
- **Changes**: Attach any local Git folder (`Connect`), inspect live unified diffs, stage/unstage files, and commit/fetch/push.
- **History**: Browse recent commits (`git log`) with short hashes, authors, and timestamps.
- **Branches**: Switch branches (`Checkout`) or create new feature branches.
- **Pull Requests**: View GitHub Pull Requests via `gh` CLI.
- Live file watching (`notify`) automatically refreshes changes every few seconds.

### 5. MCP & Agents (MCP & Agents / MCP & Agenten)
- Connects external agents (`Claude Code`, `Codex`, `Gemini CLI`) over local `stdio` using the ready-to-copy JSON snippet.
- Click any capability row to toggle its policy (`Allowed` → `Approval` → `Blocked`).
- Approve or reject pending actions directly in the UI; every call is logged in the SQLite **Audit log**.

### 6. Keyboard Shortcuts & UX Standards (Nielsen's 10 Heuristics)
- `Ctrl+K` (or `Cmd+K`): Open the **Command Palette** to jump to any screen or issue.
- `Esc`: Close any modal or exit Focus Mode.
- Click **Tutorial** (`?`) in the top bar anytime to replay the 5-step interactive walkthrough.
