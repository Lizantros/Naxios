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

## Git workspace preview

- In **Git → Recovery**, save a checkpoint before editing. Automatic checkpoints cover tracked files and staging before supported Git actions. To include new non-ignored files, explicitly select that option on a manual checkpoint. Review for secrets before doing so. A checkpoint lives under `refs/naxios/checkpoints` in the repository. It is local and can be included in a mirror push. It is not an off-device backup.
- Select a checkpoint to compare the original commit, staged changes and working files. Recovery creates a new sibling worktree and branch. Keep the original checkout until you have verified the recovered files. Checkpoints use Git trees, so ignored files, nested repository contents, file timestamps and editor buffers are outside their scope.
- Expand **Review** before including new files. Files of 50 MiB or more are flagged. Ignored paths and unsupported entries are excluded. Refresh and review again if the file list changes.
- Select a changed path to see separate staged and working diffs. **Pin** keeps a checkpoint out of cleanup. Choose an age and **Review cleanup** to see exactly which unselected, unpinned checkpoints will move. **Archive** lets you return them to the list. Archiving keeps the objects on disk.
- To undo staging, select a checkpoint and choose **Preview staging undo**. Expand a text hunk to restore just that change, or review **Replace all staging** to restore the entire index. Both options leave working files intact and save a new checkpoint first. Binary changes, added or deleted files, and patches over 256 KB require full index recovery or a separate worktree. A changed HEAD requires a separate recovery worktree.
- In **Git → Simulate**, choose source and destination. Fetch first if remote refs may have changed. Simulation reads committed revisions and writes Git objects without checking out either branch. A clean preview targeting the current branch can be applied after confirmation. A dirty checkout, changed branch or stale preview blocks application. Check the Conflicts tab if a real merge fails.
- In **Git → History**, search loaded commits, expand older history and compare a merge against either parent. Search hides connecting lines so filtered results cannot imply false ancestry. The preview loads up to 2,000 commits. Diffs display up to 256 KB.
- In **Git → Changes → Organize changes into commits**, select local keyword matching or split by area. Expand a block to correct its assignment. Staging one group writes to the current branch's index only. Check the staged diff and commit message, then commit and rescan. Rescanning preserves unchanged manual assignments. New files require explicit inclusion.
- **Ctrl+K** recognizes keywords for these Git views. It only opens the relevant view. It never executes a merge or stages a patch.
- MCP clients can list and create sprints, provide a criteria array when creating issues, set completion by criterion ID, inspect linked repositories, snapshot tracked work, recover into a worktree, and preview and stage reviewed blocks. Configure the client identity at process startup with `NAXIOS_MCP_CLIENT`.

### Building a separate Windows preview

From the repository root with Node, Rust and the frontend dependencies installed, run these commands in PowerShell.

```powershell
Push-Location ui
npm.cmd run build -- --configLoader runner
Pop-Location
cargo build --config 'profile.preview.inherits="dev"' --profile preview -p naxios-desktop -p naxios-mcp
```

The preview executable is under `target\preview`. Close the existing desktop window before launching it. Both versions use the same local project database.

### Undo and branch recovery

- In **Git → History**, choose a commit and select **Preview revert**. For a merge, choose the comparison parent whose changes you want to keep. Review the inverse diff and create a new local commit. A dirty checkout, conflict or stale preview prevents application. Nothing is pushed automatically.
- In **Git → Recovery**, expand **Retire or restore a local branch**. Retirement renames a branch under `naxios-retired/` and preserves the upstream and reflog. Restore under a different name if the original name is taken. Branches deleted outside this workflow are not recorded.
- MCP clients can use `git_inspect` with `revert_preview` (commit and parent IDs), `index_preview` (checkpoint ID), or `branch_inventory`. Pass the corresponding review object to `git_revert`, `git_restore_hunk` (zero-based index), or `git_move_branch` (one branch row, destination only for restoration). The MCP push action sends the named local branch to the same name on origin. It defaults to the checked-out branch.

### Action history and interrupted merges

