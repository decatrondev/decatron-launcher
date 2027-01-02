// Actualizar un modpack (L12): el aviso en la instancia y la ventana. Primero se elige la versión, después se
// ve qué cambia y qué se queda, y recién entonces se actualiza. Al terminar se instala Minecraft y el loader
// si cambiaron, con la misma ventana de Java de siempre.
import { useEffect, useMemo, useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Badge, Button, Checkbox, Modal, Notice, Progress } from '@launcher/ui/react'
import { api, errorCode, type Instance, type PackChange, type PackUpdatePreview, type PackUpdates } from './api'
import type { useVersionInstall } from './install'
import { LOADER_NAMES, loaderText, refFromView } from './loaders'
import { useStore } from './store'
import { formatBytes, rememberTaskName, useTasks } from './tasks'

type Installer = ReturnType<typeof useVersionInstall>

// No se pregunta a Modrinth cada vez que se abre la misma instancia.
const FRESH_MS = 10 * 60 * 1000
const seen = new Map<string, { at: number; found: Promise<PackUpdates> }>()
function updatesOf(i: Instance, again = false): Promise<PackUpdates> {
  const key = `${i.id}:${i.pack?.versionId}`
  const hit = seen.get(key)
  if (hit && !again && Date.now() - hit.at < FRESH_MS) return hit.found
  const found = api.packUpdates(i.id)
  found.catch(() => seen.delete(key))
  seen.set(key, { at: Date.now(), found })
  return found
}

/** Aviso de versión nueva en el detalle de una instancia que vino de un modpack. */
export function PackUpdateNotice({ instance: i, installer }: { instance: Instance; installer: Installer }) {
  const { t } = useTranslation()
  const [found, setFound] = useState<PackUpdates | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [checking, setChecking] = useState(false)
  // Lo encontrado al abrir la ventana: al terminar, la instancia ya no tiene versiones nuevas.
  const [open, setOpen] = useState<PackUpdates | null>(null)
  const pack = i.pack
  // El de una serie se actualiza desde la serie.
  const known = Boolean(pack?.source === 'modrinth' && pack.projectId && pack.versionId)

  const check = (again: boolean) => {
    setChecking(true)
    setError(null)
    return updatesOf(i, again).then(setFound).catch(e => setError(errorCode(e))).finally(() => setChecking(false))
  }
  // Al terminar de actualizar cambia la versión: se vuelve a mirar.
  useEffect(() => { setFound(null); if (known) check(false) }, [i.id, pack?.versionId])

  if (!pack) return null
  if (!known) return pack.source === 'modrinth' ? <p className="muted small">{t('packup.unknown')}</p> : null
  const next = found?.versions.find(v => v.id === found.suggested)
  return (
    <>
      {found?.gone && <Notice title={t('packup.goneTitle')}>{t('packup.goneBody')}</Notice>}
      {next && <Notice title={t('packup.title', { version: next.versionNumber })}>
        {t('packup.body', { name: pack.name })}{' '}
        <Button size="sm" variant="primary" onClick={() => setOpen(found)}>{t('packup.see')}</Button>
      </Notice>}
      {found && !found.gone && !next && (
        <p className="muted small" role="status">
          {t('packup.upToDate')}{' '}
          {found.versions.length > 0 && <Button size="sm" variant="ghost" onClick={() => setOpen(found)}>{t('packup.seeTests')}</Button>}
          <Button size="sm" variant="ghost" onClick={() => check(true)} disabled={checking}>{t('packup.check')}</Button>
        </p>
      )}
      {error && <p className="muted small" role="status">{t('packup.checkFailed')} <Button size="sm" variant="ghost" onClick={() => check(true)} disabled={checking}>{t('versions.retry')}</Button></p>}
      {open && <PackUpdateModal instance={i} found={open} installer={installer} onClose={() => setOpen(null)} />}
    </>
  )
}

type Step = 'choose' | 'loading' | 'preview' | 'running' | 'done'

