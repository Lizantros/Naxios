import { useState } from 'react'
import { api } from './api'

export function EngineeringSuitePanel() {
  const [scheduleOut, setScheduleOut] = useState('')
  const [scanOut, setScanOut] = useState('')
  const [reviewOut, setReviewOut] = useState('')
  const [semverBase, setSemverBase] = useState('1.2.3')
  const [semverCommits, setSemverCommits] = useState('fix: edge case\nfeat: dashboard')
  const [semverOut, setSemverOut] = useState('')
  const [changelogOut, setChangelogOut] = useState('')

  async function runScheduleDemo() {
    try {
      const res = await api.computeRoadmapSchedule([
        { id: 'A', duration_days: 2, depends_on: [] },
        { id: 'B', duration_days: 3, depends_on: ['A'] },
        { id: 'C', duration_days: 4, depends_on: [] },
      ])
      setScheduleOut(
        res.guaranteed
          ? `Critical path: ${res.critical_path_days} day(s) (guaranteed)`
          : `Uncertain tasks: ${res.uncertain_task_ids.join(', ')}`,
      )
    } catch (e) {
      setScheduleOut(String(e))
    }
  }

  async function runSecretScan() {
    try {
      const res = await api.scanPreCommitSecrets(
        [['src/app.rs', 'pub fn ok() {}']],
        [['src/draft.rs', 'let note = "clean draft";']],
      )
      setScanOut(
        res.blocked_for_commit
          ? `Blocked: ${res.staged_findings.length} staged secret(s)`
          : `Clear to commit (staged: ${res.staged_findings.length}, working: ${res.working_findings.length})`,
      )
    } catch (e) {
      setScanOut(String(e))
    }
  }

  async function runReviewGate() {
    try {
      const msg = await api.validateReviewGate('author-a', 'reviewer-b', 'sha-1', 'sha-1', true)
      setReviewOut(msg)
    } catch (e) {
      setReviewOut(String(e))
    }
  }

  async function runSemver() {
    try {
      const lines = semverCommits
        .split('\n')
        .map((l) => l.trim())
        .filter(Boolean)
      const rec = await api.recommendReleaseVersion(semverBase, lines)
      setSemverOut(`${rec.current} -> ${rec.next} (${rec.bump}: ${rec.reason})`)
    } catch (e) {
      setSemverOut(String(e))
    }
  }

  async function runChangelog() {
    try {
      const merged = await api.mergeChangelogNotes(
        '<!-- MANUAL NOTES -->\nKeep manual migration warning.\n<!-- /MANUAL NOTES -->',
        semverCommits
          .split('\n')
          .map((l) => l.trim())
          .filter(Boolean),
      )
      setChangelogOut(merged)
    } catch (e) {
      setChangelogOut(String(e))
    }
  }

  return (
    <section className="nx-panel" aria-label="Engineering governance and release tools">
      <h3>Roadmap, Security &amp; Release Gates</h3>
      <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8, marginBottom: 8 }}>
        <button type="button" onClick={runScheduleDemo}>
          Compute Critical Path
        </button>
        <button type="button" onClick={runSecretScan}>
          Pre-Commit Secret Scan
        </button>
        <button type="button" onClick={runReviewGate}>
          Check Independent Review Gate
        </button>
      </div>
      {scheduleOut && <p role="status">{scheduleOut}</p>}
      {scanOut && <p role="status">{scanOut}</p>}
      {reviewOut && <p role="status">{reviewOut}</p>}

      <div style={{ display: 'flex', flexDirection: 'column', gap: 6, marginTop: 8 }}>
        <label>
          Base tag{' '}
          <input value={semverBase} onChange={(e) => setSemverBase(e.target.value)} />
        </label>
        <label>
          Commits (one per line)
          <textarea
            rows={2}
            value={semverCommits}
            onChange={(e) => setSemverCommits(e.target.value)}
          />
        </label>
        <div style={{ display: 'flex', gap: 8 }}>
          <button type="button" onClick={runSemver}>
            Recommend SemVer
          </button>
          <button type="button" onClick={runChangelog}>
            Merge Changelog Notes
          </button>
        </div>
      </div>
      {semverOut && <p role="status">{semverOut}</p>}
      {changelogOut && <pre style={{ maxHeight: 140, overflow: 'auto' }}>{changelogOut}</pre>}
    </section>
  )
}
