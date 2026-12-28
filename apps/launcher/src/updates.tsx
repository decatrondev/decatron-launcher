// Actualizaciones del launcher (L8): el aviso de versión nueva y la sección de Ajustes.
import { createContext, useContext, useEffect, useState, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { Button, Modal, Notice, Progress, Segmented } from '@launcher/ui/react'
import { api, errorCode, onUpdate, type UpdateChannel, type UpdateView } from './api'
import { useGames } from './games'
import { useTasks } from './tasks'
import tauriConf from '../src-tauri/tauri.conf.json'

/** Identificador de la app (el del Flatpak), para el comando de actualizar. */
const APP_ID = tauriConf.identifier

type State = {
  u: UpdateView | null
  error: string | null
  run: (p: Promise<UpdateView>) => void
}

const Ctx = createContext<State | null>(null)

export function UpdatesProvider({ children }: { children: ReactNode }) {
  const [u, setU] = useState<UpdateView | null>(null)
  const [error, setError] = useState<string | null>(null)
  useEffect(() => {
    // Le dice al programa que la ventana ya se dibujó (una versión recién instalada queda confirmada).
    api.ready().catch(() => {})
    api.update().then(setU).catch(() => {})
    return onUpdate(setU)
  }, [])
  const run = (p: Promise<UpdateView>) => { setError(null); p.then(setU).catch(e => setError(errorCode(e))) }
  return <Ctx.Provider value={{ u, error, run }}>{children}<UpdateNotice u={u} run={run} /></Ctx.Provider>
}

function useUpdates(): State {
  const s = useContext(Ctx)
  if (!s) throw new Error('UpdatesProvider')
  return s
}

/** Por qué no se puede actualizar en este momento. */
function useBlocked(): 'playing' | 'busy' | null {
  const { games } = useGames()
  const tasks = useTasks()
  if (games.length > 0) return 'playing'
  return tasks.list.some(x => x.state === 'running') ? 'busy' : null
}

function Notes({ u }: { u: UpdateView }) {
  const { t, i18n } = useTranslation()
  const notes = u.notes && (i18n.language === 'en' ? u.notes.en : u.notes.es)
  const lines = notes?.split('\n').map(l => l.trim()).filter(Boolean) ?? []
  if (lines.length === 0) return null
  return (
    <>
      <p><b>{t('update.whatsNew')}</b></p>
      <ul className="update-notes">{lines.map((l, n) => <li key={n}>{l}</li>)}</ul>
    </>
  )
}

/** Aviso de versión nueva. Con un juego abierto o descargas en curso espera a que terminen. */
function UpdateNotice({ u, run }: { u: UpdateView | null; run: State['run'] }) {
  const { t } = useTranslation()
  const blocked = useBlocked()
  // «Después» vale hasta cerrar el launcher.
  const [later, setLater] = useState<string | null>(null)
  if (!u) return null
  if (u.stage === 'applying') {
    return (
      <Modal title={t('update.applyingTitle')} onClose={() => {}} actions={null}>
        <p role="status">{t('update.applyingBody')}</p>
        <Progress label={t('update.applyingTitle')} />
      </Modal>
    )
  }
  if (u.stage === 'available' && u.version && later !== u.version) {
    const close = () => setLater(u.version)
    return (
      <Modal title={t('update.title', { version: u.version })} onClose={close}
        actions={<Button variant="primary" onClick={close}>{t('update.understood')}</Button>}>
        <p>{t(u.forced ? 'update.systemForcedBody' : 'update.systemBody', { current: u.current })}</p>
        <code className="update-command">{t('update.systemCommand', { id: APP_ID })}</code>
        <Notes u={u} />
      </Modal>
    )
  }
  if (u.stage !== 'ready' || blocked || !u.version || (later === u.version && !u.forced)) return null
  const close = () => { if (!u.forced) setLater(u.version) }
  return (
    <Modal title={t('update.title', { version: u.version })} onClose={close}
      actions={<>
        {!u.forced && <Button onClick={close}>{t('update.later')}</Button>}
        <Button variant="primary" onClick={() => run(api.applyUpdate())}>{t('update.now')}</Button>
      </>}>
      <p>{t(u.forced ? 'update.forcedBody' : 'update.body', { current: u.current })}</p>
      <Notes u={u} />
      <p className="small">{t('update.safe')}</p>
    </Modal>
  )
}

/** Copia de Flatpak: la instala el sistema; aquí solo se avisa y se busca. */
function SystemSetting() {
  const { t, i18n } = useTranslation()
  const { u, run } = useUpdates()
  if (!u) return null
  const when = u.checkedAt && new Date(u.checkedAt * 1000).toLocaleString(i18n.language, { dateStyle: 'medium', timeStyle: 'short' })
  return (
    <>
      <small className="muted">{t(u.channel === 'pruebas' ? 'update.systemTest' : 'update.systemStable')}</small>
      {u.error && <Notice tone="warn" title={t('update.errorTitle')}>{t(`update.errors.${u.error}`, { defaultValue: t('update.errors.check_failed') })}</Notice>}
      {u.stage === 'available' && u.version && (
        <Notice title={t('update.title', { version: u.version })}>{t('update.systemHow')} <code className="update-command">{t('update.systemCommand', { id: APP_ID })}</code></Notice>
      )}
      <small className="muted" role="status">
        {u.stage === 'checking' ? t('update.checking') : u.stage === 'available' || u.error ? '' : when ? t('update.upToDate', { when }) : t('update.notYet')}
      </small>
      <div className="setting-actions">
        <Button size="sm" disabled={u.stage === 'checking'} onClick={() => run(api.checkUpdate())}>{t('update.check')}</Button>
      </div>
    </>
  )
}

/** Sección «Actualizaciones» de Ajustes. */
export function UpdateSetting() {
  const { t, i18n } = useTranslation()
  const { u, error, run } = useUpdates()
  const blocked = useBlocked()
  if (!u) return null
  const busy = u.stage === 'checking' || u.stage === 'downloading' || u.stage === 'applying'
  const when = u.checkedAt && new Date(u.checkedAt * 1000).toLocaleString(i18n.language, { dateStyle: 'medium', timeStyle: 'short' })
  return (
    <div className="setting setting--stack">
      <span><b>{t('update.setting')}</b><small>{t('update.current', { version: u.current })}</small></span>
      {u.stage === 'disabled' ? <small className="muted">{t('update.disabled')}</small> : u.system ? <SystemSetting /> : (
        <>
          <Segmented<UpdateChannel> label={t('update.channel')} value={u.channel} onChange={c => run(api.setUpdateChannel(c))}
            options={[{ value: 'estable', label: t('update.channelStable') }, { value: 'pruebas', label: t('update.channelTest') }]} />
          <small className="muted">{t(u.channel === 'pruebas' ? 'update.channelTestNote' : 'update.channelStableNote')}</small>
          {u.error && <Notice tone="warn" title={t('update.errorTitle')}>{t(`update.errors.${u.error}`, { defaultValue: t('update.errors.check_failed') })}</Notice>}
          {error && <Notice tone="warn" title={t('update.errorTitle')}>{t(error === 'playing' || error === 'busy' ? `update.blocked.${error}` : `errors.${error}`, { defaultValue: t('errors.internal') })}</Notice>}
          {u.paused && <Notice title={t('update.pausedTitle', { version: u.paused })}>{t('update.pausedBody')}</Notice>}
          {u.stage === 'downloading' && <Progress label={t('update.downloading')} value={u.percent / 100} />}
          <small className="muted" role="status">
            {u.stage === 'checking' ? t('update.checking')
              : u.stage === 'downloading' ? t('update.downloadingVersion', { version: u.version, percent: u.percent })
              : u.stage === 'ready' ? t(blocked ? `update.blocked.${blocked}` : 'update.ready', { version: u.version })
              : u.error || u.paused ? '' : when ? t('update.upToDate', { when }) : t('update.notYet')}
          </small>
          <div className="setting-actions">
            {u.stage === 'ready'
              ? <Button size="sm" variant="primary" disabled={blocked !== null} onClick={() => run(api.applyUpdate())}>{t('update.now')}</Button>
              : <Button size="sm" disabled={busy} onClick={() => run(api.checkUpdate())}>{t('update.check')}</Button>}
          </div>
        </>
      )}
    </div>
  )
}