- **Recovery → Recent actions** combines local branch reflogs with active checkpoints. A changed HEAD limits checkpoint recovery to a separate worktree. Git reflog expiry and archived checkpoints limit the visible history.
- During a merge, review the pending changes in **Recovery** before choosing **Save checkpoint and abort merge**. The checkpoint preserves tracked content and any conflict markers as ordinary files. It does not recreate Git's pending merge state.
- In **Simulate**, select a conflicting path to compare the common base, target and source. Pick a whole-file version or deletion to preview a temporary tree. Discard choices at any time. With a clean current target and every file resolved, choose Review resolved merge and verify the patch. Confirmation creates a local two-parent commit with the reviewed tree and a checkpoint reference. Changed tips or choices require a fresh simulation. MCP clients use git_apply_preview with review containing preview, choices and plan. Recovery pins the source checkpoint automatically. Unpin it when you no longer need protection from archiving.
- MCP exposes `action_history`, `pending_merge`, `conflict_file` and `conflict_plan` through `git_inspect`. For a file comparison, pass the JSON-encoded simulation as a and the path as b. For a plan, use a JSON-encoded map from paths to ours or theirs as b. Pass the complete pending merge review to `git_abort_merge` with merge permission.

### MCP desktop coverage

The Rust workspace test suite checks the desktop command list against the MCP inventory in `crates/naxios-mcp/src/parity.rs`. It distinguishes mapped workflows, desktop controls and known gaps. Mapping an operation does not certify full client parity.

- Call `git_file_review` with the project ID and exact changed path. Pass its result to `git_set_staged` as review, with staged true or false. Changes to the content, HEAD or index invalidate the review.
- Call `git_select_branch` with the project ID, local branch name, current HEAD SHA and create flag. The checkout must be clean.
- Use `git_capture_reviewed`, `git_restore_index` and `git_apply_preview` with the corresponding capture, staging or merge review. Use `git_pin`, `git_archive` and `git_unarchive` to manage local checkpoints.
- Use `list_comments`, `assign_issue_sprint`, `set_issue_label` and `add_criterion` for project-scoped local issue operations. These do not publish changes to GitHub.
- Run `node --test ui/src/graph.test.mjs` to check multi-parent graph layout and paging.

### Preparing mixed changes

1. Open **Git → Changes → Organize changes into commits**. Choose **Match to issues** for estimated suggestions or **Split by area** for implementation, tests and documentation. Review ambiguous blocks under **Unassigned**. Estimates use local text and filenames. They are not probabilities.
2. Before opting into new files, check for secrets. The planner writes local Git objects even if you cancel. Ignored files are excluded. The plan supports up to 4 MB of patch data. Renames, binary changes, additions and deletions stay whole.
3. Expand blocks to change assignments. Choose **New draft** to split work, move all blocks from one draft to another to merge, then remove the empty draft. Check messages and order.
4. Dependency warnings cover newly added single-line relative named imports and direct exported definitions in JS and TS. Include the missing block, move its draft earlier, or give a reason to override a warning for this review. Rescanning clears the reason. Run builds and tests for other dependencies. MCP sequence calls do not run the desktop heuristic.
5. **Preview separate branch** prepares one draft in a new sibling worktree after confirmation. It copies the selected changes into staging and keeps all original edits. Do not commit both copies unintentionally.
6. **Review ordered patches** shows exactly what each local commit should contain. Start on a local branch with an empty index. Confirm to save a checkpoint and run Git commits with hooks. A failure stops the sequence. Inspect the completed hashes, current index and remaining files before continuing. No push is performed.

MCP clients can call `git_plan_groups` with include_new, then `git_sequence_preview` with the returned version and drafts containing message and ids. Send the complete review to `git_commit_sequence`. For isolated staging use `git_draft_preview` with a single draft including a branch label and pass its result to `git_prepare_draft`. IDs are local to a plan version.

### Managing parallel worktrees

Open **Git → Recovery → Isolated worktrees**. Select a task and starting commit to preview its branch and sibling folder before creation. Expand any checkout to inspect changes, the latest commit, lock state and commits outside the current HEAD. **Open folder** opens the directory in your system file manager. Missing folders retain their registration.

**Check for overlapping edits** compares worktree contents against pairwise merge bases. It highlights shared base-line ranges and treats shared new or binary files as requiring manual review. Results are advisory. This check compares the on-disk checkout, excludes missing folders and limits tracked changes to 150 paths per comparison. Refresh after edits.

Stop external agents and close editors before removing a checkout. Use a Git worktree lock to protect active sessions. Naxios cannot detect every external process. Removal is available in the desktop for clean, unlocked, integrated task siblings from the primary checkout. It preserves the branch, rejects ignored files and does not force removal.

Use MCP git_inspect with worktree_inventory, worktree_overlaps or worktree_preview (base commit and issue ID). Pass the complete preview to git_provision_worktree.

## Planning, Focus and project health

