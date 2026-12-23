import { invoke } from '@tauri-apps/api/core'
import type { AppSnapshot, IssueComment, IssueStatus, Priority } from './types'

export const api = {
  planningUpdates: (projectId: string, revision: number | null) =>
    invoke<
      | (Pick<AppSnapshot, 'issues' | 'sprints' | 'activity' | 'approvals' | 'audit_log' | 'mcp_clients'> & {
          revision: number
        })
      | null
    >('planning_updates', { projectId, revision }),
  getState: () => invoke<AppSnapshot>('get_state'),
  selectProject: (projectId: string) => invoke<AppSnapshot>('select_project', { projectId }),
  refreshPullRequests: () => invoke<AppSnapshot>('refresh_pull_requests'),
  createProject: (name: string, key: string, repoPath: string) =>
    invoke<AppSnapshot>('create_project', { name, key, repoPath }),
  deleteProject: (projectId: string) => invoke<AppSnapshot>('delete_project', { projectId }),
  createIssue: (
    title: string,
    description: string,
    status: IssueStatus,
    priority: Priority,
    estimateHours: number,
  ) =>
    invoke<[AppSnapshot, string | null]>('create_issue', {
      title,
      description,
      status,
      priority,
      estimateHours,
    }),
  moveIssue: (issueId: string, status: IssueStatus) =>
    invoke<AppSnapshot>('move_issue', { issueId, status }),
  updateIssue: (issueId: string, title: string, description: string, estimateHours: number) =>
    invoke<AppSnapshot>('update_issue', { issueId, title, description, estimateHours }),
  deleteIssue: (issueId: string, deleteOnGithub = true) =>
    invoke<[AppSnapshot, string]>('delete_issue', { issueId, deleteOnGithub }),
  moveFileToIssueBranch: (filePath: string, issueId: string) =>
    invoke<[AppSnapshot, string]>('move_file_to_issue_branch', { filePath, issueId }),
  stageCodeBlocks: (filePath: string, selectedNewLines: number[], selectedOldLines: number[]) =>
    invoke<[AppSnapshot, string]>('stage_code_blocks', {
      filePath,
      selectedNewLines,
      selectedOldLines,
    }),
  moveBlocksToIssueBranch: (
    filePath: string,
    issueId: string,
    selectedNewLines: number[],
    selectedOldLines: number[],
  ) =>
    invoke<[AppSnapshot, string]>('move_blocks_to_issue_branch', {
      filePath,
      issueId,
      selectedNewLines,
      selectedOldLines,
    }),
  shipIssuePr: (issueId: string) => invoke<[AppSnapshot, string]>('ship_issue_pr', { issueId }),
  assignIssueSprint: (issueId: string, sprintId: string | null) =>
    invoke<AppSnapshot>('assign_issue_sprint', { issueId, sprintId }),
  toggleCriterion: (issueId: string, criterionId: string) =>
    invoke<AppSnapshot>('toggle_criterion', { issueId, criterionId }),
  addCriterion: (issueId: string, text: string) =>
    invoke<AppSnapshot>('add_criterion', { issueId, text }),
  addLabel: (issueId: string, label: string) =>
    invoke<AppSnapshot>('add_label', { issueId, label }),
  removeLabel: (issueId: string, label: string) =>
    invoke<AppSnapshot>('remove_label', { issueId, label }),
  listComments: (issueId: string) => invoke<IssueComment[]>('list_comments', { issueId }),
  addComment: (issueId: string, body: string) =>
    invoke<IssueComment[]>('add_comment', { issueId, body }),
  createSprint: (name: string, goal: string) =>
    invoke<AppSnapshot>('create_sprint', { name, goal }),
  activateSprint: (sprintId: string) => invoke<AppSnapshot>('activate_sprint', { sprintId }),
  deleteSprint: (sprintId: string) => invoke<AppSnapshot>('delete_sprint', { sprintId }),
  syncGitHubIssues: () => invoke<[AppSnapshot, string]>('sync_github_issues'),
  publishLocalIssues: (projectId: string, issueIds: string[]) =>
    invoke<[AppSnapshot, string]>('publish_local_issues', { projectId, issueIds }),
  attachRepo: (path: string) => invoke<AppSnapshot>('attach_repo', { path }),
  selectDiffFile: (path: string) => invoke<AppSnapshot>('select_diff_file', { path }),
  stageFile: (path: string) => invoke<AppSnapshot>('stage_file', { path }),
  unstageFile: (path: string) => invoke<AppSnapshot>('unstage_file', { path }),
  commitChanges: (message: string) => invoke<[AppSnapshot, string]>('commit_changes', { message }),
  gitFetch: () => invoke<[AppSnapshot, string]>('git_fetch'),
  gitPush: () => invoke<[AppSnapshot, string]>('git_push'),
  switchBranch: (branch: string) => invoke<[AppSnapshot, string]>('switch_branch', { branch }),
  createBranch: (name: string) => invoke<[AppSnapshot, string]>('create_branch', { name }),
  mergeFromMain: () => invoke<[AppSnapshot, string]>('merge_from_main'),
  resolveConflict: (path: string, mode: 'ours' | 'theirs' | 'both') =>
    invoke<[AppSnapshot, string]>('resolve_conflict', { path, mode }),
  addCheck: (name: string, command: string) => invoke<AppSnapshot>('add_check', { name, command }),
  toggleCheck: (id: string, field: 'enabled' | 'required') =>
    invoke<AppSnapshot>('toggle_check', { id, field }),
  deleteCheck: (id: string) => invoke<AppSnapshot>('delete_check', { id }),
  runCheck: (id: string | null) => invoke<AppSnapshot>('run_check', { id }),
  cyclePermission: (clientId: string, capability: string) =>
    invoke<AppSnapshot>('cycle_permission', { clientId, capability }),
  resolveApproval: (approvalId: string, approved: boolean) =>
    invoke<AppSnapshot>('resolve_approval', { approvalId, approved }),
  storageDiagnose: () => invoke<Record<string, unknown>>('storage_diagnose'),
  reconcileSprints: () => invoke<[AppSnapshot, unknown[]]>('reconcile_sprints'),
  storageBackup: (destPath: string) => invoke<string>('storage_backup', { destPath }),
  storageExportRedacted: () => invoke<Record<string, unknown>>('storage_export_redacted'),
  sprintCapacity: (capacityHours: number, sprintId: string | null = null) =>
    invoke<{
      capacity_hours: number
      committed_hours: number
      excess_hours: number
      remaining_capacity_hours: number
      unknown_estimate_issue_ids: string[]
    }>('sprint_capacity', { capacityHours, sprintId }),
  computeRoadmapSchedule: (
    tasks: { id: string; duration_days: number | null; depends_on: string[] }[],
  ) =>
    invoke<{
      critical_path_days: number | null
      guaranteed: boolean
      uncertain_task_ids: string[]
    }>('compute_roadmap_schedule', { tasks }),
  scanPreCommitSecrets: (staged: [string, string][], working: [string, string][]) =>
    invoke<{
      staged_findings: { path: string; line: number; pattern: string }[]
      working_findings: { path: string; line: number; pattern: string }[]
      blocked_for_commit: boolean
    }>('scan_pre_commit_secrets', { staged, working }),
  validateReviewGate: (
    author: string,
    reviewer: string,
    reviewedSha: string,
    currentSha: string,
    testsPassed: boolean,
  ) =>
    invoke<string>('validate_review_gate', {
      author,
      reviewer,
      reviewedSha,
      currentSha,
      testsPassed,
    }),
  recommendReleaseVersion: (baseTag: string, commits: string[]) =>
    invoke<{ current: string; next: string; bump: string; reason: string }>(
      'recommend_release_version',
      { baseTag, commits },
    ),
  mergeChangelogNotes: (existingMd: string, entries: string[]) =>
    invoke<string>('merge_changelog_notes', { existingMd, entries }),
}
