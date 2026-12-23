import { useState } from 'react'
import { api } from './api'
import type { AppSnapshot } from './types'

type DiagnosticData = {
  schema_version: number
  integrity_ok: boolean
  integrity_message: string
  project_count: number
  sprint_count: number
  issue_count: number
  active_sprint_mismatches: string[]
  shared_repo_groups: { normalized_repo_path: string; project_ids: string[] }[]
}

export function StorageHealthPanel({
  snap,
  refresh,
}: {
  snap: AppSnapshot
  refresh: (s: AppSnapshot) => void
}) {
  const [diag, setDiag] = useState<DiagnosticData | null>(null)
  const [capacityHours, setCapacityHours] = useState(30)
  const [capacity, setCapacity] = useState<{
    capacity_hours: number
    committed_hours: number
    excess_hours: number
    remaining_capacity_hours: number
    unknown_estimate_issue_ids: string[]
  } | null>(null)
  const [redactedJson, setRedactedJson] = useState('')
  const [status, setStatus] = useState('')
  const [busy, setBusy] = useState(false)

  const activeSprint = snap.sprints.find((s) => s.active) ?? null

  async function runDiagnose() {
    setBusy(true)
    try {
      const res = (await api.storageDiagnose()) as unknown as DiagnosticData
      setDiag(res)
      setStatus(res.integrity_ok ? 'SQLite integrity OK' : `Integrity issue: ${res.integrity_message}`)
    } catch (e) {
      setStatus(String(e))
    } finally {
      setBusy(false)
    }
  }

  async function runReconcile() {
    setBusy(true)
    try {
      const [nextSnap, reconciled] = await api.reconcileSprints()
      refresh(nextSnap)
      setStatus(`Reconciled ${reconciled.length} project(s)`)
      await runDiagnose()
    } catch (e) {
      setStatus(String(e))
      setBusy(false)
    }
  }

  async function runCapacity() {
    setBusy(true)
    try {
      const res = await api.sprintCapacity(capacityHours, activeSprint?.id ?? null)
      setCapacity(res)
      setStatus(
        res.excess_hours > 0
          ? `Over capacity by ${res.excess_hours}h`
          : `Remaining capacity: ${res.remaining_capacity_hours}h`,
      )
    } catch (e) {
      setStatus(String(e))
    } finally {
      setBusy(false)
    }
  }

  async function runExport() {
    setBusy(true)
    try {
      const res = await api.storageExportRedacted()
      setRedactedJson(JSON.stringify(res, null, 2))
      setStatus('Redacted diagnostic export generated')
    } catch (e) {
      setStatus(String(e))
    } finally {
      setBusy(false)
    }
  }

  return (
    <section className="nx-workspace" aria-label="Storage reliability and sprint capacity">
      <h3>Storage &amp; Sprint Reliability</h3>
      <div className="nx-tools">
        <button type="button" disabled={busy} onClick={runDiagnose}>
          Diagnose SQLite
        </button>
        <button type="button" disabled={busy} onClick={runReconcile}>
          Reconcile Active Sprints
        </button>
        <button type="button" disabled={busy} onClick={runExport}>
          Export Redacted Diagnostics
        </button>
      </div>
      {diag && (
        <div role="region" aria-label="Diagnostic summary">
          <p>
            Schema v{diag.schema_version} · Integrity: {diag.integrity_ok ? 'OK' : diag.integrity_message} ·{' '}
            {diag.project_count} projects · {diag.sprint_count} sprints · {diag.issue_count} issues
          </p>
          {diag.active_sprint_mismatches.length > 0 && (
            <p role="alert">Active sprint mismatches: {diag.active_sprint_mismatches.join('; ')}</p>
          )}
          {diag.shared_repo_groups.length > 0 && (
            <p>
              Shared repository groups:{' '}
              {diag.shared_repo_groups.map((g) => g.project_ids.join(' & ')).join(' | ')}
            </p>
          )}
        </div>
      )}
      <div className="nx-tools">
        <label>
          {activeSprint ? `Active sprint (${activeSprint.name}) capacity (h) ` : 'Project capacity (h) '}
          <input
            className="nx-days"
            type="number"
            min={0}
            max={1000}
            value={capacityHours}
            onChange={(e) => setCapacityHours(Number(e.target.value) || 0)}
          />
        </label>
        <button type="button" disabled={busy} onClick={runCapacity}>
          Check Capacity
        </button>
      </div>
      {capacity && (
        <p>
          Committed open work: {capacity.committed_hours}h / {capacity.capacity_hours}h
          {capacity.excess_hours > 0 ? ` · Excess: +${capacity.excess_hours}h` : ''}
          {capacity.unknown_estimate_issue_ids.length > 0
            ? ` · Unknown estimates: ${capacity.unknown_estimate_issue_ids.length}`
            : ''}
        </p>
      )}
      {redactedJson && <pre className="nx-patch">{redactedJson}</pre>}
      {status && <p role="status">{status}</p>}
    </section>
  )
}
