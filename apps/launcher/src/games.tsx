// Partidas abiertas: abrir el juego, detenerlo y saber cómo se cerró. Lo usan el panel derecho y el detalle.
import { createContext, useCallback, useContext, useEffect, useRef, useState, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { Button, Modal, Notice } from '@launcher/ui/react'
import brand from '@brand'
import { api, errorCode, onGameEnded, onGames, type Game, type Instance } from './api'
import { useAccounts } from './accounts'
import { refFromView } from './loaders'
import { isReady, useInstalling, useStore } from './store'
import { rememberTaskName, useTasks } from './tasks'
import { useVersionInstall } from './install'
import { openSeries } from './views/series/open'
import { CloseIcon, PlayIcon } from './shell/icons'

type Problem = { id: string; kind: 'error'; code: string } | { id: string; kind: 'crash'; code: number | null }
  /** Se abrió, pero sin entrar al servidor de la serie. */
  | { id: string; kind: 'note'; code: string }

/** Lo que se está preparando para una serie. */
export type Preparing = {
  code: string; draft: boolean; task: number | null; busy: boolean; error: string | null; blocked: string[]
  /** Archivos que subió el streamer: no se instala nada hasta que la persona los acepte. */
  ask: { sha1: string; files: string[] } | null
}

type State = {
  games: Game[]
  play: (i: Instance) => void
  problem: Problem | null
  dismiss: () => void
  logOf: string | null
  showLog: (id: string | null) => void
  installer: ReturnType<typeof useVersionInstall>
  preparing: Preparing | null
  prepare: (code: string, draft?: boolean) => void
}

const Ctx = createContext<State | null>(null)

export function GamesProvider({ children }: { children: ReactNode }) {
  const [games, setGames] = useState<Game[]>([])
  const [problem, setProblem] = useState<Problem | null>(null)
  const [logOf, showLog] = useState<string | null>(null)
  const { setView } = useAccounts()
  const { t } = useTranslation()
  const { reload } = useStore()
  const installer = useVersionInstall()

  useEffect(() => {
    api.games().then(setGames).catch(() => {})
    const a = onGames(setGames)
    const b = onGameEnded(e => {
      if (e.how === 'crashed') setProblem({ id: e.id, kind: 'crash', code: e.code })
      // Al jugar se llena la carpeta del juego.
      reload()
    })
    return () => { a(); b() }
  }, [reload])

  const play = useCallback((i: Instance) => {
    setProblem(null)
    installer.setNotice(null)
    const install = () => installer.install(i.version, refFromView(i.loader))
    if (!isReady(i)) { install(); return }
    api.play(i.id).then(r => {
      // La primera vez, una serie con su aspecto le agrega Fabric.
      reload()
      const note = r.withoutServer ?? (r.withoutLook ? 'series_without_look' : null)
      if (note) setProblem({ id: i.id, kind: 'note', code: note })
    }).catch(e => {
      const code = errorCode(e)
      if (code === 'cancelled') return
      setProblem({ id: i.id, kind: 'error', code })
      // Falta algo en el equipo: se instala o repara (y, si es Java, se pregunta).
      if (code === 'files_missing' || code === 'java_missing') install()
      // Puede haber cambiado el estado de la cuenta.
      else api.accounts().then(setView).catch(() => {})
    })
  }, [installer, setView, reload])

  // Preparar una serie sigue aunque se cambie de pantalla: primero la instancia y después Minecraft y el loader.
  const tasks = useTasks()
  const [preparing, setPreparing] = useState<Preparing | null>(null)
  const folder = useRef('')
  const finish = () => {
    setPreparing(p => p && { ...p, busy: false })
    reload()
    api.instances().then(list => {
      const i = list.find(x => x.id === folder.current)
      if (i && !isReady(i)) installer.install(i.version, refFromView(i.loader))
    }).catch(() => {})
  }
  const prepare = (code: string, draft = false, accept: string | null = null) => {
    if (preparing?.busy) return
    setProblem(null)
    installer.setNotice(null)
    const base = { code, draft, task: null, busy: true, error: null, blocked: [], ask: null }
    setPreparing(base)
    api.prepareSeries(code, draft ? t('series.draft.instance') : null, accept).then(r => {
      if (r.ask) { setPreparing({ ...base, busy: false, ask: r.ask }); return }
      folder.current = r.folder
      if (r.task !== null) rememberTaskName(r.task, t('tasks.series'))
      setPreparing({ ...base, task: r.task, blocked: r.blocked.map(b => b.path) })
      if (r.task === null) finish()
    }).catch(e => setPreparing({ ...base, busy: false, error: errorCode(e) }))
  }
  const step = tasks.list.find(x => x.id === preparing?.task)
  useEffect(() => {
    if (!preparing?.busy || !step) return
    if (step.state === 'done') finish()
    if (step.state === 'cancelled') setPreparing(null)
    if (step.state === 'failed') setPreparing({ ...preparing, busy: false, error: step.error ?? 'internal' })
  }, [step?.state, preparing?.task])

  return (
    <Ctx.Provider value={{ games, play, problem, dismiss: () => setProblem(null), logOf, showLog, installer, preparing, prepare: (code, draft) => prepare(code, draft) }}>
      {children}
      {installer.modal}
      {preparing?.ask && <AcceptFiles files={preparing.ask.files} onClose={() => setPreparing(null)} onAccept={() => prepare(preparing.code, preparing.draft, preparing.ask!.sha1)} />}
      {logOf && <LogModal id={logOf} onClose={() => showLog(null)} />}
    </Ctx.Provider>
  )
}

/** Lo que trae el modpack sin venir de Modrinth: se enseña antes de instalar nada. */
function AcceptFiles({ files, onClose, onAccept }: { files: string[]; onClose: () => void; onAccept: () => void }) {
  const { t } = useTranslation()
  return (
    <Modal title={t('series.ask.title')} onClose={onClose}
      actions={<>
        <Button data-autofocus onClick={onClose}>{t('accounts.cancel')}</Button>
        <Button variant="primary" onClick={onAccept}>{t('series.ask.accept')}</Button>
      </>}>
      <p>{t('series.ask.body', { count: files.length })}</p>
      <ul className="series-files" tabIndex={0}>{files.map((f, i) => <li key={i}>{f}</li>)}</ul>
      <p className="muted small">{t('series.ask.hint')}</p>
    </Modal>
  )
}

export function useGames(): State {
  const s = useContext(Ctx)
  if (!s) throw new Error('GamesProvider')
  return s
}

/** JUGAR / Preparando… / Detener de una instancia. */
export function PlayButton({ instance: i, big, onNeedAccount }: { instance: Instance | undefined; big?: boolean; onNeedAccount: () => void }) {
  const { t } = useTranslation()
  const { games, play } = useGames()
  const { active, view } = useAccounts()
  const installing = useInstalling()
  const tasks = useTasks()
  const [asking, setAsking] = useState(false)
  const game = i && games.find(g => g.id === i.id)
  const size = big ? { size: 'lg' as const, block: true } : { size: 'sm' as const }
  // Si el juego se cierra solo, la pregunta ya no tiene sentido.
  useEffect(() => { if (!game) setAsking(false) }, [game])

  if (game && i) {
    const starting = game.state !== 'running'
    return (
      <>
        <Button {...size} variant={starting ? 'soft' : 'outline'} aria-label={t(starting ? 'play.cancelLabel' : 'play.stopLabel', { name: i.name })}
          onClick={() => { if (starting) api.stopGame(i.id); else setAsking(true) }}>
          <CloseIcon /> {t(game.state === 'look' ? (big ? 'play.startingLookShort' : 'play.startingLook') : starting ? 'play.starting' : 'play.stop')}
        </Button>
        {asking && (
          <Modal title={t('play.stopTitle', { name: i.name })} onClose={() => setAsking(false)}
            actions={<>
              <Button data-autofocus onClick={() => setAsking(false)}>{t('play.keep')}</Button>
              <Button variant="primary" onClick={() => { setAsking(false); api.stopGame(i.id) }}>{t('play.stopConfirm')}</Button>
            </>}>
            <p>{t('play.stopBody')}</p>
          </Modal>
        )}
      </>
    )
  }
  const busy = Boolean(i) && (installing(i!) || tasks.byTarget('mod', i!.id)?.state === 'running')
  const ready = i && isReady(i)
  return (
    <Button {...size} variant="primary" disabled={!i || busy || view === null} aria-describedby={big ? 'play-hint' : undefined}
      aria-label={i && !big ? t('play.playLabel', { name: i.name }) : undefined}
      onClick={() => { if (!i) return; if (ready && !active) onNeedAccount(); else play(i) }}>
      <PlayIcon /> {t(busy ? 'play.installing' : ready || !i ? (big ? 'panel.play' : 'play.play') : 'play.install')}
    </Button>
  )
}

/** Qué salió mal al jugar, con cómo seguir. */
export function PlayProblem({ onAccounts, onSeries }: { onAccounts: () => void; onSeries: () => void }) {
  const { t, i18n } = useTranslation()
  const { problem, dismiss, showLog, installer } = useGames()
  const notice = installer.notice && <Notice tone="warn" title={installer.notice.title}>{installer.notice.body}</Notice>
  const { instances } = useStore()
  if (!problem) return notice || null
  const p = problem
  // Los errores de jugar tienen su texto; los de la cuenta, el de Cuentas; el resto, el general.
  const pick = (part: 'title' | 'body') => p.kind === 'crash'
    ? t(`play.crash${part === 'title' ? 'Title' : 'Body'}`, { name: instances?.find(i => i.id === p.id)?.name ?? p.id })
    : t([`playErrors.${p.code}.${part}`, `accountErrors.${p.code}.${part}`], { contact: brand.contact, defaultValue: part === 'title' ? t('versions.actionFailed') : t([`errors.${p.code}`, 'errors.internal']) })
  const series = p.kind !== 'crash' && p.code.startsWith('series_') ? instances?.find(i => i.id === p.id)?.series : null
  const account = p.kind === 'error' && (p.code === 'no_account' || p.code === 'series_account' || (i18n.exists(`accountErrors.${p.code}`) && !i18n.exists(`playErrors.${p.code}`)))
  return (
    <>
      <Notice tone={p.kind === 'note' ? 'info' : 'warn'} title={pick('title')}>
        {pick('body')}
        {p.kind === 'crash' && p.code !== null && <> {t('play.crashCode', { code: p.code })}</>}
        <span className="notice-actions">
          {p.kind === 'crash' && <Button size="sm" variant="soft" onClick={() => showLog(p.id)}>{t('play.seeLog')}</Button>}
          {series && <Button size="sm" variant="soft" onClick={() => { openSeries(series.code); onSeries() }}>{t('series.see')}</Button>}
          {account && <Button size="sm" variant="soft" onClick={onAccounts}>{t('play.seeAccounts')}</Button>}
          <Button size="sm" variant="ghost" onClick={dismiss}>{t('play.dismiss')}</Button>
        </span>
      </Notice>
      {notice}
    </>
  )
}

/** El registro del juego: lo que escribió en la última partida (se actualiza mientras se juega). */
function LogModal({ id, onClose }: { id: string; onClose: () => void }) {
  const { t } = useTranslation()
  const { instances } = useStore()
  const { games } = useGames()
  const running = games.some(g => g.id === id)
  const [text, setText] = useState<string | null>(null)
  const [failed, setFailed] = useState(false)
  const [copied, setCopied] = useState(false)
  const box = useRef<HTMLPreElement>(null)
  const follow = useRef(true)

  useEffect(() => {
    let alive = true
    const load = () => api.gameLog(id).then(s => { if (alive) { setText(s); setFailed(false) } }).catch(() => { if (alive) setFailed(true) })
    load()
    const timer = running ? setInterval(load, 1500) : undefined
    return () => { alive = false; clearInterval(timer) }
  }, [id, running])
  // Sigue el final, salvo que la persona haya subido a leer.
  useEffect(() => { if (follow.current && box.current) box.current.scrollTop = box.current.scrollHeight }, [text])

  const name = instances?.find(i => i.id === id)?.name ?? id
  return (
    <Modal size="wide" title={t('play.logTitle', { name })} onClose={onClose}
      actions={<>
        {text && <Button onClick={() => navigator.clipboard.writeText(text).then(() => setCopied(true)).catch(() => {})}>{t(copied ? 'login.copied' : 'play.logCopy')}</Button>}
        <Button variant="primary" data-autofocus onClick={onClose}>{t('play.logClose')}</Button>
      </>}>
      {failed && <p>{t('errors.disk')}</p>}
      {text === '' && <p>{t('play.logEmpty')}</p>}
      {text && (
        <>
          <p className="small">{t('play.logNote')}</p>
          <pre ref={box} className="game-log" tabIndex={0} aria-label={t('play.logTitle', { name })}
            onScroll={e => { const el = e.currentTarget; follow.current = el.scrollHeight - el.scrollTop - el.clientHeight < 24 }}>{text}</pre>
        </>
      )}
    </Modal>
  )
}