function PackUpdateModal({ instance, found, installer, onClose }: { instance: Instance; found: PackUpdates; installer: Installer; onClose: () => void }) {
  const { t, i18n } = useTranslation()
  const tasks = useTasks()
  const { reload } = useStore()
  // Como estaba al abrir: al terminar, la instancia ya es la nueva.
  const [i] = useState(instance)
  const [step, setStep] = useState<Step>('choose')
  const [chosen, setChosen] = useState(found.suggested ?? found.versions[0]?.id ?? null)
  const [p, setPreview] = useState<PackUpdatePreview | null>(null)
  const [optional, setOptional] = useState<string[]>([])
  const [copy, setCopy] = useState(false)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [taskId, setTaskId] = useState<number | null>(null)
  const finished = useRef(false)
  const asked = useRef(0)
  const date = useMemo(() => new Intl.DateTimeFormat(i18n.language, { dateStyle: 'medium' }), [i18n.language])
  const bytes = (n: number) => formatBytes(n, i18n.language)
  const version = found.versions.find(v => v.id === chosen)
  const title = i.name

  const look = () => {
    if (!chosen) return
    const n = ++asked.current
    setStep('loading')
    setError(null)
    api.previewPackUpdate(i.id, chosen)
      .then(r => {
        if (n !== asked.current) return
        setPreview(r)
        setOptional([])
        setCopy(r.minecraft !== i.version)
        setStep('preview')
      })
      .catch(e => { if (n === asked.current) { setError(errorCode(e)); setStep('choose') } })
  }
  const back = () => { asked.current++; setError(null); setStep('choose') }

  const start = async () => {
    if (!chosen) return
    setBusy(true)
    setError(null)
    try {
      const id = await api.startPackUpdate(i.id, chosen, optional, copy ? copyName(t('packup.copySuffix'), i.name) : null)
      rememberTaskName(id, t('tasks.packup', { name: i.name }))
      setTaskId(id)
      setStep('running')
    } catch (e) {
      setError(errorCode(e))
    } finally {
      setBusy(false)
    }
  }

  const task = tasks.list.find(x => x.id === taskId)
  useEffect(() => {
    if (!task || !p) return
    if (task.state === 'done' && !finished.current) {
      finished.current = true
      reload()
      setStep('done')
      if (p.minecraft !== i.version || p.loader?.kind !== i.loader?.kind || p.loader?.version !== i.loader?.version) installer.install(p.minecraft, refFromView(p.loader))
    }
    if (task.state === 'cancelled') { setTaskId(null); setStep('preview') }
    if (task.state === 'failed') { setError(task.error ?? 'internal'); setTaskId(null); setStep('preview') }
  }, [task?.state])

  // El resumen puede ser largo: el error se trae a la vista.
  const failedRef = useRef<HTMLDivElement>(null)
  useEffect(() => { if (error) failedRef.current?.scrollIntoView({ block: 'nearest' }) }, [error])

  // La ventana de Java (si falta) va sola; al cerrarla vuelve esta.
  if (installer.modal) return null

  const actions = step === 'choose' ? <>
    <Button variant="ghost" onClick={onClose}>{t('versions.cancel')}</Button>
    <Button variant="primary" onClick={look} disabled={!chosen}>{t('packup.look')}</Button>
  </> : step === 'loading' ? <Button variant="ghost" onClick={back}>{t('packup.back')}</Button>
    : step === 'preview' ? <>
      <Button variant="ghost" onClick={back} disabled={busy}>{t('packup.back')}</Button>
      <Button variant="primary" onClick={start} disabled={busy || Boolean(p?.loaderError)}>{busy ? t('detail.working') : t('packup.confirm')}</Button>
    </> : step === 'running' ? <Button variant="ghost" onClick={() => task && api.cancelTask(task.id)} disabled={!task || task.phase === 'finishing'}>{t('import.cancelRun')}</Button>
      : <Button variant="primary" onClick={onClose}>{t('import.close')}</Button>

  const failed = error && (
    <div ref={failedRef}>
      <Notice tone="warn" title={t('packup.failedTitle')}>{t(`errors.${error}`, { defaultValue: t('errors.internal') })}</Notice>
    </div>
  )
  const known = task?.phase === 'files' && task.totalBytes > 0
  const nothing = p && !p.updated.length && !p.added.length && !p.removed.length && !p.settings
  return (
    <Modal size="wide" title={t(step === 'done' ? 'packup.doneTitle' : 'packup.modalTitle', { name: title })} onClose={() => { if (step !== 'running' && !busy) onClose() }} actions={actions}>
      {step === 'choose' && (
        <>
          <p>{t('packup.chooseBody', { version: i.pack?.version ?? '' })}</p>
          {failed}
          <div className="pick-list pick-list--short" role="radiogroup" aria-label={t('explore.packVersions')}>
            {found.versions.slice(0, 30).map(v => (
              <button key={v.id} type="button" role="radio" aria-checked={v.id === chosen} className="pick-item" onClick={() => setChosen(v.id)}>
                <b>{v.versionNumber}</b>
                {v.id === found.suggested && <Badge tone="accent">{t('loaders.recommended')}</Badge>}
                {v.versionType !== 'release' && <Badge tone="warn">{t('loaders.test')}</Badge>}
                <small className="muted">
                  {[v.gameVersions.join(', '), v.loaders.map(l => LOADER_NAMES[l] ?? l).join(', ')].filter(Boolean).join(' · ')}
                  {v.date ? ` · ${date.format(new Date(v.date))}` : ''}
                </small>
              </button>
            ))}
          </div>
          <p className="muted small">{t('packup.chooseHint')}</p>
        </>
      )}

      {step === 'loading' && <Progress label={t('packup.comparing')} />}

      {step === 'preview' && p && (
        <>
          <div className="import-head">
            <Badge>{i.pack?.version ?? '—'}</Badge>
            <span aria-hidden="true">→</span>
            <Badge tone="accent">{version?.versionNumber}</Badge>
          </div>
          {failed}
          {p.loaderError && (
            <Notice tone="warn" title={t('import.loaderMissingTitle')}>
              {p.loaderError === 'loader_version_missing'
                ? t('import.loaderMissingBody', { version: p.loaderWanted, mc: p.minecraft })
                : t(`errors.${p.loaderError}`, { defaultValue: t('errors.internal') })}
            </Notice>
          )}
          <ul className="import-facts">
            <li>{p.minecraft === i.version ? t('packup.sameMinecraft', { mc: i.version }) : t('packup.newMinecraft', { from: i.version, to: p.minecraft })}</li>
            {!p.loaderError && loaderText(t, p.loader) !== loaderText(t, i.loader) && <li>{t('packup.newLoader', { from: loaderText(t, i.loader), to: loaderText(t, p.loader) })}</li>}
            {p.settings > 0 && <li>{t('packup.settings', { count: p.settings })}</li>}
            {p.downloadSize > 0 && <li>{t('packup.download', { size: bytes(p.downloadSize) })}</li>}
            {nothing && <li>{t('packup.nothing')}</li>}
          </ul>
          <Changes label={t('packup.updated', { count: p.updated.length })} rows={p.updated} />
          <Changes label={t('packup.added', { count: p.added.length })} rows={p.added} />
          <Changes label={t('packup.removed', { count: p.removed.length })} rows={p.removed} />

          <Notice title={t('packup.staysTitle')}>
            {[t('packup.staysBody'), p.own > 0 && t('packup.own', { count: p.own })].filter(Boolean).join(' ')}
          </Notice>
          <Changes label={t('packup.leftOut', { count: p.leftOut.length })} rows={p.leftOut} />
          {p.unfit.length > 0 && <Notice tone="warn" title={t('packup.unfitTitle', { count: p.unfit.length })}>{t('packup.unfitBody', { list: p.unfit.join(', ') })}</Notice>}
          {p.saved.length > 0 && (
            <details className="pack-changes">
              <summary>{t('packup.saved', { count: p.saved.length })}</summary>
              <p className="muted small">{t('packup.savedBody')}</p>
              <ul>{p.saved.map(f => <li key={f}><code>{f}</code></li>)}</ul>
            </details>
          )}
          {p.optional.length > 0 && (
            <fieldset className="import-optional">
              <legend className="ui-field-label">{t('import.optionalTitle')}</legend>
              <p className="muted small">{t('import.optionalBody')}</p>
              {p.optional.map(f => (
                <Checkbox key={f.path} label={`${f.path} · ${bytes(f.size)}`} checked={optional.includes(f.path)}
                  onChange={on => setOptional(o => on ? [...o, f.path] : o.filter(x => x !== f.path))} />
              ))}
            </fieldset>
          )}
          {p.blocked.length > 0 && (
            <>
              <Notice tone="warn" title={t('import.blockedTitle', { count: p.blocked.length })}>{t('import.blockedBody')}</Notice>
              <ul className="import-list">{p.blocked.map(b => <li key={b.path}><code>{b.path}</code> · {t(`import.blocked.${b.reason}`)}</li>)}</ul>
            </>
          )}

          <div className="pack-copy">
            <Checkbox label={t('packup.copy', { size: bytes(p.instanceSize) })} checked={copy} onChange={setCopy} />
            <small className="muted">{t(p.minecraft === i.version ? 'packup.copyHint' : 'packup.copyHintMinecraft')}</small>
          </div>
        </>
      )}

      {step === 'running' && (
        <>
          <p>{t('packup.running', { name: title })}</p>
          <Progress label={t('packup.modalTitle', { name: title })} value={known && task ? task.doneBytes / task.totalBytes : undefined} />
          <p className="muted small">{known && task ? t('tasks.bytes', { done: bytes(task.doneBytes), total: bytes(task.totalBytes) }) : t(`tasks.phase.${task?.phase ?? 'metadata'}`)}</p>
          <p className="muted small">{t('packup.runningHint')}</p>
        </>
      )}

      {step === 'done' && p && (
        <>
          {installer.notice
            ? <Notice tone="warn" title={installer.notice.title}>{installer.notice.body}</Notice>
            : <p>{t('packup.doneBody', { version: version?.versionNumber })}</p>}
          {copy && <p className="small">{t('packup.doneCopy', { name: copyName(t('packup.copySuffix'), i.name) })}</p>}
          {p.saved.length > 0 && <p className="small">{t('packup.savedBody')}</p>}
        </>
      )}
    </Modal>
  )
}

/** «Serie (antes de actualizar)», recortando el nombre si no entra en 48 letras. */
function copyName(suffix: string, name: string): string {
  const letters = Array.from(name)
  return `${letters.slice(0, 48 - Array.from(suffix).length - 1).join('').trim()} ${suffix}`
}

/** Una lista que se abre: puede tener más de cien mods. */
function Changes({ label, rows }: { label: string; rows: PackChange[] }) {
  if (rows.length === 0) return null
  return (
    <details className="pack-changes">
      <summary>{label}</summary>
      <ul>
        {rows.map((r, n) => (
          <li key={n}>
            {r.title && <b>{r.title}</b>}
            <small className="muted">{[r.from, r.to].filter(Boolean).join(' → ')}</small>
          </li>
        ))}
      </ul>
    </details>
  )
}
