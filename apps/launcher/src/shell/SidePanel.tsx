import { useTranslation } from 'react-i18next'
import { Badge, Button, IconButton, Progress } from '@launcher/ui/react'
import type { View } from '../App'
import { api, type TaskEvent } from '../api'
import { formatBytes, javaLabel, javaMajor, taskName, useTasks } from '../tasks'
import { PlayButton, PlayProblem, useGames } from '../games'
import { isReady, useStore } from '../store'
import { Face, useAccounts } from '../accounts'
import { loaderText } from '../loaders'
import { useAccent } from '../accent'
import { useSeriesLook } from '../views/series/look'
import { CloseIcon, UserIcon } from './icons'

/** Panel fijo de la derecha: cuenta, instancia elegida, JUGAR y descargas. */
export function SidePanel({ onGo }: { onGo: (v: View) => void }) {
  const { t } = useTranslation()
  const tasks = useTasks()
  const { selected, setFocus } = useStore()
  const { active } = useAccounts()
  const { games } = useGames()
  const style = useAccent(useSeriesLook(selected?.series?.code)?.accent)
  const others = games.filter(g => g.id !== selected?.id).length
  const hint = !selected ? 'panel.playBlocked' : games.some(g => g.id === selected.id) ? null
    : !isReady(selected) ? 'panel.playInstall' : !active ? 'panel.playBlockedAccount' : null
  return (
    <aside className="side" aria-label={t('panel.label')}>
      <div className="side-account">
        {active ? <Face account={active} /> : <span className="side-avatar" aria-hidden="true"><UserIcon size={18} /></span>}
        <b className="side-account-text">{active ? active.name : t('panel.noAccount')}</b>
        <Button variant="soft" size="sm" aria-label={t(active ? 'panel.changeAccountLabel' : 'panel.goAccountsLabel')} onClick={() => onGo('accounts')}>
          {t(active ? 'panel.changeAccount' : 'panel.goAccounts')}
        </Button>
      </div>
      {active?.problem && <p className="side-hint side-hint--warn">{t('panel.accountProblem')}</p>}

      <span className="ui-label">{t('panel.instance')}</span>
      {selected ? (
        <button type="button" className="side-instance side-instance--set" onClick={() => { setFocus(selected.id); onGo('instances') }}
          aria-label={t('panel.instanceLabel', { name: selected.name })}>
          <b>{selected.name}</b>
          <span>{t('instances.versionLine', { version: selected.version })} · {loaderText(t, selected.loader)}</span>
        </button>
      ) : (
        <b className="side-instance">{t('panel.noInstance')}</b>
      )}

      <div className="side-play" style={style}><PlayButton instance={selected} big onNeedAccount={() => onGo('accounts')} /></div>
      {hint && <p id="play-hint" className="side-hint">{t(hint)}</p>}
      <PlayProblem onAccounts={() => onGo('accounts')} onSeries={() => onGo('series')} />
      {others > 0 && <p className="side-hint">{t('play.others', { count: others })}</p>}

      <section className="side-downloads" aria-live="polite">
        <span className="ui-label">{t('panel.downloads')}</span>
        {tasks.list.length === 0 && <p className="side-hint">{t('panel.noDownloads')}</p>}
        {tasks.list.map(task => <DownloadItem key={task.id} task={task} onDismiss={() => tasks.dismiss(task.id)} />)}
      </section>
    </aside>
  )
}

function DownloadItem({ task, onDismiss }: { task: TaskEvent; onDismiss: () => void }) {
  const { t, i18n } = useTranslation()
  const { instances } = useStore()
  const name = task.kind === 'version' ? t('tasks.version', { id: task.target })
    : task.kind === 'loader' ? (taskName(task.id) ?? task.target)
    : task.kind === 'import' ? (taskName(task.id) ?? t('tasks.import', { name: task.target }))
    : task.kind === 'mod' ? t('tasks.mods', { name: instances?.find(i => i.id === task.target)?.name ?? task.target })
    : javaLabel(javaMajor(task.target))
  const bytes = (n: number) => formatBytes(n, i18n.language)
  const known = task.phase === 'files' && task.totalBytes > 0
  return (
    <div className="download">
      <div className="download-head">
        <b>{name}</b>
        {task.state === 'running'
          ? <IconButton label={t('tasks.cancelOf', { name })} onClick={() => api.cancelTask(task.id)}><CloseIcon /></IconButton>
          : task.state === 'failed' && <IconButton label={t('tasks.dismiss')} onClick={onDismiss}><CloseIcon /></IconButton>}
      </div>
      {task.state === 'running' && (
        <>
          <Progress label={t('tasks.progressOf', { name })} value={known ? task.doneBytes / task.totalBytes : undefined} />
          <span className="side-hint">
            {known ? t('tasks.bytes', { done: bytes(task.doneBytes), total: bytes(task.totalBytes) }) : t(`tasks.phase.${task.phase}`)}
          </span>
        </>
      )}
      {task.state === 'done' && <Badge tone="ok">{t('tasks.done')}</Badge>}
      {task.state === 'cancelled' && <Badge>{t('tasks.cancelled')}</Badge>}
      {task.state === 'failed' && (
        <>
          <Badge tone="danger">{t('tasks.failed')}</Badge>
          <span className="side-hint">{t(`errors.${task.error}`, { defaultValue: t('errors.internal') })}</span>
        </>
      )}
    </div>
  )
}