In Changes, review direct named imports and calls in JS/TS, Python and Rust before committing. The planner reads up to 80 source snapshots under 512 KB and 100 short import lines per snapshot. Check indirect calls, re-exports, multiline imports, generated files and dynamic loading manually.

Open Ctrl+K in the target project. Try “next week's authentication sprint” to see next Monday through Sunday in local time, or “assign three bugs to Codex” to choose three open issues. Review the selection, then confirm. A new sprint starts inactive. Assignment changes the assignee and never launches a process. Use “changes since v1.0” or “what broke login since v1.0” to inspect up to 200 commits after an ancestor tag. Matching subjects are leads for investigation.

Open an issue and choose Focus. Start the timer manually. Leaving Focus pauses it. Notes and checkout selection stay on this device. Use Refresh after external edits. Opening a folder leaves existing edits alone. An isolated copy starts at the selected commit and excludes uncommitted files. Open Linked files and docs to read a relative path or a Markdown link from the issue. Move a link by editing its path and removing the old note. Recent commits come from the selected checkout.

Use Server or Test to select a preset or an enabled saved check. Verify the command, directory and revision before approval. These commands run with your account permissions. Each pane keeps the last 250 output lines. Stop closes that process tree. Leaving Focus closes both session commands. If the client stops responding, the process monitor expires after 90 seconds without a heartbeat.

Choose Me, Claude Code, Codex or Gemini CLI. In Focus, inspect the brief before sharing it with an installed provider. Use Copy brief for manual handoff. Managed reviews run in the isolated issue checkout. Claude Code runs with tools disabled and requires an issue cap. Each request reserves its maximum cost. Known charges round up to whole US cents. Unknown charges keep the reservation. Codex uses read-only mode and Gemini uses plan mode. Both can inspect repository context and require one-time consent to provider billing without a dollar limit. A configured issue cap blocks those requests.

Stop ends the managed CLI process. Closing Focus leaves the review running. Review history persists across restarts without storing prompts or responses. An interrupted run stays reserved when the cost is unknown. MCP clients with project read access can call list_agent_runs, get_agent_budget and get_issue_activity.

In MCP & Agents, select Check installation to compare the registered Codex server with this build. For a managed installation, choose Update Naxios MCP when offered. Naxios backs up the configuration and preserves permissions. Reconnect Codex to reload its tools.

For an edit proposal, open one source file under 24 KB in a clean isolated issue checkout. Inspect exactly what will leave your device. Sending is optional. The selected provider receives the issue data and selected file. Naxios checks that the proposed original text occurs exactly once. Review the replacement and approve it separately. Naxios applies only the approved replacement. Linked paths and stale contents are rejected. A local edit remains uncommitted.

For local integration, commit the task changes, refresh, and run a test from the clean issue checkout. A human reviewer can inspect the diff, budget and passing command in Focus. Rejecting leaves the worktree intact. Approval merges the reviewed revision into the current local branch. A changed revision requires another review. This guard applies to the Focus workflow.

Ctrl+K also accepts "split frontend and backend". Review draft assignments, move dependencies before callers and inspect the patches. An interrupted sequence can retry after a rejected commit hook while the original review is open. Fix the hook first. The retry checks the branch, committed prefix, index and working tree. If any changed, inspect staging and replan.

Open Git Checks and scan HEAD for TODO and FIXME markers in supported source files and local branch tip dates. The first 500 markers are shown. Rescan after committing changes. Saved Cargo and Node test summaries exclude skipped tests from the pass rate. New desktop check reports include the revision at launch. Old reports show unknown. Expand a check to read saved output. Local branch simulation leaves the current checkout untouched. Issue inactivity uses calendar days in the chosen timezone. Existing issues without a dated edit or comment remain unknown.

The maintenance scan examines up to 2,000 tracked files, 512 KB each and 12 MB combined. It flags npm production dependencies without literal imports, simple JS/TS functions with only one textual occurrence and Markdown links whose source changed since the last page edit. It checks up to 32 direct links. Dynamic references and framework conventions require manual review. Dismissals are local to each project. MCP git_inspect accepts health or since_tag with the tag name as a.
 
## Browse committed files and prepare release notes

Open Git Checks and expand Time machine. Enter HEAD, a full commit ID or a full ref such as refs/tags/v1.0.0. Narrow the path filter if more than 500 files match. Select a file, choose Use as comparison base, then browse another revision and select a file to compare. You can select different names after a rename. Binary files and files above 512 KiB show metadata and Git object IDs. Browsing and comparison never change your checkout.

