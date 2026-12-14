import { useState } from 'react'
import { api } from './api'
import type { AppSnapshot } from './types'

export function EngineeringSuitePanel({ snap }: { snap: AppSnapshot }) {
  const [scheduleOut, setScheduleOut] = useState('')
  const [scanOut, setScanOut] = useState('')
  const [author, setAuthor] = useState('')
  const [reviewer, setReviewer] = useState('')
  const [reviewedSha, setReviewedSha] = useState('')
  const [testsPassed, setTestsPassed] = useState(false)
  const [reviewOut, setReviewOut] = useState('')
  const [semverBase, setSemverBase] = useState('0.1.0')
  const [semverCommits, setSemverCommits] = useState(() =>
    snap.recent_commits
      .slice(0, 10)
      .map((c: any) => c.subject || c.summary || '')
      .filter(Boolean)
      .join('\n'),
  )
  const [manualNotes, setManualNotes] = useState('')
  const [semverOut, setSemverOut] = useState('')
  const [changelogOut, setChangelogOut] = useState('')
  const [busy, setBusy] = useState(false)

  async function runScheduleFromIssues() {
    setBusy(true)
    try {
      const openIssues = snap.issues.filter((i) => i.status !== 'Done')
      if (openIssues.length === 0) {
        setScheduleOut('No open issues in this project to schedule.')
        return
      }
      const tasks = openIssues.map((i) => ({
        id: i.id,
        duration_days: i.estimate_hours > 0 ? Math.max(1, Math.ceil(i.estimate_hours / 8)) : null,
        depends_on: [],
      }))
      const res = await api.computeRoadmapSchedule(tasks)
      setScheduleOut(
        res.guaranteed
          ? `Minimum parallel duration: ${res.critical_path_days} day(s) across ${openIssues.length} open issue(s)`
          : `Uncertain schedule — ${res.uncertain_task_ids.length} issue(s) have unknown estimates: ${res.uncertain_task_ids.slice(0, 5).join(', ')}`,
      )
    } catch (e) {
      setScheduleOut(String(e))
    } finally {
      setBusy(false)
    }
  }

  async function runCurrentDiffSecretScan() {
    setBusy(true)
    try {
      const diff = snap.current_diff
      if (!diff || !diff.lines || diff.lines.length === 0) {
        setScanOut('No active diff loaded. Select a changed file in the Git tab first.')
        return
      }
      const addedText = diff.lines
        .filter((l) => l.kind === 'Addition')
        .map((l) => l.content)
        .join('\n')
      const isStaged = snap.repo_status.files.some((f) => f.path === diff.path && f.staged)
      const entry: [string, string] = [diff.path, addedText]
      const res = await api.scanPreCommitSecrets(
        isStaged ? [entry] : [],
        isStaged ? [] : [entry],
      )
      setScanOut(
        res.blocked_for_commit
          ? `BLOCKED: ${res.staged_findings.length} secret pattern(s) found in staged ${diff.path}`
          : `Scanned ${diff.path} (${isStaged ? 'staged' : 'working'}): staged=${res.staged_findings.length}, working=${res.working_findings.length}`,
      )
    } catch (e) {
      setScanOut(String(e))
    } finally {
      setBusy(false)
    }
  }

  async function runReviewGate() {
    if (!author.trim() || !reviewer.trim() || !reviewedSha.trim()) {
      setReviewOut('Enter author, independent reviewer, and reviewed commit SHA first.')
      return
    }
    setBusy(true)
    try {
      const headSha = (snap.recent_commits[0] as any)?.hash ?? reviewedSha.trim()
      const msg = await api.validateReviewGate(
        author.trim(),
        reviewer.trim(),
        reviewedSha.trim(),
        headSha,
        testsPassed,
      )
      setReviewOut(msg)
    } catch (e) {
      setReviewOut(String(e))
    } finally {
      setBusy(false)
    }
  }

  async function runSemver() {
    const lines = semverCommits
      .split('\n')
      .map((l) => l.trim())
      .filter(Boolean)
    if (lines.length === 0) {
      setSemverOut('Enter or load conventional commit subjects first.')
      return
    }
    setBusy(true)
    try {
      const rec = await api.recommendReleaseVersion(semverBase, lines)
      setSemverOut(`${rec.current} -> ${rec.next} (${rec.bump}: ${rec.reason})`)
    } catch (e) {
      setSemverOut(String(e))
    } finally {
      setBusy(false)
    }
  }

  async function runChangelog() {
    const lines = semverCommits
      .split('\n')
      .map((l) => l.trim())
      .filter(Boolean)
    setBusy(true)
    try {
      const existing = manualNotes.trim()
        ? `<!-- MANUAL NOTES -->\n${manualNotes.trim()}\n<!-- /MANUAL NOTES -->`
        : ''
      const merged = await api.mergeChangelogNotes(existing, lines)
      setChangelogOut(merged)
    } catch (e) {
      setChangelogOut(String(e))
    } finally {
      setBusy(false)
    }
  }

  return (
    <section className="nx-workspace" aria-label="Engineering governance and release tools">
      <h3>Roadmap, Security &amp; Release Gates</h3>
      <div className="nx-tools">
        <button type="button" disabled={busy} onClick={runScheduleFromIssues}>
          Estimate Open Issues Schedule
        </button>
        <button type="button" disabled={busy} onClick={runCurrentDiffSecretScan}>
          Scan Current Diff for Secrets
        </button>
      </div>
      {scheduleOut && <p role="status">{scheduleOut}</p>}
      {scanOut && <p role="status">{scanOut}</p>}

      <details>
        <summary>Independent Review Gate</summary>
        <div className="nx-tools">
          <input
            aria-label="Commit author"
            placeholder="Author"
            value={author}
            onChange={(e) => setAuthor(e.target.value)}
          />
          <input
            aria-label="Independent reviewer"
            placeholder="Reviewer (must differ)"
            value={reviewer}
            onChange={(e) => setReviewer(e.target.value)}
          />
          <input
            aria-label="Reviewed commit SHA"
            placeholder="Reviewed SHA"
            value={reviewedSha}
            onChange={(e) => setReviewedSha(e.target.value)}
          />
        </div>
        <label>
          <input
            type="checkbox"
            checked={testsPassed}
            onChange={(e) => setTestsPassed(e.target.checked)}
          />{' '}
          Required test suite passed on this SHA
        </label>
        <button type="button" disabled={busy} onClick={runReviewGate}>
          Validate Review Gate
        </button>
        {reviewOut && <p role="status">{reviewOut}</p>}
      </details>

      <details>
        <summary>SemVer Recommendation &amp; Changelog Merge</summary>
        <label>
          Base tag{' '}
          <input value={semverBase} onChange={(e) => setSemverBase(e.target.value)} />
        </label>
        <label>
          Conventional commits (one per line)
          <textarea
            rows={3}
            value={semverCommits}
            onChange={(e) => setSemverCommits(e.target.value)}
          />
        </label>
        <label>
          Manual release notes (preserved across regenerations)
          <textarea
            rows={2}
            placeholder="Optional manual migration or upgrade notes..."
            value={manualNotes}
            onChange={(e) => setManualNotes(e.target.value)}
          />
        </label>
        <div className="nx-tools">
          <button type="button" disabled={busy} onClick={runSemver}>
            Recommend SemVer
          </button>
          <button type="button" disabled={busy} onClick={runChangelog}>
            Merge Changelog Notes
          </button>
        </div>
        {semverOut && <p role="status">{semverOut}</p>}
        {changelogOut && <pre className="nx-patch">{changelogOut}</pre>}
      </details>
    </section>
  )
}
