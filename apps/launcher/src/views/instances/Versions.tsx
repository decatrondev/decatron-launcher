import { useCallback, useEffect, useMemo, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Badge, Button, Checkbox, Field, Modal, Notice, Progress, Segmented } from '@launcher/ui/react'
import { api, errorCode, type VersionKind, type VersionList, type VersionRow } from '../../api'
import { useTasks } from '../../tasks'
import { useVersionInstall } from '../../install'
import { CheckIcon, SearchIcon } from '../../shell/icons'
import { LoaderList } from './LoaderList'

type Filter = 'release' | 'snapshot' | 'old'
const inFilter = (k: VersionKind, f: Filter) =>
  f === 'release' ? k === 'release' : f === 'snapshot' ? k === 'snapshot' : k === 'old_beta' || k === 'old_alpha'

/** Cuántas filas se muestran antes de «Mostrar más» (hay cientos de versiones previas). */
const PAGE = 120

export function Versions() {
  const { t, i18n } = useTranslation()
  const tasks = useTasks()
  const [list, setList] = useState<VersionList | null>(null)
  const [loadError, setLoadError] = useState<string | null>(null)
  const [filter, setFilter] = useState<Filter>('release')
  const [search, setSearch] = useState('')
  const [onlyInstalled, setOnlyInstalled] = useState(false)
  const [limit, setLimit] = useState(PAGE)
  const [removeAsk, setRemoveAsk] = useState<VersionRow | null>(null)
  const { install: installId, checking, notice, fail, modal: javaModal } = useVersionInstall()
  const install = (v: VersionRow) => installId(v.id)

  const load = useCallback(() => {
    setLoadError(null)
    api.versions().then(setList).catch(e => setLoadError(errorCode(e)))
  }, [])
  useEffect(load, [load, tasks.finished])

  const rows = useMemo(() => {
    if (!list) return []
    const q = search.trim().toLowerCase()
    return list.versions.filter(v =>
      (q ? v.id.toLowerCase().includes(q) : inFilter(v.kind, filter)) && (!onlyInstalled || v.installed))
  }, [list, filter, search, onlyInstalled])

  const date = (iso: string) => {
    const d = new Date(iso)
    return Number.isNaN(d.getTime()) ? '' : new Intl.DateTimeFormat(i18n.language, { dateStyle: 'medium' }).format(d)
  }

  const remove = async (id: string) => {
    setRemoveAsk(null)
    try { await api.removeVersion(id); load() } catch (e) { fail(errorCode(e)) }
  }

  return (
    <div className="versions">
      <LoaderList />
      <h2>{t('versions.minecraftTitle')}</h2>
      {list?.source === 'cached' && <Notice title={t('versions.cachedTitle')}>{t('versions.cachedBody')}</Notice>}
      {list?.source === 'offline' && <Notice tone="warn" title={t('versions.offlineTitle')}>{t('versions.offlineBody')}</Notice>}
      {loadError && (
        <Notice tone="warn" title={t('versions.loadFailed')}>
          {t(`errors.${loadError}`, { defaultValue: t('errors.internal') })}{' '}
          <Button size="sm" variant="ghost" onClick={load}>{t('versions.retry')}</Button>
        </Notice>
      )}
      {notice && <Notice tone="warn" title={notice.title}>{notice.body}</Notice>}

      <div className="versions-toolbar">
        <Field label={t('versions.search')} placeholder={t('versions.search')} icon={<SearchIcon size={16} />}
          value={search} onChange={e => { setSearch(e.target.value); setLimit(PAGE) }} className="versions-search" />
        <Segmented<Filter> label={t('versions.filter')} value={filter} onChange={f => { setFilter(f); setLimit(PAGE) }}
          options={[
            { value: 'release', label: t('versions.release') },
            { value: 'snapshot', label: t('versions.snapshot') },
            { value: 'old', label: t('versions.old') },
          ]} />
        <Checkbox label={t('versions.onlyInstalled')} checked={onlyInstalled} onChange={setOnlyInstalled} />
      </div>
      {search.trim() && <p className="muted small">{t('versions.searchAll')}</p>}
      {filter === 'snapshot' && !search.trim() && <p className="muted small">{t('versions.snapshotHint')}</p>}

      {!list && !loadError && <Progress label={t('versions.loading')} />}
      {list && rows.length === 0 && <p className="muted small">{t('versions.none')}</p>}

      <ul className="version-list">
        {rows.slice(0, limit).map(v => {
          const task = tasks.byTarget('version', v.id)
          const running = task?.state === 'running'
          return (
            <li key={v.id} className="version-row">
              <div className="version-main">
                <b>{v.id}</b>
                <span className="version-meta">
                  <Badge>{t(`versions.kind.${v.kind}`)}</Badge>
                  {(v.id === list?.latestRelease || v.id === list?.latestSnapshot) && <Badge tone="accent">{t('versions.latest')}</Badge>}
                  {v.installed && <Badge tone="ok"><CheckIcon /> {t('versions.installed')}</Badge>}
                  {v.usedBy > 0 && <Badge>{t('versions.usedBy', { count: v.usedBy })}</Badge>}
                  {task?.state === 'failed' && <Badge tone="danger">{t(`errors.${task.error}`, { defaultValue: t('errors.internal') })}</Badge>}
                  <span className="muted small">{date(v.releaseTime)}</span>
                </span>
              </div>
              {running ? (
                <div className="version-progress">
                  <Progress label={t('tasks.progressOf', { name: v.id })}
                    value={task.phase === 'files' && task.totalBytes > 0 ? task.doneBytes / task.totalBytes : undefined} />
                  <span className="muted small">{t(`tasks.phase.${task.phase}`)}</span>
                  <Button size="sm" variant="ghost" onClick={() => api.cancelTask(task.id)}>{t('tasks.cancel')}</Button>
                </div>
              ) : (
                <div className="version-actions">
                  {v.installed ? (
                    <>
                      <Button size="sm" variant="ghost" title={t('versions.repairHint')} onClick={() => install(v)} disabled={checking === v.id}>{t('versions.repair')}</Button>
                      <Button size="sm" variant="ghost" onClick={() => setRemoveAsk(v)}>{t('versions.remove')}</Button>
                    </>
                  ) : (
                    <Button size="sm" variant="soft" onClick={() => install(v)} disabled={checking === v.id || list?.source === 'offline'}>
                      {checking === v.id ? t('versions.checking') : t('versions.install')}
                    </Button>
                  )}
                </div>
              )}
            </li>
          )
        })}
      </ul>
      {rows.length > limit && (
        <div><Button variant="ghost" onClick={() => setLimit(l => l + PAGE)}>{t('versions.more', { count: rows.length - limit })}</Button></div>
      )}

      {javaModal}

      {removeAsk && (
        <Modal title={t('versions.removeTitle', { id: removeAsk.id })} onClose={() => setRemoveAsk(null)}
          actions={<>
            <Button variant="ghost" onClick={() => setRemoveAsk(null)}>{t('versions.cancel')}</Button>
            <Button variant="primary" onClick={() => remove(removeAsk.id)}>{t('versions.remove')}</Button>
          </>}>
          <p>{t('versions.removeBody')}</p>
          {removeAsk.usedBy > 0 && <p><b>{t('versions.removeUsed', { count: removeAsk.usedBy })}</b></p>}
        </Modal>
      )}
    </div>
  )
}