### Restore one file or Rust function

Choose Preview file restore for the selected historical file. To remove a file absent from the source revision, expand Restore by exact path and enter the tracked path relative to the repository root. Inspect Add, Replace or Delete and the old and new Git blob IDs. Text previews display the changed region. Binary previews show metadata. Cancel leaves the working file untouched. Confirm creates a checkpoint before changing the working file only. The index stays unchanged. A file restored after a committed deletion will therefore be untracked.

For a Rust source file, enter a unique top-level function name and choose Preview Rust body restore. Only the block is replaced. This preserves the current signature and surrounding edits. Both files and the result must parse. Run the project tests to check types and behavior.

Preview undo reverses the last restore in this view if its result has not changed. Inspect the reverse preview before confirming. Keep the checkpoint ID for later recovery. Restores require an existing parent directory and regular non-executable files up to 512 KiB. Linked paths, untracked collisions, conflicting index entries and backups that cannot reproduce the original contents are blocked. Close external writers while restoring.

For MCP, use git_inspect with action restore_preview and a serialized object as a. Include path and revision, optionally symbol, or specify path and undo with the checkpoint ID. Return the complete preview as review to git_restore_reviewed after inspecting it. Applying requires CommitChanges.

Trace function estimates the lines of one simple fn, def or function declaration by indentation. Review the line numbers and the Git patches. It shows up to 50 changes, rejects duplicate declarations and does not infer semantic renames or agent identity.

In Release notes, enter a base tag and an end revision. The preview includes up to 500 non-merge commits in that range. Conventional fixes, features and breaking changes suggest a patch, minor or major increment. Unclassified commits, unsupported versions and occupied tags require manual review. Notes are saved locally per project and exact commit pair. Copy notes after reviewing them. This action never pushes a tag or publishes a release.

MCP clients use git_inspect with project_id and action. For revision_tree, revision_file, revision_compare and symbol_history, a is the revision. Supply b as a path filter, exact path, serialized {revision,before,after} or serialized {path,symbol}, respectively. For release_preview, a is a base tag and b is an optional end revision.

## Database schema

In Git Checks, expand Database schema and select a folder containing only forward SQLite migrations. Generate schema reads committed .sql files at HEAD recursively in lexical path order, skipping down.sql and *.down.sql. Use zero-padded filenames. Up to 100 files, 256 KB each and 2 MB in total are supported. The MCP equivalent is git_inspect with action schema_docs and the folder as a.

The scan reconstructs common CREATE TABLE, CREATE INDEX and ADD COLUMN operations in a disposable in-memory database. It stops at the first invalid or unsupported file and rolls back that file. Data writes, explicit transactions, attachments and PRAGMAs are unsupported. Review the applied files before copying the Markdown reference. Declared foreign keys may point to tables not yet created.

## Architecture map

In Git Checks, select Scan HEAD and expand Architecture. Select a module to see incoming and outgoing references. Follow a module or select a file and line to inspect the source. Rescan after commits. Copy Markdown exports the scanned revision and repository-root relative source links without editing files. The same data is under maintenance.architecture in MCP git_inspect with action health.

The map recognizes common single-line relative imports, re-exports and literal require assignments in JavaScript, TypeScript and Vue. It uses the maintenance scan limits and up to 4,000 references. Unresolved links can reflect exclusions, unsupported file types or missing files. Aliases and runtime imports require manual review.

## Local AI

Open MCP & Agents or an issue's Focus view and expand Local AI. Select one operation, choose Ollama (default port 11434) or llama.cpp (8080), and click Refresh models. The runtime must already be running with an installed model on 127.0.0.1. Save a model, then choose Test connection. The test sends a short fixed prompt with the operation instruction. Repeat for commit messages, classification, review, documentation or conflict resolution. Each project stores its own selections. Remove saved model clears just the selected operation.

Paste up to 32 KiB or use Insert issue brief in Focus to preview the issue ID, title, description and acceptance criteria. Edit the input before choosing Run locally. Results are suggestions. Naxios does not automatically commit or modify files. If a model disappears, refresh the list and explicitly select a replacement.

MCP is off by default for each local route. When you save a route with MCP enabled, clients with project read permission can use list_local_routes and run_local_model with project_id, operation (commit, classification, review, docs or conflicts) and input. This may consume local resources. Model requests go to a numeric loopback address without proxies or redirects. Only use a trusted offline runtime. Servers can independently forward data, and these settings do not disable separate third-party agent integrations.
