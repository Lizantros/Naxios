import { LocalAI } from './LocalAI'
import { StorageHealthPanel } from './StorageHealth'
import { EngineeringSuitePanel } from './EngineeringSuite'
import { Health, CommandPlan, FocusTools, McpRegistration } from './Insights.tsx'
import { Groups } from './Groups'
import { Workspace } from './Workspace'
import { useCallback, useEffect, useMemo, useState } from 'react'
import {
  ArrowRight,
  BookOpen,
  Bug,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  Circle,
  CircleDashed,
  CircleDot,
  Code2,
  Eye,
  Folder,
  GitBranch,
  GripVertical,
  HelpCircle,
  Inbox,
  LayoutGrid,
  List,
  Minus,
  Palette,
  Play,
  Plug,
  Plus,
  RefreshCw,
  Rocket,
  Search,
  Settings,
  Shield,
  Tag,
  Target,
  Trash2,
  X,
  Zap,
} from 'lucide-react'

import {
  GlassBadge,
  GlassButton,
  GlassButtonGroup,
  GlassButtonGroupItem,
  GlassStyles,
  GlassTabs,
  setGlassTempo,
} from '@/components/liquid-glass'

// Use snappy Emil Kowalski timings so topbar tabs, dropdowns & buttons feel instant!
setGlassTempo('quick')

/** Zero-lag GPU-composited borderless frosted glass panel (NO white outlines!). */
function GlassPanel({
  children,
  className = '',
}: {
  children: React.ReactNode
  className?: string
}) {
  return (
    <div
      className={`rounded-[22px] bg-white/55 shadow-[0_8px_28px_rgba(24,27,44,0.06)] backdrop-blur-xl dark:bg-white/[0.055] dark:shadow-[0_12px_32px_rgba(0,0,0,0.35)] ${className}`}
    >
      {children}
    </div>
  )
}
import {
  GlassDropdownMenu,
  GlassDropdownMenuContent,
  GlassDropdownMenuItem,
  GlassDropdownMenuSeparator,
  GlassDropdownMenuTrigger,
} from '@/components/liquid-glass/glass-dropdown-menu'
import { GlassInput } from '@/components/liquid-glass/glass-input'
import {
  GlassDialog,
  GlassDialogContent,
  GlassDialogDescription,
  GlassDialogFooter,
  GlassDialogTitle,
} from '@/components/liquid-glass/glass-dialog'
import { Switch } from '@/components/liquid-glass/controls/Switch'
import { Checkbox } from '@/components/liquid-glass/controls/Checkbox'
import { SplashScreen } from '@/components/SplashScreen'
import { api } from '@/api'
import { detectLanguage, highlightCodeLine } from '@/syntax'
import {
  I18N,
  PRIORITIES,
  STATUSES,
  type AppSnapshot,
  type Issue,
  type IssueComment,
  type IssueStatus,
  type Language,
  type Priority,
} from '@/types'

type SidebarRoute = 'project' | 'projects' | 'inbox' | 'mcp' | 'guide' | 'settings'
type ProjectTab = 'overview' | 'board' | 'issues' | 'sprints' | 'git'
type GitSubTab = 'simulate' | 'recovery' | 'changes' | 'conflicts' | 'checks' | 'history' | 'branches' | 'prs'

function StatusIcon({ status }: { status: IssueStatus }) {
  switch (status) {
    case 'Backlog':
      return <CircleDashed className="size-3.5 text-slate-400" />
    case 'Todo':
      return <Circle className="size-3.5 text-slate-500 dark:text-slate-300" />
    case 'InProgress':
      return <CircleDot className="size-3.5 text-violet-500" />
    case 'InReview':
      return <Eye className="size-3.5 text-sky-500" />
    case 'Done':
      return <CheckCircle2 className="size-3.5 text-emerald-500" />
  }
}

function TagIcon({ label }: { label: string }) {
  const l = label.toLowerCase()
  if (l.includes('bug')) return <Bug className="size-3 text-rose-500" />
  if (l.includes('feat')) return <Rocket className="size-3 text-violet-500" />
  if (l.includes('ui') || l.includes('ux')) return <Palette className="size-3 text-sky-500" />
  if (l.includes('perf')) return <Zap className="size-3 text-amber-500" />
  if (l.includes('sec')) return <Shield className="size-3 text-emerald-500" />
  return <Tag className="size-3 text-indigo-400" />
}

const PRIO_COLOR: Record<Priority, string> = {
  Urgent: 'text-rose-500',
  High: 'text-amber-500',
  Medium: 'text-indigo-500 dark:text-indigo-300',
  Low: 'text-slate-400',
}

