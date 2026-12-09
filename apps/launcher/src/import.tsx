// Importar (L6): un modpack de Modrinth (.mrpack, desde un archivo o desde Explorar) o una instancia de
// MultiMC o Prism (carpeta o zip). La ventana muestra antes qué trae, qué se baja y qué no se puede traer;
// al terminar instala Minecraft y el loader pasando por la ventana de Java, como al crear una instancia.
import { useEffect, useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Badge, Button, Checkbox, Field, Modal, Notice, Progress } from '@launcher/ui/react'
import { api, errorCode, pickPath, type ImportPreview, type ImportStarted } from './api'
import { useStore, formatMb } from './store'
import { formatBytes, rememberTaskName, useTasks } from './tasks'
import { loaderText, refFromView } from './loaders'
import { useVersionInstall } from './install'
import { FolderIcon } from './shell/icons'

/** Qué abrir: nada (elegir), una ruta (soltada sobre la ventana) o una vista previa ya hecha (Explorar). */
export type ImportRequest = { path?: string; preview?: ImportPreview }

const NAME_MAX = 48
const LIST_MAX = 8

type Step = 'pick' | 'loading' | 'preview' | 'running' | 'done'

export function ImportModal({ request, onClose, onShow }: { request: ImportRequest; onClose: () => void; onShow: (id: string) => void }) {
  const { t, i18n } = useTranslation()
  const tasks = useTasks()
  const { reload } = useStore()
  const installer = useVersionInstall()
  const [step, setStep] = useState<Step>(request.preview ? 'preview' : request.path ? 'loading' : 'pick')
  const [preview, setPreview] = useState<ImportPreview | null>(request.preview ?? null)
  const [error, setError] = useState<string | null>(null)
  const [name, setName] = useState(request.preview?.name.slice(0, NAME_MAX) ?? '')
  const [optional, setOptional] = useState<string[]>([])
  const [started, setStarted] = useState<ImportStarted | null>(null)
  const [busy, setBusy] = useState(false)
  const installedOnce = useRef(false)
  const bytes = (n: number) => formatBytes(n, i18n.language)

  const inspect = (path: string) => {
    setStep('loading')
    setError(null)
    api.inspectImport(path)
      .then(p => { setPreview(p); setName(p.name.slice(0, NAME_MAX)); setOptional([]); setStep('preview') })
      .catch(e => { setError(errorCode(e)); setStep('pick') })
  }

  useEffect(() => { if (request.path && !request.preview) inspect(request.path) }, [])

  const choose = async (directory: boolean) => {
    const path = await pickPath(directory
      ? { directory: true, title: t('import.pickFolder') }
      : { directory: false, title: t('import.pickFile'), filters: [{ name: t('import.filterName'), extensions: ['mrpack', 'zip'] }] })
    if (path) inspect(path)
  }

  const start = async () => {
    if (!preview) return
    setBusy(true)
    setError(null)
    try {
      const s = await api.startImport(preview, name, optional)
      rememberTaskName(s.task, t('tasks.import', { name: name.trim() }))
      setStarted(s)
      setStep('running')
    } catch (e) {
      setError(errorCode(e))
    } finally {
      setBusy(false)
    }
  }

  const task = started ? tasks.list.find(x => x.id === started.task) : undefined
  // Al terminar: la instancia aparece y se instala lo que le falta (Minecraft y el loader).
  useEffect(() => {
    if (!task || !preview) return
    if (task.state === 'done' && !installedOnce.current) {
      installedOnce.current = true
      reload()
      setStep('done')
      installer.install(preview.minecraft, refFromView(preview.loader))
    }
    if (task.state === 'cancelled') { setStarted(null); setStep('preview') }
    if (task.state === 'failed') { setError(task.error ?? 'internal'); setStarted(null); setStep('preview') }
  }, [task?.state])

  // La ventana de Java (si falta) va sola; al cerrarla vuelve esta.
  if (installer.modal) return <>{installer.modal}</>

  const nameOk = name.trim().length > 0 && name.trim().length <= NAME_MAX
  const canImport = Boolean(preview && !preview.loaderError && nameOk && !busy)
  const running = step === 'running'
  const close = () => { if (!running) onClose() }

  const actions = step === 'preview' ? <>
    <Button variant="ghost" onClick={onClose}>{t('versions.cancel')}</Button>
    <Button variant="primary" onClick={start} disabled={!canImport}>{busy ? t('detail.working') : t('import.confirm')}</Button>
  </> : step === 'running' ? <>
    <Button variant="ghost" onClick={() => task && api.cancelTask(task.id)} disabled={!task}>{t('import.cancelRun')}</Button>
  </> : step === 'done' ? <>
    <Button variant="ghost" onClick={onClose}>{t('import.close')}</Button>
    {started && <Button variant="primary" onClick={() => onShow(started.folder)}>{t('import.show')}</Button>}
  </> : <Button variant="ghost" onClick={onClose}>{t('versions.cancel')}</Button>

  const known = task?.phase === 'files' && task.totalBytes > 0
  return (
    <Modal size="wide" title={step === 'done' ? t('import.doneTitle', { name: name.trim() }) : t('import.title')} onClose={close} actions={actions}>
      {step === 'pick' && (
        <>
          <p>{t('import.pickBody')}</p>
          <div className="import-sources">
            <button type="button" className="import-source" onClick={() => choose(false)}>
              <b>{t('import.fileTitle')}</b>
              <small className="muted">{t('import.fileBody')}</small>
            </button>
            <button type="button" className="import-source" onClick={() => choose(true)}>
              <b><FolderIcon /> {t('import.folderTitle')}</b>
              <small className="muted">{t('import.folderBody')}</small>
            </button>
          </div>
          <p className="muted small">{t('import.dropHint')}</p>
          <p className="muted small">{t('import.curseforgeLater')}</p>
        </>
      )}
      {step === 'loading' && <Progress label={t('import.reading')} />}
      {error && <Notice tone="warn" title={t('import.failedTitle')}>{t(`errors.${error}`, { defaultValue: t('errors.internal') })}</Notice>}

      {step === 'preview' && preview && (
        <>
          <div className="import-head">
            <Badge tone="accent">{t(`import.kind.${preview.kind}`)}</Badge>
            {preview.packVersion && <Badge>{t('import.packVersion', { version: preview.packVersion })}</Badge>}
            <span className="muted small">{t('instances.versionLine', { version: preview.minecraft })} · {preview.loader ? loaderText(t, preview.loader) : preview.loaderWanted ?? t('loaders.vanilla')}</span>
          </div>
          {preview.summary && <p className="small">{preview.summary}</p>}
          <Field showLabel label={t('create.name')} value={name} maxLength={NAME_MAX} data-autofocus
            onChange={e => setName(e.target.value)} invalid={!nameOk} hint={nameOk ? t('import.nameHint') : t('errors.bad_name')} />

          {preview.loaderError && (
            <Notice tone="warn" title={t('import.loaderMissingTitle')}>
              {preview.loaderError === 'loader_version_missing'
                ? t('import.loaderMissingBody', { version: preview.loaderWanted, mc: preview.minecraft })
                : t(`errors.${preview.loaderError}`, { defaultValue: t('errors.internal') })}
            </Notice>
          )}

          <ul className="import-facts">
            {preview.kind === 'mrpack' && <li>{t('import.downloads', { count: preview.files, size: bytes(preview.downloadSize) })}</li>}
            {preview.copyFiles > 0 && <li>{t(preview.kind === 'mrpack' ? 'import.copyPack' : 'import.copyGame', { count: preview.copyFiles, size: bytes(preview.copyBytes) })}</li>}
            {preview.kind === 'mmc' && preview.copyFiles === 0 && <li>{t('import.copyNothing')}</li>}
            {preview.kind === 'mmc' && <li>{preview.memory.mode === 'fixed' ? t('import.memoryFixed', { size: formatMb(preview.memory.mb, i18n.language) }) : t('import.memoryAuto')}</li>}
            {preview.kind === 'mmc' && preview.jvmArgs && <li>{t('import.args', { args: preview.jvmArgs })}</li>}
            <li>{t('import.thenInstall', { mc: preview.minecraft, loader: preview.loader ? loaderText(t, preview.loader) : t('loaders.vanilla') })}</li>
          </ul>

          {preview.optional.length > 0 && (
            <fieldset className="import-optional">
              <legend className="ui-field-label">{t('import.optionalTitle')}</legend>
              <p className="muted small">{t('import.optionalBody')}</p>
              {preview.optional.map(f => (
                <Checkbox key={f.path} label={`${f.path} · ${bytes(f.size)}`} checked={optional.includes(f.path)}
                  onChange={on => setOptional(o => on ? [...o, f.path] : o.filter(x => x !== f.path))} />
              ))}
            </fieldset>
          )}

          {preview.blocked.length > 0 && (
            <>
              <Notice tone="warn" title={t('import.blockedTitle', { count: preview.blocked.length })}>{t('import.blockedBody')}</Notice>
              <ul className="import-list">
                {preview.blocked.slice(0, LIST_MAX).map(b => <li key={b.path}><code>{b.path}</code> · {t(`import.blocked.${b.reason}`)}</li>)}
                {preview.blocked.length > LIST_MAX && <li>{t('import.andMore', { count: preview.blocked.length - LIST_MAX })}</li>}
              </ul>
            </>
          )}
          {preview.unknown.length > 0 && <Notice tone="warn" title={t('import.unknownTitle')}>{t('import.unknownBody', { list: preview.unknown.join(', ') })}</Notice>}
          {preview.unsupported.length > 0 && <Notice tone="warn" title={t('import.unsupportedTitle')}>{t('import.unsupportedBody', { list: preview.unsupported.join(', ') })}</Notice>}
          {preview.dropped.length > 0 && (
            <Notice title={t('import.droppedTitle')}>{preview.dropped.map(d => t(`import.dropped.${d}`)).join(' ')}</Notice>
          )}
          {preview.skipped > 0 && <Notice tone="warn" title={t('import.skippedTitle', { count: preview.skipped })}>{t('import.skippedBody')}</Notice>}
          {preview.kind === 'mmc' && <p className="muted small">{t('import.originalUntouched')}</p>}
        </>
      )}

      {step === 'running' && (
        <>
          <p>{t('import.running', { name: name.trim() })}</p>
          <Progress label={t('import.title')} value={known && task ? task.doneBytes / task.totalBytes : undefined} />
          <p className="muted small">{known && task ? t('tasks.bytes', { done: bytes(task.doneBytes), total: bytes(task.totalBytes) }) : t(`tasks.phase.${task?.phase ?? 'metadata'}`)}</p>
          <p className="muted small">{t('import.runningHint')}</p>
        </>
      )}

      {step === 'done' && preview && (
        <>
          {installer.notice
            ? <Notice tone="warn" title={installer.notice.title}>{installer.notice.body}</Notice>
            : <p>{t('import.doneBody', { mc: preview.minecraft, loader: preview.loader ? loaderText(t, preview.loader) : t('loaders.vanilla') })}</p>}
          {preview.blocked.length > 0 && <p className="small">{t('import.doneBlocked', { count: preview.blocked.length })}</p>}
        </>
      )}
    </Modal>
  )
}
