export type IssueStatus = 'Backlog' | 'Todo' | 'InProgress' | 'InReview' | 'Done'
export type Priority = 'Low' | 'Medium' | 'High' | 'Urgent'
export type Language = 'Fr' | 'En' | 'De'
export type PermissionLevel = 'Allowed' | 'Approval' | 'Blocked'

export interface Project {
  id: string
  workspace_id: string
  name: string
  slug: string
  key: string
  repo_path: string | null
  description: string
}

export interface Sprint {
  id: string
  project_id: string
  name: string
  date_range: string
  goal: string
  active: boolean
}

export interface AcceptanceCriterion {
  id: string
  text: string
  completed: boolean
}

export interface Issue {
  id: string
  project_id: string
  sprint_id: string | null
  title: string
  description: string
  status: IssueStatus
  priority: Priority
  difficulty: string
  estimate_hours: number
  assignee: string
  epic: string | null
  branch: string | null
  agent: string | null
  labels: string[]
  criteria: AcceptanceCriterion[]
  github_issue_number: number | null
  github_url: string | null
}

export interface IssueComment {
  id: string
  issue_id: string
  author: string
  body: string
  created_at: string
}

export interface ActivityEvent {
  id: string
  project_id: string
  time_label: string
  kind: string
  summary: string
  source: string
}

export interface McpClient {
  id: string
  name: string
  initials?: string
  mode_label: string
  connected: boolean
  permissions: Record<string, PermissionLevel>
}

export interface ApprovalRequest {
  id: string
  client_id: string
  client_name: string
  action: string
  target: string
  reason: string
  created_at: string
  status: 'Pending' | 'Approved' | 'Rejected' | 'Expired' | 'Consumed'
  project_id?: string | null
  expires_at?: number | null
}

export interface AuditEntry {
  id: string
  time_label: string
  action: string
  target: string
  client_name: string
  result: string
}

export interface PrePushCheck {
  id: string
  project_id: string
  name: string
  command: string
  enabled: boolean
  required_before_push: boolean
  last_status: 'Idle' | 'Passed' | 'Failed'
  last_output: string
}

export interface ChangedFile {
  path: string
  file_name: string
  kind: 'Modified' | 'Added' | 'Deleted' | 'Untracked' | 'Renamed'
  staged: boolean
  additions: number
  deletions: number
}

export interface RepoStatus {
  branch: string
  remote: string
  ahead: number
  behind: number
  files: ChangedFile[]
  branches: string[]
  suggestion: { message: string; reason: string } | null
}

export interface DiffLine {
  kind: 'Context' | 'Addition' | 'Deletion' | 'HunkHeader'
  old_line: number | null
  new_line: number | null
  content: string
}

export interface CodeBlock {
  id: string
  label: string
  kind: 'function' | 'html' | 'paragraph' | 'hunk' | string
  start_line: number
  end_line: number
  additions: number
  deletions: number
  lines: DiffLine[]
}

export interface FileDiff {
  path: string
  additions: number
  deletions: number
  lines: DiffLine[]
  blocks: CodeBlock[]
}

export interface CommitEntry {
  hash: string
  summary: string
  author: string
  date: string
}

export interface PullRequestSummary {
  number: number
  title: string
  state: string
  branch: string
  url: string
}

export interface ConflictBlock {
  ours_label: string
  theirs_label: string
  ours: string
  theirs: string
}

export interface ConflictFile {
  path: string
  blocks: ConflictBlock[]
}

export interface DocSectionDto {
  heading: string
  body: string
}

export interface DocChapterDto {
  id: string
  title: string
  subtitle: string
  sections: DocSectionDto[]
}

export interface TutorialStepDto {
  title: string
  body: string
  tip: string
}

export interface AppSnapshot {
  projects: Project[]
  active_project_id: string
  sprints: Sprint[]
  issues: Issue[]
  activity: ActivityEvent[]
  mcp_clients: McpClient[]
  approvals: ApprovalRequest[]
  audit_log: AuditEntry[]
  pre_push_checks: PrePushCheck[]
  repo_path: string
  using_real_repo: boolean
  repo_status: RepoStatus
  selected_diff_file: string | null
  current_diff: FileDiff
  recent_commits: CommitEntry[]
  pull_requests: PullRequestSummary[]
  conflicts: ConflictFile[]
  branch_committed_files: string[]
  docs_fr: DocChapterDto[]
  docs_en: DocChapterDto[]
  docs_de: DocChapterDto[]
  tutorial_fr: TutorialStepDto[]
  tutorial_en: TutorialStepDto[]
  tutorial_de: TutorialStepDto[]
}

export const STATUSES: { id: IssueStatus; label: string }[] = [
  { id: 'Backlog', label: 'Backlog' },
  { id: 'Todo', label: 'To do' },
  { id: 'InProgress', label: 'In progress' },
  { id: 'InReview', label: 'In review' },
  { id: 'Done', label: 'Done' },
]

export const PRIORITIES: Priority[] = ['Low', 'Medium', 'High', 'Urgent']

export const I18N = {
  Fr: {
    overview: 'Aperçu',
    board: 'Tableau',
    issues: 'Tâches',
    sprints: 'Sprints',
    git: 'Git',
    projects: 'Projets',
    inbox: 'Boîte',
    mcp: 'MCP & Agents',
    guide: 'Guide',
    settings: 'Paramètres',
    newIssue: 'Nouvelle tâche',
    newProject: 'Nouveau projet',
    manageProjects: 'Gérer tous les projets',
    sprintHealth: 'Progression Sprint',
    remaining: 'restantes',
    activeIssues: 'Tâches en cours',
    workingTree: 'Working Tree',
    localMcp: 'Serveur MCP local',
    online: 'En ligne',
    darkMode: 'Mode Sombre',
    language: 'Langue',
    replaySplash: 'Rejouer l’animation d’ouverture',
    startTour: 'Lancer le tutoriel (10 étapes)',
  },
  En: {
    overview: 'Overview',
    board: 'Board',
    issues: 'Issues',
    sprints: 'Sprints',
    git: 'Git',
    projects: 'Projects',
    inbox: 'Inbox',
    mcp: 'MCP & Agents',
    guide: 'Guide',
    settings: 'Settings',
    newIssue: 'New issue',
    newProject: 'New project',
    manageProjects: 'Manage all projects',
    sprintHealth: 'Sprint Progress',
    remaining: 'remaining',
    activeIssues: 'Active issues',
    workingTree: 'Working Tree',
    localMcp: 'Local MCP Server',
    online: 'Online',
    darkMode: 'Dark Mode',
    language: 'Language',
    replaySplash: 'Replay startup video',
    startTour: 'Launch 10-step tour',
  },
  De: {
    overview: 'Übersicht',
    board: 'Board',
    issues: 'Aufgaben',
    sprints: 'Sprints',
    git: 'Git',
    projects: 'Projekte',
    inbox: 'Posteingang',
    mcp: 'MCP & Agenten',
    guide: 'Anleitung',
    settings: 'Einstellungen',
    newIssue: 'Neue Aufgabe',
    newProject: 'Neues Projekt',
    manageProjects: 'Alle Projekte verwalten',
    sprintHealth: 'Sprint-Fortschritt',
    remaining: 'verbleibend',
    activeIssues: 'Aktive Aufgaben',
    workingTree: 'Working Tree',
    localMcp: 'Lokaler MCP-Server',
    online: 'Online',
    darkMode: 'Dunkelmodus',
    language: 'Sprache',
    replaySplash: 'Startanimation abspielen',
    startTour: '10-Schritte-Tour starten',
  },
} as const