export default function App() {
  const [dark, setDark] = useState<boolean>(() => localStorage.getItem('naxios_theme') === 'dark')
  const [lang, setLang] = useState<Language>(() => {
    const stored = localStorage.getItem('naxios_lang')
    return stored === 'En' || stored === 'Fr' || stored === 'De' ? stored : 'Fr'
  })
  const [showSplash, setShowSplash] = useState(true)
  const [snap, setSnap] = useState<AppSnapshot | null>(null)
  const [toast, setToast] = useState<string | null>(null)

  // Navigation
  const [route, setRoute] = useState<SidebarRoute>('project')
  const [tab, setTab] = useState<ProjectTab>('overview')
  const [splitRequest,requestSplit]=useState(0)
  const [gitTab, setGitTab] = useState<GitSubTab>('changes')
  useEffect(()=>{if(gitTab!=='changes'||tab!=='git')requestSplit(0)},[gitTab,tab,snap?.active_project_id])
  const [selectedIssueId, setSelectedIssueId] = useState<string | null>(null)
  const [focusMode, setFocusMode] = useState(false)
  const [boardListMode, setBoardListMode] = useState(false)

  // Filters & drag-and-drop
  const [search, setSearch] = useState('')
  const [prioFilter, setPrioFilter] = useState<Priority | 'All'>('All')
  const [issueScope, setIssueScope] = useState<'sprint' | 'all'>('all')
  const [dragIssueId, setDragIssueId] = useState<string | null>(null)
  const [dragOverCol, setDragOverCol] = useState<IssueStatus | null>(null)

  // Issue detail state
  const [editing, setEditing] = useState(false)
  const [editTitle, setEditTitle] = useState('')
  const [editDesc, setEditDesc] = useState('')
  const [editHours, setEditHours] = useState(4)
  const [newCrit, setNewCrit] = useState('')
  const [newLabel, setNewLabel] = useState('')
  const [comments, setComments] = useState<IssueComment[]>([])
  const [newComment, setNewComment] = useState('')

  // Modals
  const [cmdOpen, setCmdOpen] = useState(false)
  useEffect(()=>{
    if(!cmdOpen)return
    const previous=document.activeElement as HTMLElement
    const id=requestAnimationFrame(()=>document.querySelector<HTMLInputElement>('#nx-palette input')?.focus())
    return ()=>{
      cancelAnimationFrame(id)
      requestAnimationFrame(()=>{if(previous?.isConnected)previous.focus()})
    }
  },[cmdOpen])
  const [cmdQuery, setCmdQuery] = useState('')
  const [newIssueOpen, setNewIssueOpen] = useState(false)
  const [newIssueStatus, setNewIssueStatus] = useState<IssueStatus>('Todo')
  const [niTitle, setNiTitle] = useState('')
  const [niDesc, setNiDesc] = useState('')
  const [niPrio, setNiPrio] = useState<Priority>('Medium')
  const [niHours, setNiHours] = useState(4)

  const [newProjOpen, setNewProjOpen] = useState(false)
  const [npName, setNpName] = useState('')
  const [npKey, setNpKey] = useState('')
  const [npRepo, setNpRepo] = useState('')

  // Git & Sprints & MCP & Guide
  const [repoInput, setRepoInput] = useState('')
  const [commitMsg, setCommitMsg] = useState('')
  const [gitLinkedIssueId, setGitLinkedIssueId] = useState<string>('')
  const [dragGitFile, setDragGitFile] = useState<string | null>(null)
  const [dragBlockPayload, setDragBlockPayload] = useState<{
    path: string
    newLines: number[]
    oldLines: number[]
    label: string
  } | null>(null)
  const [selectedNewLines, setSelectedNewLines] = useState<number[]>([])
  const [selectedOldLines, setSelectedOldLines] = useState<number[]>([])
  const [lastClickedLineIdx, setLastClickedLineIdx] = useState<number | null>(null)
  const [dragOverTaskId, setDragOverTaskId] = useState<string | null>(null)
  const [deleteConfirmIssue, setDeleteConfirmIssue] = useState<Issue | null>(null)
  const [publishOffer, setPublishOffer] = useState<{ projectId: string; ids: string[]; done: number } | null>(null)
  const [publishing, setPublishing] = useState(false)
  const [shippingPr, setShippingPr] = useState(false)
  const [newBranch, setNewBranch] = useState('')
  const [chkName, setChkName] = useState('')
  const [chkCmd, setChkCmd] = useState('')
  const [spName, setSpName] = useState('')
  const [spGoal, setSpGoal] = useState('')
  const [selectedClientId, setSelectedClientId] = useState('claude-code')
  const [guideIdx, setGuideIdx] = useState(0)
  const [tourStep, setTourStep] = useState<number | null>(null)

  const t = I18N[lang]

  useEffect(() => {
    document.documentElement.classList.toggle('dark', dark)
    document.documentElement.dataset.theme = dark ? 'dark' : 'light'
    localStorage.setItem('naxios_theme', dark ? 'dark' : 'light')
  }, [dark])

  useEffect(() => {
    localStorage.setItem('naxios_lang', lang)
  }, [lang])

  // C6: Never depend on commitMsg in loadState so typing does not re-fetch get_state on every keystroke.
  const loadState = useCallback(async () => {
    const s = await api.getState()
    setSnap(s)
    setRepoInput(s.repo_path)
    if (s.repo_status.suggestion) {
      const suggestionMsg = s.repo_status.suggestion.message
      setCommitMsg((prev) => (prev ? prev : suggestionMsg))
    }
  }, [])

  useEffect(() => {
    void loadState()
  }, [loadState])

  // Observe other SQLite connections without running Git or touching form drafts.
  useEffect(() => {
    const projectId = snap?.active_project_id
    if (!projectId) return
    let active = true
    let pending = false
    let revision: number | null = null
    const refresh = async () => {
      if (!active || pending || document.hidden) return
      pending = true
      try {
        const change = await api.planningUpdates(projectId, revision)
        if (!active || !change) return
        revision = change.revision
        const { issues, sprints, activity, approvals, audit_log, mcp_clients } = change
        setSnap((prev) =>
          prev?.active_project_id === projectId
            ? {
                ...prev,
                issues,
                sprints,
                activity,
                approvals: approvals ?? prev.approvals,
                audit_log: audit_log ?? prev.audit_log,
                mcp_clients: mcp_clients ?? prev.mcp_clients,
              }
            : prev,
        )
      } catch (error) {
        console.warn('Could not refresh project activity', error)
      } finally {
        pending = false
      }
    }
    void refresh()
    const timer = window.setInterval(refresh, 3000)
    window.addEventListener('focus', refresh)
    return () => {
      active = false
      window.clearInterval(timer)
      window.removeEventListener('focus', refresh)
    }
  }, [snap?.active_project_id])

  // Clear selected code lines whenever the inspected file changes
  useEffect(() => {
    setSelectedNewLines([])
    setSelectedOldLines([])
    setLastClickedLineIdx(null)
  }, [snap?.current_diff.path])

  const diffSyntax = useMemo(() => {
    const diff = snap?.current_diff
    if (!diff) {
      return { lang: { hljsLang: null, label: 'Text' }, htmlLines: [] as string[] }
    }
    const lang = detectLanguage(diff.path)
    const htmlLines = diff.lines.map((l) =>
      l.kind === 'HunkHeader' ? '' : highlightCodeLine(l.content, lang.hljsLang),
    )
    return { lang, htmlLines }
  }, [snap?.current_diff])

  // Non-blocking auto-refresh of local Git status every 6s while viewing Git tab.
  // Guarded by active flag & project_id so switching projects never overwrites state (H11).
  useEffect(() => {
    if (route !== 'project' || tab !== 'git') return
    const expectedProjectId = snap?.active_project_id
    let active = true
    const id = window.setInterval(() => {
      if (!active || shippingPr || dragGitFile || dragBlockPayload) return
      void api
        .getState()
        .then((next) => {
          if (!active) return
          setSnap((prev) => {
            if (!prev) return next
            if (expectedProjectId && prev.active_project_id !== next.active_project_id) return prev
            const prevSig = JSON.stringify([
              prev.repo_status.branch,
              prev.repo_status.ahead,
              prev.repo_status.behind,
              prev.repo_status.branches,
              prev.repo_status.files,
              prev.branch_committed_files,
              prev.current_diff.path,
              prev.current_diff.additions,
              prev.current_diff.deletions,
              prev.current_diff.lines.length,
              prev.conflicts.length,
              prev.recent_commits.length,
            ])
            const nextSig = JSON.stringify([
              next.repo_status.branch,
              next.repo_status.ahead,
              next.repo_status.behind,
              next.repo_status.branches,
              next.repo_status.files,
              next.branch_committed_files,
              next.current_diff.path,
              next.current_diff.additions,
              next.current_diff.deletions,
              next.current_diff.lines.length,
              next.conflicts.length,
              next.recent_commits.length,
            ])
            return prevSig === nextSig ? prev : next
          })
        })
        .catch(() => {})
    }, 6000)
    return () => {
      active = false
      clearInterval(id)
    }
  }, [route, tab, shippingPr, dragGitFile, dragBlockPayload, snap?.active_project_id])

  // Rate-limit-safe automatic GitHub sync every 90s (cancelled on project switch — C8)
  useEffect(() => {
    if (!snap?.using_real_repo) return
    const expectedProjectId = snap.active_project_id
    let active = true
    const id = window.setInterval(() => {
      if (!active) return
      void api
        .syncGitHubIssues()
        .then(([nextSnap]) => {
          if (active && nextSnap.active_project_id === expectedProjectId) {
            setSnap(nextSnap)
          }
        })
        .catch(() => {})
    }, 90_000)
    return () => {
      active = false
      clearInterval(id)
    }
  }, [snap?.using_real_repo, snap?.active_project_id])

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault()
        setCmdOpen((v) => !v)
      } else if (e.key === 'Escape') {
        setFocusMode(false)
        setTourStep(null)
      }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [])

  useEffect(() => {
    if (!selectedIssueId) {
      setComments([])
      return
    }
    let active = true
    setComments([])
    void api
      .listComments(selectedIssueId)
      .then((list) => {
        if (active) setComments(list)
      })
      .catch(() => {})
    return () => {
      active = false
    }
  }, [selectedIssueId])

  const activeProject = useMemo(
    () => snap?.projects.find((p) => p.id === snap.active_project_id) ?? snap?.projects[0],
    [snap],
  )
  const activeSprint = useMemo(
    () => snap?.sprints.find((s) => s.active) ?? snap?.sprints[0],
    [snap],
  )
  const selectedIssue = useMemo(
    () => snap?.issues.find((i) => i.id === selectedIssueId) ?? null,
    [snap, selectedIssueId],
  )

  const sprintIssues = useMemo(() => {
    if (!snap) return []
    if (!activeSprint) return []
    return snap.issues.filter((i) => i.sprint_id === activeSprint.id)
  }, [snap, activeSprint])

  const filteredIssues = useMemo(() => {
    if (!snap) return []
    const base =
      tab === 'board' || (tab === 'issues' && issueScope === 'sprint')
        ? sprintIssues
        : snap.issues
    const q = search.trim().toLowerCase()
    return base.filter((i) => {
      const okQ = !q || i.title.toLowerCase().includes(q) || i.id.toLowerCase().includes(q)
      const okP = prioFilter === 'All' || i.priority === prioFilter
      return okQ && okP
    })
  }, [snap, sprintIssues, tab, issueScope, search, prioFilter])

  const docs = useMemo(() => {
    if (!snap) return []
    return lang === 'Fr' ? snap.docs_fr : lang === 'De' ? snap.docs_de : snap.docs_en
  }, [snap, lang])

  const tutorialSteps = useMemo(() => {
    if (!snap) return []
    return lang === 'Fr' ? snap.tutorial_fr : lang === 'De' ? snap.tutorial_de : snap.tutorial_en
  }, [snap, lang])

  const notify = (msg: string) => {
    setToast(msg)
    window.setTimeout(() => setToast((cur) => (cur === msg ? null : cur)), 4500)
  }

  const syncTourRoute = (step: number) => {
    switch (step) {
      case 0:
      case 2:
        setRoute('project')
        setTab('overview')
        setSelectedIssueId(null)
        break
      case 1:
        setRoute('projects')
        break
      case 3:
        setRoute('project')
        setTab('sprints')
        setSelectedIssueId(null)
        break
      case 4:
        setRoute('project')
        setTab('board')
        setSelectedIssueId(null)
        break
      case 5:
      case 6:
        setRoute('project')
        setTab('issues')
        if (snap?.issues[0]) setSelectedIssueId(snap.issues[0].id)
        break
      case 7:
        setRoute('project')
        setTab('git')
        setGitTab('changes')
        setSelectedIssueId(null)
        break
      case 8:
        setRoute('project')
        setTab('git')
        setGitTab('checks')
        setSelectedIssueId(null)
        break
      case 9:
        setRoute('mcp')
        break
    }
  }

  const openIssue = (iss: Issue) => {
    setRoute('project')
    setSelectedIssueId(iss.id)
    setEditing(false)
    setEditTitle(iss.title)
    setEditDesc(iss.description)
    setEditHours(iss.estimate_hours)
  }

  if (showSplash) {
    return (
      <>
        <GlassStyles />
        <SplashScreen dark={dark} onDone={() => setShowSplash(false)} />
      </>
    )
  }

  if (!snap) {
    return (
      <div
        className={`flex h-screen items-center justify-center ${
          dark ? 'naxios-bg-dark' : 'naxios-bg-light'
        }`}
      >
        <GlassStyles />
        <span className="text-sm opacity-70">Loading Naxios…</span>
      </div>
    )
  }

  const totalIssues = sprintIssues.length
  const doneIssues = sprintIssues.filter((i) => i.status === 'Done').length
  const pct = totalIssues === 0 ? 0 : Math.round((doneIssues / totalIssues) * 100)
  const remainingHours = sprintIssues
    .filter((i) => i.status !== 'Done')
    .reduce((acc, i) => acc + i.estimate_hours, 0)
  const inProgressIssues = sprintIssues.filter((i) => i.status === 'InProgress')
  const pendingApprovals = snap.approvals.filter((a) => a.status === 'Pending').length

  const nextLang: Language = lang === 'Fr' ? 'De' : lang === 'De' ? 'En' : 'Fr'

  // Soft pastel Liquid Glass palette in Light Mode; unified smoked dark glass (#1c1f2e) in Dark Mode
  const btnPrimary = dark ? 'bg-indigo-500/85 text-white' : 'bg-indigo-400/90 text-white'
  const btnSky = dark ? 'bg-sky-500/85 text-white' : 'bg-sky-400/90 text-white'
  const btnEmerald = dark ? 'bg-emerald-500/85 text-white' : 'bg-emerald-400/90 text-white'
  const btnRose = dark ? 'bg-rose-500/85 text-white' : 'bg-rose-400/90 text-white'
  const btnSurface = dark ? 'bg-[#1c1f2e] text-slate-100' : ''
  const btnSurfaceMat = dark ? ('tinted' as const) : ('clear' as const)
  const inputDarkProps = dark
    ? {
        material: 'tinted' as const,
        optics: { shadow: 0 },
        className: 'w-full shadow-none! bg-[#1c1f2e] text-slate-100',
        inputClassName: 'text-slate-100 placeholder:text-slate-400',
      }
    : {
        material: 'clear' as const,
        optics: { shadow: 0 },
        className: 'w-full shadow-none!',
      }

  // Distraction-free Focus Mode
  if (focusMode && selectedIssue) {
    return (
      <div
        className={`h-screen w-screen overflow-y-auto px-10 py-12 ${
          dark ? 'naxios-bg-dark' : 'naxios-bg-light'
        }`}
      >
        <GlassStyles />
        <div className="mx-auto flex max-w-2xl flex-col gap-6">
          <div className="flex items-center justify-between">
            <GlassBadge>FOCUS MODE</GlassBadge>
            <GlassButton size="sm" material={btnSurfaceMat} className={btnSurface} onClick={() => setFocusMode(false)}>
              Exit Focus Mode
            </GlassButton>
          </div>
          <div>
            <div className="font-mono text-xs opacity-60">{selectedIssue.id}</div>
            <h1 className="mt-1 text-3xl font-bold">{selectedIssue.title}</h1>
            <p className="mt-2 text-sm opacity-80">{selectedIssue.description}</p>
          </div>
          <GlassPanel className="p-5">
            <div className="mb-3 flex items-center justify-between">
              <h2 className="text-sm font-semibold">Acceptance criteria</h2>
              <span className="font-mono text-xs opacity-70">
                {selectedIssue.criteria.filter((c) => c.completed).length} /{' '}
                {selectedIssue.criteria.length}
              </span>
            </div>
            <div className="flex flex-col gap-2.5">
              {selectedIssue.criteria.map((cr) => (
                <label key={cr.id} className="flex cursor-pointer items-center gap-3 text-sm">
                  <Checkbox
                    checked={cr.completed}
                    theme={dark ? 'dark' : 'light'}
                    onChange={() =>
                      void api.toggleCriterion(selectedIssue.id, cr.id).then(setSnap)
                    }
                  />
                  <span className={cr.completed ? 'line-through opacity-55' : ''}>{cr.text}</span>
                </label>
              ))}
            </div>
          </GlassPanel>
          <FocusTools key={snap.active_project_id+selectedIssue.id+snap.repo_path} snap={snap} issue={selectedIssue} refresh={setSnap}/>
          <div className="flex items-center justify-between">
            <span className="flex items-center gap-2 font-mono text-xs opacity-70">
              <GitBranch className="size-3.5" />
              {selectedIssue.branch ?? snap.repo_status.branch}
            </span>
            <GlassButton
              material="tinted"
              className="bg-emerald-500 text-white"
              onClick={() =>
                void api.moveIssue(selectedIssue.id, 'Done').then((s) => {
                  setSnap(s)
                  setFocusMode(false)
                })
              }
            >
              Mark Done
            </GlassButton>
          </div>
        </div>
      </div>
    )
  }

  return (
    <div
      className={`flex h-screen w-screen flex-col overflow-hidden ${
        dark ? 'naxios-bg-dark' : 'naxios-bg-light'
      }`}
    >
      <GlassStyles />

      {/* ===== FULL-WIDTH TOP HEADER (logo + dropdown + sliding GlassTabs + GlassButtonGroup) ===== */}
      <header className="relative z-20 flex h-16 shrink-0 items-center border-b border-black/10 dark:border-white/10">
        {/* Left 86px slot aligned with sidebar rail */}
        <div className="flex w-[86px] shrink-0 items-center justify-center">
          <button
            onClick={() => {
              setRoute('project')
              setTab('overview')
              setSelectedIssueId(null)
            }}
            className="cursor-pointer rounded-full p-1 transition-transform hover:scale-105"
            title="Naxios"
          >
            <img
              src={dark ? '/logo_cube_dark.png' : '/logo_cube_light.png'}
              alt="Naxios"
              className="animate-float-cube size-10 object-contain"
            />
          </button>
        </div>

        {/* Main topbar content */}
        <div className="flex flex-1 items-center justify-between px-6">
          {/* Project Switcher using VERBATIM GlassDropdownMenu (dark-mode smoked glass!) */}
          <GlassDropdownMenu>
            <GlassDropdownMenuTrigger
              className={`gap-2 font-semibold ${btnSurface}`}
            >
              <span>{activeProject?.name ?? 'Panier Futé'}</span>
              <ChevronDown className="size-3.5 opacity-60" />
            </GlassDropdownMenuTrigger>
            <GlassDropdownMenuContent align="start" className="min-w-[230px]">
              {snap.projects.map((p) => (
                <GlassDropdownMenuItem
                  key={p.id}
                  onSelect={() =>
                    void api.selectProject(p.id).then((s) => {
                      setSnap(s)
                      setRepoInput(s.repo_path)
                      setRoute('project')
                      setSelectedIssueId(null)
                      setCommitMsg('')
                      setGitLinkedIssueId(null)
                      setSearch('')
                      setPrioFilter('All')
                      setEditing(false)
                      setComments([])
                      setDeleteConfirmIssue(null)
                    })
                  }
                >
                  <span className="flex w-full items-center justify-between gap-4">
                    <span className={p.id === snap.active_project_id ? 'font-semibold' : ''}>
                      {p.name}
                    </span>
                    <span className="font-mono text-[11px] opacity-60">{p.key}</span>
                  </span>
                </GlassDropdownMenuItem>
              ))}
              <GlassDropdownMenuSeparator />
              <GlassDropdownMenuItem
                onSelect={() => {
                  setRoute('projects')
                  setSelectedIssueId(null)
                }}
              >
                <Folder className="mr-2 inline size-3.5 opacity-70" />
                {t.manageProjects}
              </GlassDropdownMenuItem>
              <GlassDropdownMenuItem onSelect={() => setNewProjOpen(true)}>
                <Plus className="mr-2 inline size-3.5" />
                {t.newProject}
              </GlassDropdownMenuItem>
            </GlassDropdownMenuContent>
          </GlassDropdownMenu>

          {/* Center Navigation using VERBATIM GlassTabs (sliding liquid-glass lens!) */}
          <GlassTabs
            aria-label="Project views"
            value={route === 'project' ? tab : null}
            onValueChange={(v) => {
              setRoute('project')
              setTab(v)
              setSelectedIssueId(null)
            }}
            size="md"
            options={[
              { value: 'overview', label: t.overview },
              { value: 'board', label: t.board },
              { value: 'issues', label: t.issues },
              { value: 'sprints', label: t.sprints },
              { value: 'git', label: t.git },
            ]}
          />

          {/* Right Utility Group — exact same dark glass color as Project Switcher! */}
          <GlassButtonGroup
            size="sm"
            material={btnSurfaceMat}
            className={btnSurface}
          >
            <GlassButtonGroupItem onClick={() => setCmdOpen(true)}>
              <Search className="size-3.5" />
              <span className="ml-1 text-[11px] opacity-75">Ctrl K</span>
            </GlassButtonGroupItem>
            <GlassButtonGroupItem
              aria-label="Tutorial"
              onClick={() => {
                setTourStep(0)
                syncTourRoute(0)
              }}
            >
              <HelpCircle className="size-3.5" />
            </GlassButtonGroupItem>
            <GlassButtonGroupItem onClick={() => setLang(nextLang)}>
              <span className="text-[11px] font-bold">{lang.toUpperCase()}</span>
            </GlassButtonGroupItem>
          </GlassButtonGroup>
        </div>
      </header>

      {/* ===== BODY: CIRCULAR FLOATING LEFT RAIL + SCROLLABLE MAIN WORKSPACE ===== */}
      <div className="flex min-h-0 flex-1">
        {/* Left Floating Rail — REAL vertical Liquid Glass lens + circular icons, NEVER widens on hover */}
        <aside className="flex w-[86px] shrink-0 flex-col items-center justify-between py-6">
          <div />
          <GlassTabs
            aria-label="Workspace navigation"
            orientation="vertical"
            size="lg"
            value={route === 'project' || route === 'settings' ? null : route}
            onValueChange={(v) => {
              setRoute(v as SidebarRoute)
              setSelectedIssueId(null)
            }}
            className="rounded-full! p-1.5"
            options={[
              { value: 'projects', label: '', icon: <Folder className="size-[18px]" />, 'aria-label': t.projects },
              { value: 'inbox', label: '', icon: <Inbox className="size-[18px]" />, 'aria-label': t.inbox },
              { value: 'mcp', label: '', icon: <Plug className="size-[18px]" />, 'aria-label': t.mcp },
              { value: 'guide', label: '', icon: <BookOpen className="size-[18px]" />, 'aria-label': t.guide },
            ]}
          />

          <GlassButton
            aria-label={t.settings}
            title={t.settings}
            material={route === 'settings' ? 'tinted' : btnSurfaceMat}
            className={`size-11 rounded-full! p-0! ${
              route === 'settings' ? btnPrimary : btnSurface
            }`}
            onClick={() => {
              setRoute('settings')
              setSelectedIssueId(null)
            }}
          >
            <Settings className="size-[18px]" />
          </GlassButton>
        </aside>

        {/* Main Scrollable Content */}
        <main className="min-w-0 flex-1 overflow-y-auto px-8 py-6">
          {toast && (
            <div role="status" aria-live="polite">
              <GlassPanel className="mb-4 flex items-center justify-between px-4 py-2.5 text-xs">
                <span>{toast}</span>
                <button
                  aria-label="Dismiss notification"
                  onClick={() => setToast(null)}
                  className="cursor-pointer opacity-70 hover:opacity-100"
                >
                  <X className="size-3.5" />
                </button>
              </GlassPanel>
            </div>
          )}

          {/* ---------- ISSUE DETAIL ---------- */}
          {route === 'project' && selectedIssue ? (
            <div className="grid grid-cols-12 gap-6">
              <div className="col-span-8 flex flex-col gap-5">
                <div className="flex items-center justify-between">
                  <button
                    onClick={() => setSelectedIssueId(null)}
                    className="flex cursor-pointer items-center gap-1.5 text-xs font-semibold opacity-70 hover:opacity-100"
                  >
                    <span>All issues</span>
                    <ChevronRight className="size-3.5" />
                    <span className="font-mono">{selectedIssue.id}</span>
                  </button>
                  <div className="flex items-center gap-2">
                    <GlassButton size="sm" material={btnSurfaceMat} className={btnSurface} onClick={() => setFocusMode(true)}>
                      <Target className="mr-1.5 size-3.5" /> Focus
                    </GlassButton>
                    <GlassButton size="sm" material={btnSurfaceMat} className={btnSurface} onClick={() => setEditing((v) => !v)}>
                      {editing ? 'Cancel' : 'Edit issue'}
                    </GlassButton>
                  </div>
                </div>

                {editing ? (
                  <GlassPanel className="flex flex-col gap-3 p-5">
                    <GlassInput
                      {...inputDarkProps}
                      value={editTitle}
                      onValueChange={setEditTitle}
                      placeholder="Issue title"
                    />
                    <GlassInput
                      {...inputDarkProps}
                      value={editDesc}
                      onValueChange={setEditDesc}
                      placeholder="Description"
                    />
                    <div className="flex items-center justify-between pt-1">
                      <div className="flex items-center gap-2">
                        <span className="text-xs opacity-70">Estimate (h):</span>
                        <GlassButton
                          size="sm"
                          material={btnSurfaceMat}
                          className={btnSurface}
                          onClick={() => setEditHours((h) => Math.max(1, h - 1))}
                        >
                          <Minus className="size-3.5" />
                        </GlassButton>
                        <span className="w-8 text-center font-mono text-sm font-semibold">
                          {editHours}
                        </span>
                        <GlassButton
                          size="sm"
                          material={btnSurfaceMat}
                          className={btnSurface}
                          onClick={() => setEditHours((h) => Math.min(999, h + 1))}
                        >
                          <Plus className="size-3.5" />
                        </GlassButton>
                      </div>
                      <GlassButton
                        material="tinted"
                        className={btnPrimary}
                        size="sm"
                        onClick={() =>
                          void api
                            .updateIssue(selectedIssue.id, editTitle, editDesc, editHours)
                            .then((s) => {
                              setSnap(s)
                              setEditing(false)
                              notify(
                                selectedIssue.github_issue_number
                                  ? `Updated ${selectedIssue.id} & synced to GitHub #${selectedIssue.github_issue_number}`
                                  : `Updated ${selectedIssue.id}`,
                              )
                            })
                        }
                      >
                        Save changes
                      </GlassButton>
                    </div>
                  </GlassPanel>
                ) : (
                  <div className="flex flex-col gap-3">
                    <h1 className="text-2xl font-bold">{selectedIssue.title}</h1>
                    <GlassTabs
                      aria-label="Issue status"
                      size="sm"
                      value={selectedIssue.status}
                      onValueChange={(st) => {
                        const nextStatus = st as IssueStatus
                        setSnap((prev) =>
                          prev
                            ? {
                                ...prev,
                                issues: prev.issues.map((i) =>
                                  i.id === selectedIssue.id ? { ...i, status: nextStatus } : i,
                                ),
                              }
                            : prev,
                        )
                        void api.moveIssue(selectedIssue.id, nextStatus).then(setSnap)
                      }}
                      options={STATUSES.map((st) => ({
                        value: st.id,
                        label: st.label,
                        icon: <StatusIcon status={st.id} />,
                      }))}
                    />
                    <p className="text-sm leading-relaxed opacity-80">
                      {selectedIssue.description || 'No description yet.'}
                    </p>
                  </div>
                )}

                {/* Labels */}
                <GlassPanel className="flex flex-col gap-3 p-4">
                  <div className="text-xs font-semibold opacity-75">Labels</div>
                  <div className="flex flex-wrap items-center gap-2">
                    {selectedIssue.labels.map((lbl) => (
                      <GlassButton
                        key={lbl}
                        size="sm"
                        material={btnSurfaceMat}
                        className={btnSurface}
                        onClick={() =>
                          void api.removeLabel(selectedIssue.id, lbl).then(setSnap)
                        }
                      >
                        <TagIcon label={lbl} />
                        <span className="mx-1.5 text-xs">{lbl}</span>
                        <X className="size-3 opacity-60" />
                      </GlassButton>
                    ))}
                  </div>
                  <div className="flex flex-wrap items-center gap-1.5">
                    <span className="mr-1 text-xs opacity-60">Quick tags:</span>
                    {['bug', 'feat', 'ui', 'perf', 'security'].map((tag) => (
                      <GlassButton
                        key={tag}
                        size="sm"
                        material={btnSurfaceMat}
                        className={btnSurface}
                        onClick={() => void api.addLabel(selectedIssue.id, tag).then(setSnap)}
                      >
                        <TagIcon label={tag} />
                        <span className="ml-1.5 text-xs">{tag}</span>
                      </GlassButton>
                    ))}
                  </div>
                  <form
                    className="flex items-center gap-2"
                    onSubmit={(e) => {
                      e.preventDefault()
                      if (!newLabel.trim()) return
                      void api.addLabel(selectedIssue.id, newLabel).then((s) => {
                        setSnap(s)
                        setNewLabel('')
                      })
                    }}
                  >
                    <div className="flex-1">
                      <GlassInput
                        {...inputDarkProps}
                        value={newLabel}
                        onValueChange={setNewLabel}
                        placeholder="Add custom tag (e.g. hotfix, backend)..."
                      />
                    </div>
                    <GlassButton
                      type="submit"
                      size="sm"
                      material="tinted"
                      className={btnPrimary}
                      aria-label="Add label"
                    >
                      <ArrowRight className="size-4" />
                    </GlassButton>
                  </form>
                </GlassPanel>

                {/* Acceptance Criteria */}
                <GlassPanel className="flex flex-col gap-3 p-4">
                  <div className="flex items-center justify-between">
                    <span className="text-xs font-semibold opacity-75">Acceptance criteria</span>
                    <span className="font-mono text-xs opacity-60">
                      {selectedIssue.criteria.filter((c) => c.completed).length} /{' '}
                      {selectedIssue.criteria.length}
                    </span>
                  </div>
                  <div className="flex flex-col gap-2">
                    {selectedIssue.criteria.map((cr) => (
                      <label key={cr.id} className="flex cursor-pointer items-center gap-3 text-sm">
                        <Checkbox
                          checked={cr.completed}
                          theme={dark ? 'dark' : 'light'}
                          onChange={() =>
                            void api.toggleCriterion(selectedIssue.id, cr.id).then(setSnap)
                          }
                        />
                        <span className={cr.completed ? 'line-through opacity-55' : ''}>
                          {cr.text}
                        </span>
                      </label>
                    ))}
                  </div>
                  <form
                    className="flex items-center gap-2 pt-1"
                    onSubmit={(e) => {
                      e.preventDefault()
                      if (!newCrit.trim()) return
                      void api.addCriterion(selectedIssue.id, newCrit).then((s) => {
                        setSnap(s)
                        setNewCrit('')
                      })
                    }}
                  >
                    <div className="flex-1">
                      <GlassInput
                        {...inputDarkProps}
                        value={newCrit}
                        onValueChange={setNewCrit}
                        placeholder="Add acceptance criterion..."
                      />
                    </div>
                    <GlassButton
                      type="submit"
                      size="sm"
                      material="tinted"
                      className={btnPrimary}
                      aria-label="Add criterion"
                    >
                      <ArrowRight className="size-4" />
                    </GlassButton>
                  </form>
                </GlassPanel>

                {/* Comments */}
                <GlassPanel className="flex flex-col gap-3 p-4">
                  <span className="text-xs font-semibold opacity-75">
                    Comments ({comments.length})
                  </span>
                  {comments.map((cm) => (
                    <div
                      key={cm.id}
                      className="rounded-xl bg-black/5 px-3.5 py-2.5 text-sm dark:bg-white/6"
                    >
                      <div className="mb-1 flex justify-between text-xs opacity-60">
                        <span className="font-semibold">{cm.author}</span>
                        <span className="font-mono">{cm.created_at}</span>
                      </div>
                      <p>{cm.body}</p>
                    </div>
                  ))}
                  <form
                    className="flex items-center gap-2"
                    onSubmit={(e) => {
                      e.preventDefault()
                      if (!newComment.trim()) return
                      void api.addComment(selectedIssue.id, newComment).then((list) => {
                        setComments(list)
                        setNewComment('')
                      })
                    }}
                  >
                    <div className="flex-1">
                      <GlassInput
                        {...inputDarkProps}
                        value={newComment}
                        onValueChange={setNewComment}
                        placeholder="Write a comment..."
                      />
                    </div>
                    <GlassButton
                      type="submit"
                      size="sm"
                      material="tinted"
                      className={btnPrimary}
                      aria-label="Post comment"
                    >
                      <ArrowRight className="size-4" />
                    </GlassButton>
                  </form>
                </GlassPanel>
              </div>

              {/* Properties Card */}
              <div className="col-span-4">
                <GlassPanel className="flex flex-col gap-3 p-5 text-sm">
                  <h2 className="font-semibold">Properties</h2>
                  <div className="flex justify-between">
                    <span className="opacity-60">Priority</span>
                    <span className={`font-semibold ${PRIO_COLOR[selectedIssue.priority]}`}>
                      {selectedIssue.priority}
                    </span>
                  </div>
                  <div className="flex justify-between">
                    <span className="opacity-60">Estimate</span>
                    <span className="font-mono">{selectedIssue.estimate_hours} h</span>
                  </div>
                  <div className="flex items-center justify-between gap-2">
                    <span className="opacity-60">Sprint</span>
                    <span className="flex items-center gap-2">
                      <span>
                        {snap.sprints.find((sp) => sp.id === selectedIssue.sprint_id)?.name ??
                          'Backlog'}
                      </span>
                      {activeSprint && selectedIssue.sprint_id !== activeSprint.id && (
                        <GlassButton
                          size="sm"
                          material="tinted"
                          className={btnPrimary}
                          onClick={() =>
                            void api
                              .assignIssueSprint(selectedIssue.id, activeSprint.id)
                              .then(setSnap)
                          }
                        >
                          + {activeSprint.name}
                        </GlassButton>
                      )}
                    </span>
                  </div>
                  <div className="flex justify-between">
                    <span className="opacity-60">GitHub</span>
                    <span className="font-mono text-xs text-emerald-500">
                      {selectedIssue.github_issue_number
                        ? `GH #${selectedIssue.github_issue_number}`
                        : 'Local only'}
                    </span>
                  </div>
                  <div className="pt-3">
                    <GlassButton
                      size="sm"
                      material="tinted"
                      className={btnRose}
                      onClick={() => setDeleteConfirmIssue(selectedIssue)}
                    >
                      <Trash2 className="mr-1.5 size-3.5" /> Delete issue
                    </GlassButton>
                  </div>
                </GlassPanel>
              </div>
            </div>
          ) : null}

          {/* ---------- OVERVIEW ---------- */}
          {route === 'project' && !selectedIssue && tab === 'overview' && (
            <div className="flex flex-col gap-6">
              <div className="grid grid-cols-12 items-center gap-6">
                {/* Animated SVG Progress Ring */}
                <div className="col-span-5 flex flex-col items-center justify-center gap-4">
                  <div className="relative flex size-56 items-center justify-center">
                    <svg className="size-full -rotate-90" viewBox="0 0 120 120">
                      <circle
                        cx="60"
                        cy="60"
                        r="50"
                        fill="none"
                        stroke="currentColor"
                        strokeWidth="8"
                        className="opacity-10"
                      />
                      <circle
                        cx="60"
                        cy="60"
                        r="50"
                        fill="none"
                        stroke="url(#naxGrad)"
                        strokeWidth="8"
                        strokeLinecap="round"
                        strokeDasharray={314.16}
                        strokeDashoffset={314.16 * (1 - pct / 100)}
                        className="transition-all duration-700"
                      />
                      <defs>
                        <linearGradient id="naxGrad" x1="0%" y1="0%" x2="100%" y2="100%">
                          <stop offset="0%" stopColor="#6366f1" />
                          <stop offset="100%" stopColor="#38bdf8" />
                        </linearGradient>
                      </defs>
                    </svg>
                    <div className="absolute flex flex-col items-center">
                      <span className="text-4xl font-bold">{pct}%</span>
                      <span className="text-xs font-medium opacity-70">{t.sprintHealth}</span>
                      <span className="font-mono text-[11px] opacity-55">
                        {doneIssues} / {totalIssues} done
                      </span>
                    </div>
                  </div>
                  <div className="text-center">
                    <div className="font-mono text-xs opacity-60">
                      {activeSprint?.name ?? 'Sprint 01'} · {activeSprint?.date_range ?? 'Active'}
                    </div>
                    <div className="mt-1 text-lg font-bold">
                      {activeProject?.name ?? 'Naxios'}
                    </div>
                  </div>
                </div>

                {/* 2x2 Liquid Glass Bento Grid */}
                <div className="col-span-7 grid grid-cols-2 gap-4">
                  <GlassPanel className="flex h-44 flex-col justify-between p-5">
                    <div className="flex justify-between text-xs font-semibold opacity-70">
                      <span>{t.sprintHealth}</span>
                      <span className="font-mono">{activeSprint?.date_range}</span>
                    </div>
                    <div className="flex items-baseline gap-2">
                      <span className="text-3xl font-bold">{remainingHours} h</span>
                      <span className="text-xs opacity-60">{t.remaining}</span>
                    </div>
                    <GlassButton size="sm" material={btnSurfaceMat} className={btnSurface} onClick={() => setTab('board')}>
                      {t.board} <ArrowRight className="ml-1.5 size-3.5" />
                    </GlassButton>
                  </GlassPanel>

                  <GlassPanel className="flex h-44 flex-col justify-between p-5">
                    <div className="flex justify-between text-xs font-semibold opacity-70">
                      <span>{t.activeIssues}</span>
                      <span className="font-mono">{inProgressIssues.length}</span>
                    </div>
                    <div className="flex flex-col gap-1">
                      {inProgressIssues.slice(0, 2).map((iss) => (
                        <button
                          key={iss.id}
                          onClick={() => openIssue(iss)}
                          className="flex cursor-pointer items-center justify-between truncate rounded-lg px-2 py-1 text-left text-xs hover:bg-black/5 dark:hover:bg-white/8"
                        >
                          <span className="truncate">{iss.title}</span>
                          <ChevronRight className="size-3 shrink-0 opacity-50" />
                        </button>
                      ))}
                    </div>
                    <GlassButton size="sm" material={btnSurfaceMat} className={btnSurface} onClick={() => setTab('issues')}>
                      {t.issues} <ArrowRight className="ml-1.5 size-3.5" />
                    </GlassButton>
                  </GlassPanel>

                  <GlassPanel className="flex h-44 flex-col justify-between p-5">
                    <div className="flex justify-between text-xs font-semibold opacity-70">
                      <span>{t.workingTree}</span>
                      <span className="font-mono">{snap.repo_status.branch}</span>
                    </div>
                    <div className="text-3xl font-bold">{snap.repo_status.files.length}</div>
                    <GlassButton size="sm" material={btnSurfaceMat} className={btnSurface} onClick={() => setTab('git')}>
                      {t.git} <ArrowRight className="ml-1.5 size-3.5" />
                    </GlassButton>
                  </GlassPanel>

                  <GlassPanel className="flex h-44 flex-col justify-between p-5">
                    <div className="flex justify-between text-xs font-semibold opacity-70">
                      <span>{t.localMcp}</span>
                      <span className="font-semibold text-emerald-500">● {t.online}</span>
                    </div>
                    <div>
                      <div className="text-lg font-bold">
                        {snap.mcp_clients.length} configured clients
                      </div>
                      <div className="text-xs opacity-65">{pendingApprovals} pending approvals</div>
                    </div>
                    <GlassButton size="sm" material={btnSurfaceMat} className={btnSurface} onClick={() => setRoute('mcp')}>
                      {t.mcp} <ArrowRight className="ml-1.5 size-3.5" />
                    </GlassButton>
                  </GlassPanel>
                </div>
              </div>

              {/* Bottom Full-Width Row: Sprint Issues + Recent Activity */}
              <div className="grid grid-cols-12 gap-5">
                <GlassPanel className="col-span-7 flex flex-col gap-3 p-5">
                  <div className="flex items-center justify-between">
                    <h2 className="text-sm font-semibold">
                      {activeSprint?.name ?? 'Sprint'} · {t.issues}
                    </h2>
                    <GlassButton
                      size="sm"
                      material="tinted"
                      className={btnPrimary}
                      onClick={() => {
                        setNewIssueStatus('Todo')
                        setNewIssueOpen(true)
                      }}
                    >
                      <Plus className="mr-1 size-3.5" /> {t.newIssue}
                    </GlassButton>
                  </div>
                  <div className="flex flex-col gap-1">
                    {sprintIssues.length === 0 ? (
                      <div className="py-6 text-center text-xs opacity-55">
                        No issues in {activeSprint?.name ?? 'this sprint'} yet.
                      </div>
                    ) : (
                      sprintIssues.slice(0, 6).map((iss) => (
                        <button
                          key={iss.id}
                          onClick={() => openIssue(iss)}
                          className="flex cursor-pointer items-center gap-3 rounded-xl px-3 py-2 text-left text-sm hover:bg-black/5 dark:hover:bg-white/8"
                        >
                          <StatusIcon status={iss.status} />
                          <span className="font-mono text-xs opacity-55">{iss.id}</span>
                          <span className="flex-1 truncate font-medium">{iss.title}</span>
                          <span className={`text-xs font-medium ${PRIO_COLOR[iss.priority]}`}>
                            {iss.priority}
                          </span>
                          <span className="font-mono text-xs opacity-60">{iss.estimate_hours} h</span>
                        </button>
                      ))
                    )}
                  </div>
                </GlassPanel>

                <GlassPanel className="col-span-5 flex flex-col gap-3 p-5">
                  <div className="flex items-center justify-between">
                    <h2 className="text-sm font-semibold">Recent activity</h2>
                    <GlassButton size="sm" material={btnSurfaceMat} className={btnSurface} onClick={() => setRoute('guide')}>
                      <BookOpen className="mr-1.5 size-3.5" /> {t.guide}
                    </GlassButton>
                  </div>
                  <div className="flex flex-col gap-2.5 text-xs">
                    {snap.activity.slice(0, 6).map((ev) => (
                      <div key={ev.id} className="flex items-start gap-2.5">
                        <span className="mt-1.5 size-1.5 shrink-0 rounded-full bg-indigo-500" />
                        <div>
                          <div className="font-medium">{ev.summary}</div>
                          <div className="opacity-55">
                            {ev.source} · {ev.time_label}
                          </div>
                        </div>
                      </div>
                    ))}
                  </div>
                </GlassPanel>
              </div>
            </div>
          )}

          {/* ---------- BOARD (HTML5 Drag & Drop + GlassInput search + GlassTabs filter) ---------- */}
          {route === 'project' && !selectedIssue && (tab === 'board' || tab === 'issues') && (
            <div className="flex flex-col gap-4">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div className="flex items-center gap-3">
                  <h1 className="text-xl font-bold">
                    {tab === 'board' || issueScope === 'sprint'
                      ? (activeSprint?.name ?? 'Sprint')
                      : t.issues}
                  </h1>
                  <span className="text-xs opacity-60">{filteredIssues.length} issues</span>
                  {tab === 'issues' && (
                    <GlassTabs
                      aria-label="Issue scope"
                      size="sm"
                      value={issueScope}
                      onValueChange={(v) => setIssueScope(v as 'sprint' | 'all')}
                      options={[
                        { value: 'sprint', label: activeSprint?.name ?? 'Active sprint' },
                        { value: 'all', label: 'All issues' },
                      ]}
                    />
                  )}
                </div>
                <div className="flex items-center gap-2">
                  <GlassButton
                    size="sm"
                    material="tinted"
                    className={btnSky}
                    disabled={publishing}
                    onClick={() =>
                      void api
                        .syncGitHubIssues()
                        .then(([s, msg]) => {
                          setSnap(s)
                          notify(msg)
                          const local = s.issues.filter((i) => i.github_issue_number === null)
                          if (local.length > 0) {
                            setPublishOffer({
                              projectId: s.active_project_id,
                              ids: local.map((i) => i.id).sort(),
                              done: local.filter((i) => i.status === 'Done').length,
                            })
                          }
                        })
                        .catch((e) => notify(String(e)))
                    }
                  >
                    <RefreshCw className="mr-1.5 size-3.5" /> {publishing ? 'Sending…' : 'Sync GitHub'}
                  </GlassButton>
                  <GlassButton
                    size="sm"
                    material="tinted"
                    className={btnPrimary}
                    onClick={() => {
                      setNewIssueStatus('Todo')
                      setNewIssueOpen(true)
                    }}
                  >
                    <Plus className="mr-1 size-3.5" /> {t.newIssue}
                  </GlassButton>
                </div>
              </div>

              <div className="flex flex-wrap items-center justify-between gap-3">
                <div className="w-64">
                  <GlassInput
                    {...inputDarkProps}
                    value={search}
                    onValueChange={setSearch}
                    placeholder="Filter issues..."
                    start={<Search className="size-3.5 opacity-60" />}
                  />
                </div>
                <GlassTabs
                  aria-label="Priority filter"
                  size="sm"
                  value={prioFilter}
                  onValueChange={(v) => setPrioFilter(v as Priority | 'All')}
                  options={[
                    { value: 'All', label: 'All' },
                    ...PRIORITIES.map((p) => ({ value: p, label: p })),
                  ]}
                />
                {tab === 'board' && (
                  <GlassButtonGroup size="sm" material={btnSurfaceMat} className={btnSurface}>
                    <GlassButtonGroupItem onClick={() => setBoardListMode(false)}>
                      <LayoutGrid className="size-3.5" />
                    </GlassButtonGroupItem>
                    <GlassButtonGroupItem onClick={() => setBoardListMode(true)}>
                      <List className="size-3.5" />
                    </GlassButtonGroupItem>
                  </GlassButtonGroup>
                )}
              </div>

              {tab === 'issues' || boardListMode ? (
                <GlassPanel className="flex flex-col gap-1 p-3">
                  {filteredIssues.length === 0 ? (
                    <div className="py-8 text-center text-xs opacity-55">
                      No issues found in this view.
                    </div>
                  ) : (
                    filteredIssues.map((iss) => {
                      const spName =
                        snap.sprints.find((sp) => sp.id === iss.sprint_id)?.name ?? 'Backlog'
                      const inActive = activeSprint && iss.sprint_id === activeSprint.id
                      return (
                        <div
                          key={iss.id}
                          className="flex items-center gap-3 rounded-xl px-3.5 py-2.5 text-sm transition-colors hover:bg-black/5 dark:hover:bg-white/8"
                        >
                          <button
                            onClick={() => openIssue(iss)}
                            className="flex flex-1 cursor-pointer items-center gap-4 text-left"
                          >
                            <span className="w-20 font-mono text-xs opacity-60">{iss.id}</span>
                            <span className="flex-1 font-medium">{iss.title}</span>
                            <span className="w-24 truncate font-mono text-[11px] opacity-55">
                              {spName}
                            </span>
                            <span className="flex w-28 items-center gap-1.5 text-xs">
                              <StatusIcon status={iss.status} />
                              {iss.status}
                            </span>
                            <span className={`w-16 text-xs font-medium ${PRIO_COLOR[iss.priority]}`}>
                              {iss.priority}
                            </span>
                            <span className="w-12 text-right font-mono text-xs opacity-60">
                              {iss.estimate_hours} h
                            </span>
                          </button>
                          {activeSprint && !inActive && (
                            <GlassButton
                              size="sm"
                              material={btnSurfaceMat}
                              className={btnSurface}
                              onClick={() =>
                                void api
                                  .assignIssueSprint(iss.id, activeSprint.id)
                                  .then(setSnap)
                              }
                            >
                              + {activeSprint.name}
                            </GlassButton>
                          )}
                        </div>
                      )
                    })
                  )}
                </GlassPanel>
              ) : (
                <div className="grid grid-cols-5 gap-3.5">
                  {STATUSES.map((col) => {
                    const items = filteredIssues.filter((i) => i.status === col.id)
                    const isOver = dragOverCol === col.id
                    return (
                      <div
                        key={col.id}
                        onDragOver={(e) => {
                          e.preventDefault()
                          setDragOverCol(col.id)
                        }}
                        onDragLeave={() => setDragOverCol((cur) => (cur === col.id ? null : cur))}
                        onDrop={(e) => {
                          e.preventDefault()
                          setDragOverCol(null)
                          const droppedId = e.dataTransfer.getData('text/plain') || dragIssueId
                          if (droppedId) {
                            void api.moveIssue(droppedId, col.id).then(setSnap)
                            setDragIssueId(null)
                          }
                        }}
                        className={`flex min-h-[420px] flex-col gap-2.5 rounded-2xl p-2 transition-colors ${
                          isOver ? 'bg-indigo-500/12 ring-1 ring-indigo-500/40' : ''
                        }`}
                      >
                        <div className="flex items-center justify-between px-1 text-xs font-semibold">
                          <span className="flex items-center gap-1.5">
                            <StatusIcon status={col.id} />
                            {col.label}
                          </span>
                          <span className="font-mono opacity-55">{items.length}</span>
                        </div>
                        {items.map((iss) => (
                          <div
                            key={iss.id}
                            draggable
                            onDragStart={(e) => {
                              e.dataTransfer.setData('text/plain', iss.id)
                              e.dataTransfer.effectAllowed = 'move'
                              setDragIssueId(iss.id)
                            }}
                            onDragEnd={() => {
                              setDragIssueId(null)
                              setDragOverCol(null)
                            }}
                            onClick={() => openIssue(iss)}
                            className="cursor-grab active:cursor-grabbing"
                          >
                            <GlassPanel className="flex flex-col gap-2 p-3.5">
                              <div className="flex items-center justify-between">
                                <span className="font-mono text-[11px] opacity-55">{iss.id}</span>
                                {iss.github_issue_number && (
                                  <span className="font-mono text-[10px] text-emerald-500">
                                    GH #{iss.github_issue_number}
                                  </span>
                                )}
                              </div>
                              <div className="text-sm font-semibold leading-snug">{iss.title}</div>
                              {iss.labels.length > 0 && (
                                <div className="flex flex-wrap gap-1">
                                  {iss.labels.slice(0, 3).map((l) => (
                                    <span
                                      key={l}
                                      className="inline-flex items-center gap-1 rounded-md bg-black/6 px-1.5 py-0.5 text-[10px] dark:bg-white/10"
                                    >
                                      <TagIcon label={l} />
                                      {l}
                                    </span>
                                  ))}
                                </div>
                              )}
                              <div className="flex items-center justify-between pt-1 text-[11px]">
                                <span className={`font-medium ${PRIO_COLOR[iss.priority]}`}>
                                  {iss.priority}
                                </span>
                                <span className="font-mono opacity-60">{iss.estimate_hours} h</span>
                              </div>
                            </GlassPanel>
                          </div>
                        ))}
                        <button
                          onClick={() => {
                            setNewIssueStatus(col.id)
                            setNewIssueOpen(true)
                          }}
                          className="flex cursor-pointer items-center gap-1.5 rounded-xl px-2 py-1.5 text-xs opacity-55 hover:bg-black/5 hover:opacity-100 dark:hover:bg-white/8"
                        >
                          <Plus className="size-3.5" /> Add issue
                        </button>
                      </div>
                    )
                  })}
                </div>
              )}
            </div>
          )}

          {/* ---------- SPRINTS ---------- */}
          {route === 'project' && !selectedIssue && tab === 'sprints' && (
            <div className="flex flex-col gap-5">
              <GlassPanel className="flex items-center gap-3 p-4">
                <div className="w-56">
                  <GlassInput {...inputDarkProps} value={spName} onValueChange={setSpName} placeholder="Sprint name" />
                </div>
                <div className="flex-1">
                  <GlassInput {...inputDarkProps} value={spGoal} onValueChange={setSpGoal} placeholder="Sprint goal" />
                </div>
                <GlassButton
                  size="sm"
                  material="tinted"
                  className={btnPrimary}
                  onClick={() =>
                    void api.createSprint(spName, spGoal).then((s) => {
                      setSnap(s)
                      setSpName('')
                      setSpGoal('')
                    })
                  }
                >
                  <Plus className="mr-1 size-3.5" /> Create sprint
                </GlassButton>
              </GlassPanel>
              <div className="grid grid-cols-2 gap-4">
                {snap.sprints.map((sp) => {
                  const items = snap.issues.filter(i => i.sprint_id === sp.id)
                  const completed = items.filter(i => i.status === 'Done').length
                  const running = items.filter(i => i.status === 'InProgress').length
                  const review = items.filter(i => i.status === 'InReview').length
                  return (
                  <GlassPanel key={sp.id} className="flex items-center justify-between gap-3 p-5">
                    <div className="min-w-0">
                      <div className="truncate font-semibold">{sp.name}</div>
                      <div className="truncate text-xs opacity-65">{sp.goal}</div>
                      <div className="mt-2 flex flex-wrap gap-x-3 gap-y-1 text-xs">
                        <span className="font-medium text-indigo-700 dark:text-indigo-300">{running} in progress</span>
                        <span>{review} in review</span>
                        <span>{completed}/{items.length} done</span>
                      </div>
                    </div>
                    <div className="flex shrink-0 items-center gap-2">
                      {sp.active ? (
                        <GlassBadge>Active</GlassBadge>
                      ) : (
                        <GlassButton
                          size="sm"
                          material={btnSurfaceMat}
                          className={btnSurface}
                          onClick={() => void api.activateSprint(sp.id).then(setSnap)}
                        >
                          Set active
                        </GlassButton>
                      )}
                      <GlassButton
                        size="sm"
                        material="tinted"
                        className={btnRose}
                        aria-label={`Delete sprint ${sp.name}`}
                        onClick={() =>
                          void api
                            .deleteSprint(sp.id)
                            .then((s) => {
                              setSnap(s)
                              notify(`Deleted sprint "${sp.name}" (issues moved to Backlog)`)
                            })
                            .catch((e) => notify(String(e)))
                        }
                      >
                        <Trash2 className="size-3.5" />
                      </GlassButton>
                    </div>
                  </GlassPanel>
                  )
                })}
              </div>
            </div>
          )}

          {/* ---------- GIT WORKSPACE ---------- */}
          {route === 'project' && !selectedIssue && tab === 'git' && (
            <div className="flex flex-col gap-4">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <GlassTabs
                  aria-label="Git sections"
                  size="sm"
                  value={gitTab}
                  onValueChange={(v) => {
                    const next = v as GitSubTab
                    setGitTab(next)
                    if (next === 'prs') {
                      void api.refreshPullRequests().then(setSnap)
                    }
                  }}
                  options={[
                    { value: 'changes', label: `Changes (${snap.repo_status.files.length})` },
                    { value: 'conflicts', label: `Conflicts (${snap.conflicts.length})` },
                    { value: 'checks', label: `Checks (${snap.pre_push_checks.length})` },
                    { value: 'history', label: 'History' },
                    { value: 'simulate', label: 'Simulate' },
                    { value: 'recovery', label: 'Recovery' },
                    { value: 'branches', label: 'Branches' },
                    { value: 'prs', label: 'Pull Requests' },
                  ]}
                />
                <div className="flex items-center gap-2">
                  <GlassButton
                    size="sm"
                    material="tinted"
                    className={btnSky}
                    onClick={() =>
                      void api
                        .gitFetch()
                        .then(([s, m]) => {
                          setSnap(s)
                          notify(m)
                        })
                        .catch((e) => notify(String(e)))
                    }
                  >
                    Fetch
                  </GlassButton>
                  <GlassButton
                    size="sm"
                    material="tinted"
                    className={btnEmerald}
                    onClick={() =>
                      void api
                        .gitPush()
                        .then(([s, m]) => {
                          setSnap(s)
                          notify(m)
                        })
                        .catch((e) => notify(String(e)))
                    }
                  >
                    Push
                  </GlassButton>
                </div>
              </div>

              <GlassPanel className="flex items-center gap-3 p-3.5">
                <div className="flex-1">
                  <GlassInput
                    {...inputDarkProps}
                    value={repoInput}
                    onValueChange={setRepoInput}
                    placeholder="Local Git repository path (e.g. C:\Users\...\MyRepo)"
                  />
                </div>
                <GlassButton
                  size="sm"
                  material="tinted"
                  className={btnPrimary}
                  onClick={() => void api.attachRepo(repoInput).then(setSnap)}
                >
                  Attach repo
                </GlassButton>
              </GlassPanel>

              {gitTab === 'changes' && (() => {
                const openIssues = [
                  ...sprintIssues.filter((i) => i.status !== 'Done'),
                  ...snap.issues.filter(
                    (i) =>
                      i.status !== 'Done' &&
                      (!activeSprint || i.sprint_id !== activeSprint.id),
                  ),
                ]
                const linkedIssue =
                  openIssues.find((i) => i.id === gitLinkedIssueId) ?? openIssues[0] ?? null
                const targetBranch = linkedIssue?.branch ?? null
                const onTargetBranch =
                  targetBranch != null && snap.repo_status.branch === targetBranch
                const onFeatureBranch =
                  snap.repo_status.branch !== 'main' && snap.repo_status.branch !== 'master'
                const stagedFiles = snap.repo_status.files.filter((f) => f.staged)
                const unstagedFiles = snap.repo_status.files.filter((f) => !f.staged)

                return (
                <div className="flex flex-col gap-4">
                  {snap.using_real_repo && <Groups split={splitRequest} key={snap.active_project_id+snap.repo_path} snap={snap} onRefresh={()=>void api.getState().then(setSnap)} onStage={(title,id)=>{
                    setGitLinkedIssueId(id)
                    setCommitMsg(title)
                    void api.getState().then(setSnap)
                    notify('Group staged on the current branch. Review before committing.')
                  }}/>}
                  {/* Active Branch + Task Branches Drop Zone (drag any changed file onto a task branch!) */}
                  <GlassPanel className="flex flex-col gap-3 p-4">
                    <div className="flex flex-wrap items-center justify-between gap-3">
                      <div className="flex flex-wrap items-center gap-2.5">
                        <span className="flex items-center gap-1.5 rounded-xl bg-indigo-500/15 px-3 py-1 font-mono text-xs font-semibold text-indigo-600 dark:text-indigo-300">
                          <GitBranch className="size-3.5" />
                          Current branch: {snap.repo_status.branch}
                        </span>
                        {snap.repo_status.ahead > 0 && (
                          <span className="font-mono text-xs text-emerald-600 dark:text-emerald-400">
                            ↑ {snap.repo_status.ahead} ahead
                          </span>
                        )}
                      </div>

                      <div className="flex flex-wrap items-center gap-2">
                        {targetBranch && !onTargetBranch && (
                          <GlassButton
                            size="sm"
                            material="tinted"
                            className={btnSky}
                            onClick={() =>
                              void api
                                .switchBranch(targetBranch)
                                .then(([s, m]) => {
                                  setSnap(s)
                                  notify(m)
                                })
                                .catch(() =>
                                  void api
                                    .createBranch(targetBranch)
                                    .then(([s, m]) => {
                                      setSnap(s)
                                      notify(m)
                                    })
                                    .catch((err) => notify(String(err))),
                                )
                            }
                          >
                            <GitBranch className="mr-1.5 size-3.5" /> Checkout {targetBranch}
                          </GlassButton>
                        )}
                        {linkedIssue && (
                          <GlassButton
                            size="sm"
                            material="tinted"
                            className={btnEmerald}
                            disabled={shippingPr || !onFeatureBranch || (targetBranch != null && !onTargetBranch)}
                            onClick={() => {
                              setShippingPr(true)
                              void api
                                .shipIssuePr(linkedIssue.id)
                                .then(([s, m]) => {
                                  setSnap(s)
                                  notify(m)
                                })
                                .catch((e) => {
                                  const msg = String(e)
                                  notify(msg)
                                  if (msg.toLowerCase().includes('conflict')) {
                                    void api.getState().then((s) => {
                                      setSnap(s)
                                      if (s.conflicts.length > 0) setGitTab('conflicts')
                                    })
                                  }
                                })
                                .finally(() => setShippingPr(false))
                            }}
                          >
                            <Rocket className="mr-1.5 size-3.5" />
                            {shippingPr
                              ? 'Shipping PR...'
                              : onFeatureBranch
                                ? 'Ship PR & Close Issue'
                                : 'Checkout task branch to Ship PR'}
                          </GlassButton>
                        )}
                      </div>
                    </div>

                    {/* Droppable Task Branch Cards */}
                    {openIssues.length > 0 && (
                      <div className="flex flex-col gap-1.5">
                        <span className="text-[11px] font-semibold opacity-60">
                          Task branches — click to select, or drag &amp; drop a file or selected code lines onto a task branch:
                        </span>
                        <div className="flex flex-wrap gap-2">
                          {openIssues.slice(0, 6).map((iss) => {
                            const isSelected = linkedIssue?.id === iss.id
                            const isOver = dragOverTaskId === iss.id
                            const br =
                              iss.branch ??
                              `feat/${iss.github_issue_number ?? iss.id.toLowerCase()}`
                            const isCheckedOut = snap.repo_status.branch === br
                            return (
                              <div
                                key={iss.id}
                                onDragOver={(e) => {
                                  e.preventDefault()
                                  setDragOverTaskId(iss.id)
                                }}
                                onDragLeave={() =>
                                  setDragOverTaskId((cur) => (cur === iss.id ? null : cur))
                                }
                                onDrop={(e) => {
                                  e.preventDefault()
                                  setDragOverTaskId(null)
                                  const ref = iss.github_issue_number
                                    ? ` (#${iss.github_issue_number})`
                                    : ` (${iss.id})`
                                  if (dragBlockPayload) {
                                    const payload = dragBlockPayload
                                    setDragBlockPayload(null)
                                    setGitLinkedIssueId(iss.id)
                                    setCommitMsg(`feat: ${iss.title}${ref}`)
                                    void api
                                      .moveBlocksToIssueBranch(
                                        payload.path,
                                        iss.id,
                                        payload.newLines,
                                        payload.oldLines,
                                      )
                                      .then(([s, m]) => {
                                        setSnap(s)
                                        setSelectedNewLines([])
                                        setSelectedOldLines([])
                                        notify(m)
                                      })
                                      .catch((err) => notify(String(err)))
                                    return
                                  }
                                  const droppedPath =
                                    e.dataTransfer.getData('text/plain') || dragGitFile
                                  if (!droppedPath) return
                                  setDragGitFile(null)
                                  setGitLinkedIssueId(iss.id)
                                  setCommitMsg(`feat: ${iss.title}${ref}`)
                                  void api
                                    .moveFileToIssueBranch(droppedPath, iss.id)
                                    .then(([s, m]) => {
                                      setSnap(s)
                                      notify(m)
                                    })
                                    .catch((err) => notify(String(err)))
                                }}
                                onClick={() => {
                                  setGitLinkedIssueId(iss.id)
                                  const ref = iss.github_issue_number
                                    ? ` (#${iss.github_issue_number})`
                                    : ` (${iss.id})`
                                  setCommitMsg(`feat: ${iss.title}${ref}`)
                                }}
                                className={`flex cursor-pointer flex-col gap-0.5 rounded-xl px-3 py-2 text-xs transition-all ${
                                  isOver
                                    ? 'bg-emerald-500/20 ring-2 ring-emerald-400'
                                    : isSelected
                                      ? 'bg-indigo-500/15 ring-1 ring-indigo-400/60'
                                      : 'bg-black/5 hover:bg-black/8 dark:bg-white/6 dark:hover:bg-white/10'
                                }`}
                              >
                                <div className="flex items-center gap-2">
                                  <span className="font-mono text-[10px] opacity-65">{iss.id}</span>
                                  <span className="max-w-[180px] truncate font-semibold">
                                    {iss.title}
                                  </span>
                                  {isCheckedOut && (
                                    <span className="rounded bg-emerald-500/20 px-1.5 py-0.5 font-mono text-[9px] text-emerald-600 dark:text-emerald-300">
                                      ACTIVE
                                    </span>
                                  )}
                                </div>
                                <span className="flex items-center gap-1 font-mono text-[10px] opacity-60">
                                  <GitBranch className="size-2.5" />
                                  {br}
                                </span>
                              </div>
                            )
                          })}
                        </div>
                      </div>
                    )}

                    {linkedIssue && linkedIssue.criteria.length > 0 && (
                      <div className="flex flex-col gap-1.5 border-t border-black/8 pt-2.5 dark:border-white/10">
                        <div className="flex items-center justify-between text-[11px] font-semibold opacity-65">
                          <span>Acceptance criteria for {linkedIssue.id}</span>
                          <span className="font-mono">
                            {linkedIssue.criteria.filter((c) => c.completed).length} /{' '}
                            {linkedIssue.criteria.length}
                          </span>
                        </div>
                        <div className="flex flex-wrap gap-x-5 gap-y-1.5">
                          {linkedIssue.criteria.map((cr) => (
                            <label
                              key={cr.id}
                              className="flex cursor-pointer items-center gap-2 text-xs"
                            >
                              <Checkbox
                                size="sm"
                                checked={cr.completed}
                                theme={dark ? 'dark' : 'light'}
                                onChange={() =>
                                  void api.toggleCriterion(linkedIssue.id, cr.id).then(setSnap)
                                }
                              />
                              <span className={cr.completed ? 'line-through opacity-55' : ''}>
                                {cr.text}
                              </span>
                            </label>
                          ))}
                        </div>
                      </div>
                    )}
                  </GlassPanel>

                <div className="grid grid-cols-12 gap-4">
                  <GlassPanel className="col-span-4 flex flex-col gap-3 p-4">
                    {/* STAGED FOR COMMIT */}
                    <div className="flex flex-col gap-1.5">
                      <div className="flex items-center justify-between text-xs font-semibold">
                        <span className="text-emerald-600 dark:text-emerald-400">
                          Staged for Commit ({stagedFiles.length})
                        </span>
                        <span className="font-mono text-[10px] opacity-55">Auto 6s</span>
                      </div>
                      {stagedFiles.length === 0 ? (
                        <div className="rounded-xl bg-black/4 px-3 py-2 text-[11px] opacity-55 dark:bg-white/5">
                          No staged files yet — click + or drop a file on a task branch.
                        </div>
                      ) : (
                        stagedFiles.map((f) => (
                          <div
                            key={`st-${f.path}`}
                            className={`flex items-center justify-between rounded-xl px-2.5 py-2 text-xs ${
                              snap.selected_diff_file === f.path
                                ? 'bg-emerald-500/18'
                                : 'bg-emerald-500/8 hover:bg-emerald-500/14'
                            }`}
                          >
                            <button
                              onClick={() => void api.selectDiffFile(f.path).then(setSnap)}
                              className="flex-1 cursor-pointer truncate text-left font-mono"
                            >
                              {f.file_name}
                            </button>
                            <button
                              title="Unstage"
                              onClick={() => void api.unstageFile(f.path).then(setSnap).catch(e => notify(String(e)))}
                              className="ml-2 cursor-pointer rounded-md px-1.5 py-0.5 font-mono hover:bg-black/10 dark:hover:bg-white/15"
                            >
                              −
                            </button>
                          </div>
                        ))
                      )}
                    </div>

                    {/* UNSTAGED CHANGES (DRAGGABLE!) */}
                    <div className="flex flex-col gap-1.5">
                      <div className="text-xs font-semibold opacity-70">
                        Unstaged Changes ({unstagedFiles.length})
                      </div>
                      {unstagedFiles.length === 0 ? (
                        <div className="py-2 text-[11px] opacity-50">No unstaged files.</div>
                      ) : (
                        unstagedFiles.map((f) => (
                          <div
                            key={`un-${f.path}`}
                            draggable
                            onDragStart={(e) => {
                              e.dataTransfer.setData('text/plain', f.path)
                              e.dataTransfer.effectAllowed = 'move'
                              setDragGitFile(f.path)
                            }}
                            onDragEnd={() => {
                              setDragGitFile(null)
                              setDragOverTaskId(null)
                            }}
                            className={`flex cursor-grab items-center justify-between rounded-xl px-2.5 py-2 text-xs active:cursor-grabbing ${
                              snap.selected_diff_file === f.path
                                ? 'bg-black/8 dark:bg-white/12'
                                : 'hover:bg-black/4 dark:hover:bg-white/6'
                            }`}
                          >
                            <button
                              onClick={() => void api.selectDiffFile(f.path).then(setSnap)}
                              className="flex-1 cursor-pointer truncate text-left font-mono"
                            >
                              {f.file_name}
                            </button>
                            <button
                              title="Stage file"
                              onClick={() => void api.stageFile(f.path).then(setSnap).catch(e => notify(String(e)))}
                              className="ml-2 cursor-pointer rounded-md px-1.5 py-0.5 font-mono hover:bg-black/10 dark:hover:bg-white/15"
                            >
                              +
                            </button>
                          </div>
                        ))
                      )}
                    </div>

                    {/* COMMITTED ON THIS BRANCH (visible after Commit, ready for Push / Ship PR!) */}
                    {snap.branch_committed_files.length > 0 && (
                      <div className="flex flex-col gap-1 border-t border-black/10 pt-2.5 dark:border-white/10">
                        <div className="text-xs font-semibold text-sky-600 dark:text-sky-400">
                          Committed on {snap.repo_status.branch} ({snap.branch_committed_files.length})
                        </div>
                        {snap.branch_committed_files.map((line, i) => (
                          <div
                            key={i}
                            className="truncate rounded-lg bg-sky-500/10 px-2.5 py-1 font-mono text-[11px]"
                          >
                            {line}
                          </div>
                        ))}
                      </div>
                    )}

                    <div className="mt-1 flex flex-col gap-2 border-t border-black/10 pt-3 dark:border-white/10">
                      <GlassInput
                        {...inputDarkProps}
                        value={commitMsg}
                        onValueChange={setCommitMsg}
                        placeholder="Commit message..."
                      />
                      <GlassButton
                        size="sm"
                        material="tinted"
                        className={btnPrimary}
                        onClick={() =>
                          void api
                            .commitChanges(commitMsg)
                            .then(([s, m]) => {
                              setSnap(s)
                              setCommitMsg('')
                              notify(m)
                            })
                            .catch((e) => notify(String(e)))
                        }
                      >
                        Commit staged ({stagedFiles.length})
                      </GlassButton>
                    </div>
                  </GlassPanel>

                  <GlassPanel className="col-span-8 flex flex-col gap-3 p-4">
                    {(() => {
                      const diff = snap.current_diff
                      const selNewSet = new Set(selectedNewLines)
                      const selOldSet = new Set(selectedOldLines)
                      const totalSelected = selectedNewLines.length + selectedOldLines.length
                      const canSelectFile =
                        snap.using_real_repo &&
                        diff.path !== 'Working tree clean' &&
                        diff.path !== 'No Git repository linked' &&
                        diff.lines.some((l) => l.kind === 'Addition' || l.kind === 'Deletion')

                      const handleLineClick = (
                        e: React.MouseEvent,
                        idx: number,
                        kind: string,
                        newLine: number | null,
                        oldLine: number | null,
                      ) => {
                        if (!canSelectFile) return
                        if (kind !== 'Addition' && kind !== 'Deletion') return
                        const isShift = e.shiftKey && lastClickedLineIdx !== null
                        const isCtrl = e.ctrlKey || e.metaKey

                        if (isShift) {
                          const start = Math.min(lastClickedLineIdx, idx)
                          const end = Math.max(lastClickedLineIdx, idx)
                          const rangeNew: number[] = []
                          const rangeOld: number[] = []
                          for (let i = start; i <= end; i++) {
                            const row = diff.lines[i]
                            if (row.kind === 'Addition' && row.new_line != null) {
                              rangeNew.push(row.new_line)
                            } else if (row.kind === 'Deletion' && row.old_line != null) {
                              rangeOld.push(row.old_line)
                            }
                          }
                          if (isCtrl) {
                            setSelectedNewLines((prev) => Array.from(new Set([...prev, ...rangeNew])))
                            setSelectedOldLines((prev) => Array.from(new Set([...prev, ...rangeOld])))
                          } else {
                            setSelectedNewLines(rangeNew)
                            setSelectedOldLines(rangeOld)
                          }
                          return
                        }

                        if (isCtrl) {
                          if (kind === 'Addition' && newLine != null) {
                            setSelectedNewLines((prev) =>
                              prev.includes(newLine)
                                ? prev.filter((n) => n !== newLine)
                                : [...prev, newLine],
                            )
                          } else if (kind === 'Deletion' && oldLine != null) {
                            setSelectedOldLines((prev) =>
                              prev.includes(oldLine)
                                ? prev.filter((o) => o !== oldLine)
                                : [...prev, oldLine],
                            )
                          }
                          setLastClickedLineIdx(idx)
                          return
                        }

                        // Plain click: select single line (or deselect if it's the only selected line)
                        if (kind === 'Addition' && newLine != null) {
                          const alreadyOnly =
                            selectedNewLines.length === 1 &&
                            selectedOldLines.length === 0 &&
                            selectedNewLines[0] === newLine
                          setSelectedNewLines(alreadyOnly ? [] : [newLine])
                          setSelectedOldLines([])
                        } else if (kind === 'Deletion' && oldLine != null) {
                          const alreadyOnly =
                            selectedOldLines.length === 1 &&
                            selectedNewLines.length === 0 &&
                            selectedOldLines[0] === oldLine
                          setSelectedOldLines(alreadyOnly ? [] : [oldLine])
                          setSelectedNewLines([])
                        }
                        setLastClickedLineIdx(idx)
                      }

                      const selectAllLines = () => {
                        const nl: number[] = []
                        const ol: number[] = []
                        for (const l of diff.lines) {
                          if (l.kind === 'Addition' && l.new_line != null) nl.push(l.new_line)
                          else if (l.kind === 'Deletion' && l.old_line != null) ol.push(l.old_line)
                        }
                        setSelectedNewLines(nl)
                        setSelectedOldLines(ol)
                      }

                      return (
                        <>
                          {/* IDE Editor Header */}
                          <div className="flex flex-wrap items-center justify-between gap-2">
                            <div className="flex items-center gap-2 font-mono text-xs">
                              <Code2 className="size-3.5 opacity-65" />
                              <span className="font-semibold">{diff.path}</span>
                              <span className="rounded-md bg-indigo-500/15 px-1.5 py-0.5 text-[10px] font-semibold text-indigo-600 dark:text-indigo-300">
                                {diffSyntax.lang.label}
                              </span>
                              <span className="text-emerald-500">+{diff.additions}</span>
                              <span className="text-rose-500">-{diff.deletions}</span>
                            </div>
                            <div className="flex flex-wrap items-center gap-1.5">
                              {canSelectFile && (
                                <>
                                  <span className="hidden text-[10px] opacity-55 xl:inline">
                                    Click · Shift+Click range · Ctrl+Click multi
                                  </span>
                                  <button
                                    type="button"
                                    onClick={selectAllLines}
                                    className="cursor-pointer rounded-lg px-2 py-1 text-[11px] opacity-75 hover:bg-black/6 hover:opacity-100 dark:hover:bg-white/10"
                                  >
                                    Select all
                                  </button>
                                  {totalSelected > 0 && (
                                    <button
                                      type="button"
                                      onClick={() => {
                                        setSelectedNewLines([])
                                        setSelectedOldLines([])
                                        setLastClickedLineIdx(null)
                                      }}
                                      className="cursor-pointer rounded-lg px-2 py-1 text-[11px] opacity-75 hover:bg-black/6 hover:opacity-100 dark:hover:bg-white/10"
                                    >
                                      Clear
                                    </button>
                                  )}
                                </>
                              )}
                            </div>
                          </div>

                          {/* Selection action bar: Drag selected lines to Task Branch OR Stage selected */}
                          {canSelectFile && totalSelected > 0 && (
                            <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl bg-indigo-500/14 px-3 py-2 text-xs">
                              <div
                                draggable
                                onDragStart={(e) => {
                                  e.dataTransfer.setData('text/plain', diff.path)
                                  e.dataTransfer.effectAllowed = 'move'
                                  setDragBlockPayload({
                                    path: diff.path,
                                    newLines: selectedNewLines,
                                    oldLines: selectedOldLines,
                                    label: `${totalSelected} selected line(s)`,
                                  })
                                }}
                                onDragEnd={() => {
                                  setDragBlockPayload(null)
                                  setDragOverTaskId(null)
                                }}
                                className="flex cursor-grab items-center gap-1.5 rounded-lg bg-indigo-500/22 px-2.5 py-1 font-semibold text-indigo-700 active:cursor-grabbing dark:text-indigo-200"
                              >
                                <GripVertical className="size-3.5" />
                                Drag {totalSelected} selected line(s) → Task Branch
                              </div>
                              <GlassButton
                                size="sm"
                                material="tinted"
                                className={btnEmerald}
                                onClick={() =>
                                  void api
                                    .stageCodeBlocks(
                                      diff.path,
                                      selectedNewLines,
                                      selectedOldLines,
                                    )
                                    .then(([s, m]) => {
                                      setSnap(s)
                                      setSelectedNewLines([])
                                      setSelectedOldLines([])
                                      setLastClickedLineIdx(null)
                                      notify(m)
                                    })
                                    .catch((e) => {
                                  const msg = String(e)
                                  notify(msg)
                                  if (msg.toLowerCase().includes('conflict')) {
                                    void api.getState().then((s) => {
                                      setSnap(s)
                                      if (s.conflicts.length > 0) setGitTab('conflicts')
                                    })
                                  }
                                })
                                }
                              >
                                Stage selected ({totalSelected})
                              </GlassButton>
                            </div>
                          )}

                          {/* Continuous IDE-Style Code Viewer with Syntax Highlighting */}
                          <div className="naxios-code max-h-[560px] select-none overflow-auto rounded-xl bg-[#f8f9fc] py-2 font-mono text-[12.5px] leading-[1.6] dark:bg-[#0f111a]">
                            {diff.lines.length === 0 ? (
                              <div className="px-4 py-8 text-center font-sans text-xs opacity-55">
                                Select a modified or untracked file to inspect and select code lines.
                              </div>
                            ) : (
                              diff.lines.map((l, idx) => {
                                if (l.kind === 'HunkHeader') {
                                  return (
                                    <div
                                      key={idx}
                                      className="my-1 bg-sky-500/10 px-3 py-0.5 text-[11px] text-sky-600 dark:text-sky-400"
                                    >
                                      {l.content}
                                    </div>
                                  )
                                }
                                const isAdd = l.kind === 'Addition'
                                const isDel = l.kind === 'Deletion'
                                const selectable = canSelectFile && (isAdd || isDel)
                                const isSelected =
                                  (isAdd && l.new_line != null && selNewSet.has(l.new_line)) ||
                                  (isDel && l.old_line != null && selOldSet.has(l.old_line))

                                return (
                                  <div
                                    key={idx}
                                    draggable={isSelected}
                                    onDragStart={(e) => {
                                      if (!isSelected) return
                                      e.dataTransfer.setData('text/plain', diff.path)
                                      e.dataTransfer.effectAllowed = 'move'
                                      setDragBlockPayload({
                                        path: diff.path,
                                        newLines: selectedNewLines,
                                        oldLines: selectedOldLines,
                                        label: `${totalSelected} selected line(s)`,
                                      })
                                    }}
                                    onDragEnd={() => {
                                      setDragBlockPayload(null)
                                      setDragOverTaskId(null)
                                    }}
                                    onClick={(e) =>
                                      handleLineClick(e, idx, l.kind, l.new_line, l.old_line)
                                    }
                                    className={`flex items-baseline border-l-2 px-2 transition-colors ${
                                      isSelected
                                        ? 'cursor-grab border-indigo-500 bg-indigo-500/22 active:cursor-grabbing dark:bg-indigo-500/28'
                                        : isAdd
                                          ? 'cursor-pointer border-emerald-500/65 bg-emerald-500/[0.06] hover:bg-indigo-500/10 dark:bg-emerald-500/[0.08] dark:hover:bg-indigo-500/14'
                                          : isDel
                                            ? 'cursor-pointer border-rose-500/65 bg-rose-500/[0.06] hover:bg-indigo-500/10 dark:bg-rose-500/[0.08] dark:hover:bg-indigo-500/14'
                                            : 'border-transparent opacity-75'
                                    }`}
                                  >
                                    <span className="w-10 shrink-0 pr-3 text-right text-[11px] opacity-40">
                                      {l.new_line ?? l.old_line ?? ''}
                                    </span>
                                    <span
                                      className={`w-4 shrink-0 text-center text-[11px] font-bold ${
                                        isSelected
                                          ? 'text-indigo-500 dark:text-indigo-300'
                                          : isAdd
                                            ? 'text-emerald-500'
                                            : isDel
                                              ? 'text-rose-500'
                                              : 'opacity-30'
                                      }`}
                                    >
                                      {isAdd ? '+' : isDel ? '-' : ' '}
                                    </span>
                                    <span
                                      className="whitespace-pre pr-4"
                                      dangerouslySetInnerHTML={{
                                        __html: diffSyntax.htmlLines[idx] ?? '',
                                      }}
                                    />
                                  </div>
                                )
                              })
                            )}
                          </div>
                        </>
                      )
                    })()}
                  </GlassPanel>
                </div>
                </div>
                )
              })()}

              {gitTab === 'conflicts' && (
                <GlassPanel className="flex flex-col gap-4 p-5">
                  <div className="flex flex-wrap items-center justify-between gap-3">
                    <div>
                      <div className="text-sm font-semibold">Merge Conflict Resolver</div>
                      <div className="text-xs opacity-65">
                        Branch: <span className="font-mono">{snap.repo_status.branch}</span> — sync with{' '}
                        <span className="font-mono">origin/main</span> to detect and resolve conflicts locally.
                      </div>
                    </div>
                    <div className="flex items-center gap-2">
                      {snap.repo_status.branch !== 'main' &&
                        snap.repo_status.branch !== 'master' && (
                          <GlassButton
                            size="sm"
                            material="tinted"
                            className={btnSky}
                            onClick={() =>
                              void api
                                .mergeFromMain()
                                .then(([s, m]) => {
                                  setSnap(s)
                                  notify(m)
                                })
                                .catch((e) => notify(String(e)))
                            }
                          >
                            <GitBranch className="mr-1.5 size-3.5" />
                            Merge main into branch
                          </GlassButton>
                        )}
                      {snap.conflicts.length === 0 &&
                        snap.repo_status.files.some((f) => f.staged) && (
                          <GlassButton
                            size="sm"
                            material="tinted"
                            className={btnEmerald}
                            onClick={() =>
                              void api
                                .commitChanges(`chore: resolve merge conflicts with main`)
                                .then(([s, m]) => {
                                  setSnap(s)
                                  notify(m)
                                  setGitTab('changes')
                                })
                                .catch((e) => notify(String(e)))
                            }
                          >
                            Commit merge resolution
                          </GlassButton>
                        )}
                    </div>
                  </div>

                  {snap.conflicts.length === 0 ? (
                    <div className="rounded-xl bg-black/4 px-4 py-6 text-center text-sm opacity-65 dark:bg-white/5">
                      No local merge conflicts detected. Click{' '}
                      <span className="font-semibold">Merge main into branch</span> if a PR has conflicts on GitHub.
                    </div>
                  ) : (
                    snap.conflicts.map((cf) => (
                      <div
                        key={cf.path}
                        className="flex flex-col gap-3 rounded-xl bg-black/5 p-4 dark:bg-white/6"
                      >
                        <div className="flex flex-wrap items-center justify-between gap-2">
                          <div className="flex items-center gap-2">
                            <span className="font-mono text-sm font-semibold">{cf.path}</span>
                            <span className="rounded-md bg-rose-500/20 px-2 py-0.5 font-mono text-[11px] font-semibold text-rose-600 dark:text-rose-300">
                              {(cf.blocks ?? []).length} conflict(s)
                            </span>
                          </div>
                          <div className="flex flex-wrap gap-2">
                            <GlassButton
                              size="sm"
                              material="tinted"
                              className={btnEmerald}
                              onClick={() =>
                                void api
                                  .resolveConflict(cf.path, 'ours')
                                  .then(([s, m]) => {
                                    setSnap(s)
                                    notify(m)
                                  })
                                  .catch((e) => notify(String(e)))
                              }
                            >
                              Keep Ours ({snap.repo_status.branch})
                            </GlassButton>
                            <GlassButton
                              size="sm"
                              material="tinted"
                              className={btnSky}
                              onClick={() =>
                                void api
                                  .resolveConflict(cf.path, 'theirs')
                                  .then(([s, m]) => {
                                    setSnap(s)
                                    notify(m)
                                  })
                                  .catch((e) => notify(String(e)))
                              }
                            >
                              Keep Theirs (main)
                            </GlassButton>
                            <GlassButton
                              size="sm"
                              material="tinted"
                              className={btnPrimary}
                              onClick={() =>
                                void api
                                  .resolveConflict(cf.path, 'both')
                                  .then(([s, m]) => {
                                    setSnap(s)
                                    notify(m)
                                  })
                                  .catch((e) => notify(String(e)))
                              }
                            >
                              Keep Both
                            </GlassButton>
                          </div>
                        </div>

                        {(cf.blocks ?? []).map((blk, bi) => (
                          <div key={bi} className="grid grid-cols-2 gap-3 font-mono text-xs">
                            <div className="flex flex-col overflow-hidden rounded-xl bg-emerald-500/10">
                              <div className="bg-emerald-500/18 px-3 py-1.5 text-[11px] font-semibold text-emerald-700 dark:text-emerald-300">
                                Ours ({blk.ours_label || snap.repo_status.branch})
                              </div>
                              <pre className="max-h-56 overflow-auto whitespace-pre-wrap p-3 text-[12px]">
                                {blk.ours || '(empty)'}
                              </pre>
                            </div>
                            <div className="flex flex-col overflow-hidden rounded-xl bg-sky-500/10">
                              <div className="bg-sky-500/18 px-3 py-1.5 text-[11px] font-semibold text-sky-700 dark:text-sky-300">
                                Theirs ({blk.theirs_label || 'origin/main'})
                              </div>
                              <pre className="max-h-56 overflow-auto whitespace-pre-wrap p-3 text-[12px]">
                                {blk.theirs || '(empty)'}
                              </pre>
                            </div>
                          </div>
                        ))}
                      </div>
                    ))
                  )}
                </GlassPanel>
              )}

              {gitTab === 'checks' && (
                <div className="flex flex-col gap-4">
                  <Health openIssue={openIssue} key={snap.active_project_id+snap.repo_path} snap={snap}/>
                  <GlassPanel className="flex items-center gap-3 p-4">
                    <div className="w-52">
                      <GlassInput {...inputDarkProps} value={chkName} onValueChange={setChkName} placeholder="Check name" />
                    </div>
                    <div className="flex-1">
                      <GlassInput
                        {...inputDarkProps}
                        value={chkCmd}
                        onValueChange={setChkCmd}
                        placeholder="Shell command (e.g. cargo test --workspace)"
                      />
                    </div>
                    <GlassButton
                      size="sm"
                      material="tinted"
                      className={btnPrimary}
                      onClick={() =>
                        void api.addCheck(chkName, chkCmd).then((s) => {
                          setSnap(s)
                          setChkName('')
                          setChkCmd('')
                        })
                      }
                    >
                      <Plus className="mr-1 size-3.5" /> Add
                    </GlassButton>
                    <GlassButton
                      size="sm"
                      material="tinted"
                      className={btnEmerald}
                      onClick={() => void api.runCheck(null).then(setSnap)}
                    >
                      <Play className="mr-1 size-3.5" /> Run all
                    </GlassButton>
                  </GlassPanel>
                  <div className="flex flex-col gap-2.5">
                    {snap.pre_push_checks.map((chk) => (
                      <GlassPanel key={chk.id} className="flex items-center justify-between p-4">
                        <div>
                          <div className="flex items-center gap-2 font-semibold">
                            <span>{chk.name}</span>
                            <span
                              className={`text-xs ${
                                chk.last_status === 'Passed'
                                  ? 'text-emerald-500'
                                  : chk.last_status === 'Failed'
                                    ? 'text-rose-500'
                                    : 'opacity-50'
                              }`}
                            >
                              {chk.last_status}
                            </span>
                          </div>
                          <div className="font-mono text-xs opacity-65">{chk.command}</div>
                        </div>
                        <div className="flex items-center gap-3">
                          <label className="flex items-center gap-2 text-xs">
                            <span>Blocks Push</span>
                            <Switch
                              checked={chk.required_before_push}
                              theme={dark ? 'dark' : 'light'}
                              onChange={() =>
                                void api.toggleCheck(chk.id, 'required').then(setSnap)
                              }
                            />
                          </label>
                          <GlassButton
                            size="sm"
                            material={btnSurfaceMat}
                            className={btnSurface}
                            onClick={() => void api.runCheck(chk.id).then(setSnap)}
                          >
                            <Play className="size-3.5" />
                          </GlassButton>
                          <GlassButton
                            size="sm"
                            material="tinted"
                            className={btnRose}
                            onClick={() => void api.deleteCheck(chk.id).then(setSnap)}
                          >
                            <Trash2 className="size-3.5" />
                          </GlassButton>
                        </div>
                      </GlassPanel>
                    ))}
                  </div>
                </div>
              )}

              {['history', 'simulate', 'recovery'].includes(gitTab) && (
                <Workspace key={snap.active_project_id + snap.repo_path + gitTab} snap={snap} page={gitTab} openIssue={openIssue} />
              )}

              {gitTab === 'branches' && (
                <GlassPanel className="flex flex-col gap-3 p-4">
                  <div className="flex gap-2">
                    <div className="flex-1">
                      <GlassInput
                        {...inputDarkProps}
                        value={newBranch}
                        onValueChange={setNewBranch}
                        placeholder="New branch (e.g. feat/login)"
                      />
                    </div>
                    <GlassButton
                      size="sm"
                      material={btnSurfaceMat}
                      className={btnSurface}
                      onClick={() =>
                        void api
                          .createBranch(newBranch)
                          .then(([s, m]) => {
                            setSnap(s)
                            setNewBranch('')
                            notify(m)
                          })
                          .catch((e) => notify(String(e)))
                      }
                    >
                      Create branch
                    </GlassButton>
                  </div>
                  <div className="flex flex-col gap-1.5">
                    {snap.repo_status.branches.map((b) => (
                      <div key={b} className="flex items-center justify-between rounded-xl px-3 py-2 text-sm">
                        <span className="font-mono">{b}</span>
                        {b === snap.repo_status.branch ? (
                          <GlassBadge>Current</GlassBadge>
                        ) : (
                          <GlassButton
                            size="sm"
                            material={btnSurfaceMat}
                            className={btnSurface}
                            onClick={() =>
                              void api
                                .switchBranch(b)
                                .then(([s, m]) => {
                                  setSnap(s)
                                  notify(m)
                                })
                                .catch((e) => {
                                  const msg = String(e)
                                  notify(msg)
                                  if (msg.toLowerCase().includes('conflict')) {
                                    void api.getState().then((s) => {
                                      setSnap(s)
                                      if (s.conflicts.length > 0) setGitTab('conflicts')
                                    })
                                  }
                                })
                            }
                          >
                            Checkout
                          </GlassButton>
                        )}
                      </div>
                    ))}
                  </div>
                </GlassPanel>
              )}

              {gitTab === 'prs' && (
                <GlassPanel className="flex flex-col gap-2 p-4">
                  {snap.pull_requests.length === 0 ? (
                    <div className="text-sm opacity-65">No pull requests found.</div>
                  ) : (
                    snap.pull_requests.map((pr) => (
                      <div key={pr.number} className="flex items-center justify-between py-2 text-sm">
                        <span>
                          <span className="mr-2 font-mono text-xs opacity-60">#{pr.number}</span>
                          {pr.title}
                        </span>
                        <GlassBadge>{pr.state}</GlassBadge>
                      </div>
                    ))
                  )}
                </GlassPanel>
              )}
            </div>
          )}

          {/* ---------- PROJECTS DIRECTORY ---------- */}
          {route === 'projects' && (
            <div className="flex flex-col gap-4">
              <div className="flex items-center justify-between">
                <h1 className="text-2xl font-bold">{t.projects}</h1>
                <GlassButton
                  size="sm"
                  material="tinted"
                  className={btnPrimary}
                  onClick={() => setNewProjOpen(true)}
                >
                  <Plus className="mr-1 size-3.5" /> {t.newProject}
                </GlassButton>
              </div>
              <div className="grid grid-cols-2 gap-4">
                {snap.projects.map((p) => (
                  <GlassPanel key={p.id} className="flex items-center justify-between p-5">
                    <div>
                      <div className="flex items-center gap-2 font-semibold">
                        <span>{p.name}</span>
                        <span className="font-mono text-xs opacity-55">{p.key}</span>
                        {p.id === snap.active_project_id && <GlassBadge>Active</GlassBadge>}
                      </div>
                      <div className="mt-1 font-mono text-xs opacity-60">
                        {p.repo_path ?? 'No Git repo linked'}
                      </div>
                    </div>
                    <div className="flex items-center gap-2">
                      {p.id !== snap.active_project_id && (
                        <GlassButton
                          size="sm"
                          material={btnSurfaceMat}
                          className={btnSurface}
                          onClick={() =>
                            void api.selectProject(p.id).then((s) => {
                              setSnap(s)
                              setRepoInput(s.repo_path)
                              setRoute('project')
                            })
                          }
                        >
                          Open
                        </GlassButton>
                      )}
                      {snap.projects.length > 1 && (
                        <GlassButton
                          size="sm"
                          material="tinted"
                          aria-label={`Delete project ${p.name}`}
                          className={btnRose}
                          onClick={() => {
                            if (window.confirm(`Delete project "${p.name}" from Naxios? Local Git files on disk will NOT be deleted.`)) {
                              void api.deleteProject(p.id).then(setSnap).catch((e) => notify(String(e)))
                            }
                          }}
                        >
                          <Trash2 className="size-3.5" />
                        </GlassButton>
                      )}
                    </div>
                  </GlassPanel>
                ))}
              </div>
            </div>
          )}

          {/* ---------- INBOX ---------- */}
          {route === 'inbox' && (
            <GlassPanel className="flex flex-col gap-3 p-5">
              <h1 className="text-xl font-bold">{t.inbox}</h1>
              {snap.activity.map((ev) => (
                <div key={ev.id} className="flex items-center justify-between py-2 text-sm">
                  <span>{ev.summary}</span>
                  <span className="font-mono text-xs opacity-55">{ev.time_label}</span>
                </div>
              ))}
            </GlassPanel>
          )}

          {/* ---------- MCP & AGENTS ---------- */}
          {route === 'mcp' && (
            <div className="grid grid-cols-12 gap-5">
              <GlassPanel className="col-span-4 flex flex-col gap-2 p-4">
                <McpRegistration snap={snap}/>
                <LocalAI key={snap.active_project_id} snap={snap}/>
                <h2 className="text-sm font-semibold">Configured clients</h2>
                {snap.mcp_clients.map((cl) => (
                  <button
                    key={cl.id}
                    onClick={() => setSelectedClientId(cl.id)}
                    className={`flex cursor-pointer items-center justify-between rounded-xl px-3 py-2.5 text-left text-sm ${
                      selectedClientId === cl.id
                        ? 'bg-black/8 font-semibold dark:bg-white/12'
                        : 'hover:bg-black/4 dark:hover:bg-white/6'
                    }`}
                  >
                    <span>{cl.name}</span>
                    <span className="font-mono text-xs opacity-60">{cl.mode_label}</span>
                  </button>
                ))}
              </GlassPanel>

              <GlassPanel className="col-span-8 flex flex-col gap-4 p-5">
                <h2 className="text-sm font-semibold">Permissions (click to cycle)</h2>
                <div className="grid grid-cols-2 gap-2.5">
                  {Object.entries(
                    snap.mcp_clients.find((c) => c.id === selectedClientId)?.permissions ?? {},
                  ).map(([cap, lvl]) => (
                    <GlassButton
                      key={cap}
                      size="sm"
                      material={btnSurfaceMat}
                      className={btnSurface}
                      onClick={() =>
                        void api.cyclePermission(selectedClientId, cap).then(setSnap)
                      }
                    >
                      <span className="flex w-full items-center justify-between gap-3 text-xs">
                        <span className="font-mono font-medium">{cap}</span>
                        <span
                          className={`font-semibold ${
                            lvl === 'Allowed'
                              ? 'text-emerald-600 dark:text-emerald-400'
                              : lvl === 'Approval'
                                ? 'text-amber-600 dark:text-amber-300'
                                : 'text-rose-600 dark:text-rose-400'
                          }`}
                        >
                          {lvl}
                        </span>
                      </span>
                    </GlassButton>
                  ))}
                </div>

                {/* M1: Pending MCP Approval Queue + Audit Log */}
                <div className="mt-2 flex flex-col gap-2 border-t border-black/10 pt-4 dark:border-white/10">
                  <h2 className="text-sm font-semibold">
                    Approval Requests ({snap.approvals.filter((a) => a.status === 'Pending').length} pending)
                  </h2>
                  {snap.approvals.length === 0 ? (
                    <p className="text-xs opacity-60">No approval requests recorded.</p>
                  ) : (
                    snap.approvals.slice(0, 12).map((appr) => (
                      <div
                        key={appr.id}
                        className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-black/10 px-3 py-2 text-xs dark:border-white/10"
                      >
                        <div className="min-w-0 flex-1">
                          <span className="font-semibold">{appr.client_name}</span> ·{' '}
                          <span className="font-mono">{appr.action}</span> → {appr.target}
                          <div className="opacity-65">
                            {appr.created_at} · Status: <strong>{appr.status}</strong>
                          </div>
                        </div>
                        {appr.status === 'Pending' && (
                          <div className="flex gap-1.5">
                            <GlassButton
                              size="sm"
                              material="tinted"
                              className={btnEmerald}
                              onClick={() =>
                                void api.resolveApproval(appr.id, true).then(setSnap)
                              }
                            >
                              Approve
                            </GlassButton>
                            <GlassButton
                              size="sm"
                              material="tinted"
                              className={btnRose}
                              onClick={() =>
                                void api.resolveApproval(appr.id, false).then(setSnap)
                              }
                            >
                              Reject
                            </GlassButton>
                          </div>
                        )}
                      </div>
                    ))
                  )}
                </div>

                <div className="mt-2 flex flex-col gap-1.5 border-t border-black/10 pt-4 dark:border-white/10">
                  <h2 className="text-sm font-semibold">Recent MCP Audit Log</h2>
                  {snap.audit_log.slice(0, 12).map((aud) => (
                    <div
                      key={aud.id}
                      className="flex items-center justify-between gap-2 text-xs opacity-80"
                    >
                      <span className="truncate">
                        <span className="font-mono opacity-60">{aud.time_label}</span> ·{' '}
                        <strong>{aud.client_name}</strong> · <span className="font-mono">{aud.action}</span> ({aud.target})
                      </span>
                      <span className="font-mono text-[11px]">{aud.result}</span>
                    </div>
                  ))}
                </div>
              </GlassPanel>
            </div>
          )}

          {/* ---------- GUIDE & DOCUMENTATION CENTER ---------- */}
          {route === 'guide' && (
            <div className="grid grid-cols-12 gap-5">
              <div className="col-span-4 flex flex-col gap-3">
                <GlassButton
                  material="tinted"
                  className={btnPrimary}
                  onClick={() => {
                    setTourStep(0)
                    syncTourRoute(0)
                  }}
                >
                  <Play className="mr-1.5 size-3.5" /> {t.startTour}
                </GlassButton>
                <GlassPanel className="flex flex-col gap-1 p-2">
                  {docs.map((ch, idx) => (
                    <button
                      key={ch.id}
                      onClick={() => setGuideIdx(idx)}
                      className={`cursor-pointer rounded-xl px-3 py-2.5 text-left text-sm ${
                        guideIdx === idx
                          ? 'bg-black/8 font-semibold dark:bg-white/12'
                          : 'hover:bg-black/4 dark:hover:bg-white/6'
                      }`}
                    >
                      {ch.title}
                    </button>
                  ))}
                </GlassPanel>
              </div>
              <GlassPanel className="col-span-8 flex flex-col gap-5 p-6">
                {docs[guideIdx] && (
                  <>
                    <div>
                      <h1 className="text-2xl font-bold">{docs[guideIdx].title}</h1>
                      <p className="mt-1 text-sm opacity-70">{docs[guideIdx].subtitle}</p>
                    </div>
                    {docs[guideIdx].sections.map((sec, idx) => (
                      <div key={idx} className="flex flex-col gap-1.5">
                        <h2 className="text-base font-semibold">{sec.heading}</h2>
                        <p className="whitespace-pre-line text-sm leading-relaxed opacity-85">
                          {sec.body}
                        </p>
                      </div>
                    ))}
                  </>
                )}
              </GlassPanel>
            </div>
          )}

          {/* ---------- SETTINGS ---------- */}
          {route === 'settings' && (
            <div className="flex max-w-2xl flex-col gap-4">
              <h1 className="text-2xl font-bold">{t.settings}</h1>
              <GlassPanel className="flex items-center justify-between p-5">
                <div>
                  <div className="font-semibold">{t.language}</div>
                  <div className="text-xs opacity-65">Français / English / Deutsch</div>
                </div>
                <GlassTabs
                  aria-label="Language"
                  size="sm"
                  value={lang}
                  onValueChange={(v) => setLang(v as Language)}
                  options={[
                    { value: 'En', label: 'English' },
                    { value: 'Fr', label: 'Français' },
                    { value: 'De', label: 'Deutsch' },
                  ]}
                />
              </GlassPanel>

              <GlassPanel className="flex items-center justify-between p-5">
                <div>
                  <div className="font-semibold">{t.darkMode}</div>
                  <div className="text-xs opacity-65">Aurora Light / Smoked Obsidian Dark</div>
                </div>
                <Switch checked={dark} theme={dark ? 'dark' : 'light'} onChange={setDark} />
              </GlassPanel>

              <GlassPanel className="flex items-center justify-between p-5">
                <div>
                  <div className="font-semibold">{t.replaySplash}</div>
                  <div className="text-xs opacity-65">1080p Blender MP4 (2 loops)</div>
                </div>
                <GlassButton size="sm" material={btnSurfaceMat} className={btnSurface} onClick={() => setShowSplash(true)}>
                  <Play className="mr-1.5 size-3.5" /> Play
                </GlassButton>
              </GlassPanel>

              <StorageHealthPanel snap={snap} refresh={setSnap} />
              <EngineeringSuitePanel snap={snap} />
            </div>
          )}
        </main>
      </div>

      {/* ===== COMMAND PALETTE (Ctrl+K) — VERBATIM GlassDialog + GlassInput ===== */}
      <GlassDialog open={cmdOpen} onOpenChange={setCmdOpen}>
        <GlassDialogContent className="max-w-lg">
          <GlassDialogTitle>Command Palette</GlassDialogTitle>
          <div id="nx-palette" onKeyDown={e=>{
            if(!['ArrowUp','ArrowDown','Enter'].includes(e.key))return
            const list=Array.from(e.currentTarget.querySelectorAll<HTMLElement>('input,button:enabled'))
            const index=list.indexOf(e.target as HTMLElement)
            if(index<0)return
            if(e.key==='Enter'){
              if(index===0){e.preventDefault();const first=list[1];if(first?.tagName==='BUTTON'&&!first.hasAttribute('data-write'))first.click();else first?.focus()}
              return
            }
            e.preventDefault()
            list[(index+(e.key==='ArrowUp'?-1:1)+list.length)%list.length]?.focus()
          }}>
          <div className="mt-3">
            <GlassInput
              {...inputDarkProps}
              value={cmdQuery}
              onValueChange={setCmdQuery}
              placeholder="Search issues or plan a change…"
              start={<Search className="size-3.5 opacity-60" />}
            />
          </div>
          <div className="mt-3 flex max-h-64 flex-col gap-1 overflow-y-auto pr-2">
            <CommandPlan key={snap.active_project_id+cmdQuery} query={cmdQuery} snap={snap} refresh={setSnap}/>
            {([
              ['checks','Project health and saved test reports',/health|stale|todo|tests/i],
              ['simulate', 'Preview a merge or check conflicts', /merg|conflict|simulat/i],
              ['history', 'Show commit history and compare changes', /history|commit|graph|compare|changed/i],
              ['recovery', 'Recover work or create an isolated worktree', /recover|undo|worktree|checkpoint|restore/i],
              ['changes', 'Group changes by issue or split frontend and backend', /split|separate|group|frontend|backend|stage/i],
            ] as const).filter(([, ,pattern])=>pattern.test(cmdQuery)).map(([view,title])=>(
              <button key={view} className="cursor-pointer rounded-xl bg-indigo-500/10 p-3 text-left text-sm" onClick={()=>{
                setRoute('project')
                setTab('git')
                setSelectedIssueId(null)
                setGitTab(view)
                if(view==='changes')requestSplit(n=>n+1)
                setCmdOpen(false)
              }}>{title}</button>
            ))}
            {snap.issues
              .filter(
                (i) =>
                  !cmdQuery.trim() ||
                  i.title.toLowerCase().includes(cmdQuery.toLowerCase()) ||
                  i.id.toLowerCase().includes(cmdQuery.toLowerCase()),
              )
              .slice(0, 8)
              .map((iss) => (
                <button
                  key={iss.id}
                  onClick={() => {
                    openIssue(iss)
                    setCmdOpen(false)
                  }}
                  className="flex cursor-pointer items-center gap-3 rounded-xl px-3 py-2 text-left text-sm hover:bg-black/6 dark:hover:bg-white/10"
                >
                  <StatusIcon status={iss.status} />
                  <span className="font-mono text-xs opacity-60">{iss.id}</span>
                  <span className="flex-1 truncate">{iss.title}</span>
                </button>
              ))}
          </div>
          </div>
        </GlassDialogContent>
      </GlassDialog>

      {/* ===== NEW ISSUE MODAL — VERBATIM GlassDialog + GlassInput ===== */}
      <GlassDialog open={newIssueOpen} onOpenChange={setNewIssueOpen}>
        <GlassDialogContent className="max-w-md">
          <GlassDialogTitle>{t.newIssue}</GlassDialogTitle>
          <GlassDialogDescription>
            Creates a local SQLite issue (and syncs to GitHub if linked).
          </GlassDialogDescription>
          <div className="mt-3 flex flex-col gap-3">
            <GlassInput {...inputDarkProps} value={niTitle} onValueChange={setNiTitle} placeholder="Issue title" />
            <GlassInput
              {...inputDarkProps}
              value={niDesc}
              onValueChange={setNiDesc}
              placeholder="Description (optional)"
            />
            <GlassTabs
              aria-label="Priority"
              size="sm"
              value={niPrio}
              onValueChange={(v) => setNiPrio(v as Priority)}
              options={PRIORITIES.map((p) => ({ value: p, label: p }))}
            />
            <div className="flex items-center justify-between">
              <span className="text-xs opacity-70">Estimate (h)</span>
              <div className="flex items-center gap-2">
                <GlassButton size="sm" material={btnSurfaceMat} className={btnSurface} onClick={() => setNiHours((h) => Math.max(1, h - 1))}>
                  <Minus className="size-3.5" />
                </GlassButton>
                <span className="w-8 text-center font-mono text-sm font-semibold">{niHours}</span>
                <GlassButton size="sm" material={btnSurfaceMat} className={btnSurface} onClick={() => setNiHours((h) => Math.min(999, h + 1))}>
                  <Plus className="size-3.5" />
                </GlassButton>
              </div>
            </div>
          </div>
          <GlassDialogFooter>
            <GlassButton size="sm" material={btnSurfaceMat} className={btnSurface} onClick={() => setNewIssueOpen(false)}>
              Cancel
            </GlassButton>
            <GlassButton
              size="sm"
              material="tinted"
              className={btnPrimary}
              onClick={() =>
                void api
                  .createIssue(niTitle, niDesc, newIssueStatus, niPrio, niHours)
                  .then(([s, githubError]) => {
                    setSnap(s)
                    setNiTitle('')
                    setNiDesc('')
                    setNewIssueOpen(false)
                    if (githubError) notify(`Saved in Naxios, but the GitHub issue was not created: ${githubError}`)
                  })
                  .catch((e) => notify(String(e)))
              }
            >
              Create
            </GlassButton>
          </GlassDialogFooter>
        </GlassDialogContent>
      </GlassDialog>

      {/* ===== NEW PROJECT MODAL — VERBATIM GlassDialog + GlassInput ===== */}
      <GlassDialog open={newProjOpen} onOpenChange={setNewProjOpen}>
        <GlassDialogContent className="max-w-md">
          <GlassDialogTitle>{t.newProject}</GlassDialogTitle>
          <div className="mt-3 flex flex-col gap-3">
            <GlassInput
              {...inputDarkProps}
              value={npName}
              onValueChange={setNpName}
              placeholder="Project name (e.g. Naxios Mobile)"
            />
            <GlassInput
              {...inputDarkProps}
              value={npKey}
              onValueChange={setNpKey}
              placeholder="Issue key prefix (e.g. NM)"
            />
            <GlassInput
              {...inputDarkProps}
              value={npRepo}
              onValueChange={setNpRepo}
              placeholder="Local Git repo path (optional)"
            />
          </div>
          <GlassDialogFooter>
            <GlassButton size="sm" material={btnSurfaceMat} className={btnSurface} onClick={() => setNewProjOpen(false)}>
              Cancel
            </GlassButton>
            <GlassButton
              size="sm"
              material="tinted"
              className={btnPrimary}
              onClick={() =>
                void api.createProject(npName, npKey, npRepo).then((s) => {
                  setSnap(s)
                  setRepoInput(s.repo_path)
                  setNpName('')
                  setNpKey('')
                  setNpRepo('')
                  setNewProjOpen(false)
                  setRoute('project')
                })
              }
            >
              Create
            </GlassButton>
          </GlassDialogFooter>
        </GlassDialogContent>
      </GlassDialog>

      {/* ===== DELETE ISSUE CONFIRMATION DIALOG (also deletes/closes on GitHub) ===== */}
      <GlassDialog
        open={deleteConfirmIssue !== null}
        onOpenChange={(open) => {
          if (!open) setDeleteConfirmIssue(null)
        }}
      >
        <GlassDialogContent className="max-w-md">
          <GlassDialogTitle>Delete {deleteConfirmIssue?.id}?</GlassDialogTitle>
          <GlassDialogDescription>
            {deleteConfirmIssue?.github_issue_number
              ? `This will permanently delete "${deleteConfirmIssue.title}" locally AND delete/close GitHub Issue #${deleteConfirmIssue.github_issue_number} so it will never reappear on sync.`
              : `This will permanently delete "${deleteConfirmIssue?.title ?? ''}" from your local SQLite workspace.`}
          </GlassDialogDescription>
          <GlassDialogFooter>
            <GlassButton
              size="sm"
              material={btnSurfaceMat}
              className={btnSurface}
              onClick={() => setDeleteConfirmIssue(null)}
            >
              Cancel
            </GlassButton>
            <GlassButton
              size="sm"
              material="tinted"
              className={btnRose}
              onClick={() => {
                if (!deleteConfirmIssue) return
                const targetId = deleteConfirmIssue.id
                setDeleteConfirmIssue(null)
                void api
                  .deleteIssue(targetId, true)
                  .then(([s, msg]) => {
                    setSnap(s)
                    setSelectedIssueId(null)
                    notify(msg)
                  })
                  .catch((e) => notify(String(e)))
              }}
            >
              <Trash2 className="mr-1.5 size-3.5" /> Delete
            </GlassButton>
          </GlassDialogFooter>
        </GlassDialogContent>
      </GlassDialog>

      {/* ===== SEND LOCAL ISSUES TO GITHUB ===== */}
      <GlassDialog
        open={publishOffer !== null}
        onOpenChange={(open) => {
          if (!open) setPublishOffer(null)
        }}
      >
        <GlassDialogContent className="max-w-md">
          <GlassDialogTitle>Send {publishOffer?.ids.length} issue(s) to GitHub?</GlassDialogTitle>
          <GlassDialogDescription>
            {`These issues exist only in Naxios. Their titles and descriptions will be visible to everyone who can see the GitHub repository, or to anyone if it is public.${
              publishOffer?.done ? ` The ${publishOffer.done} already done will be closed on GitHub.` : ''
            }`}
          </GlassDialogDescription>
          <GlassDialogFooter>
            <GlassButton
              size="sm"
              material={btnSurfaceMat}
              className={btnSurface}
              onClick={() => setPublishOffer(null)}
            >
              Not now
            </GlassButton>
            <GlassButton
              size="sm"
              material="tinted"
              className={btnPrimary}
              onClick={() => {
                if (!publishOffer) return
                const { projectId, ids } = publishOffer
                setPublishOffer(null)
                setPublishing(true)
                notify(`Sending ${ids.length} issue(s) to GitHub…`)
                void api
                  .publishLocalIssues(projectId, ids)
                  .then(([s, msg]) => {
                    setSnap(s)
                    notify(msg)
                  })
                  .catch((e) => notify(String(e)))
                  .finally(() => setPublishing(false))
              }}
            >
              Send to GitHub
            </GlassButton>
          </GlassDialogFooter>
        </GlassDialogContent>
      </GlassDialog>

      {/* ===== 10-STEP LIVE INTERACTIVE TOUR OVERLAY ===== */}
      {tourStep !== null && tutorialSteps[tourStep] && (
        <div className="fixed inset-x-0 bottom-6 z-40 flex justify-center px-6 pointer-events-none">
          <GlassPanel className="pointer-events-auto flex w-full max-w-xl flex-col gap-3 p-5">
            <div className="flex items-center justify-between">
              <span className="font-mono text-xs opacity-65">
                Step {tourStep + 1} / {tutorialSteps.length}
              </span>
              <button
                onClick={() => setTourStep(null)}
                className="cursor-pointer opacity-70 hover:opacity-100"
              >
                <X className="size-4" />
              </button>
            </div>
            <h3 className="text-base font-bold">{tutorialSteps[tourStep].title}</h3>
            <p className="text-sm opacity-85">{tutorialSteps[tourStep].body}</p>
            <p className="text-xs italic opacity-70">{tutorialSteps[tourStep].tip}</p>
            <div className="flex justify-between pt-1">
              <GlassButton
                size="sm"
                material={btnSurfaceMat}
                className={btnSurface}
                onClick={() => {
                  const prev = Math.max(0, tourStep - 1)
                  setTourStep(prev)
                  syncTourRoute(prev)
                }}
              >
                Previous
              </GlassButton>
              <GlassButton
                size="sm"
                material="tinted"
                className={btnPrimary}
                onClick={() => {
                  if (tourStep + 1 >= tutorialSteps.length) {
                    setTourStep(null)
                  } else {
                    const next = tourStep + 1
                    setTourStep(next)
                    syncTourRoute(next)
                  }
                }}
              >
                {tourStep + 1 >= tutorialSteps.length ? 'Finish' : 'Next'}
              </GlassButton>
            </div>
          </GlassPanel>
        </div>
      )}
    </div>
  )
}
