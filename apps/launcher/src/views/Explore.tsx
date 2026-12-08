import { useCallback, useEffect, useMemo, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Badge, Button, Card, EmptyState, Field, Modal, Notice, Progress, Segmented, TabPanel, Tabs } from '@launcher/ui/react'
import brand from '@brand'
import type { View } from '../App'
import { api, errorCode, openUrl, type Instance, type ModHit, type ModSearch, type ModSort, type ModVersionRow } from '../api'
import { useStore } from '../store'
import { useTasks } from '../tasks'
import { loaderText } from '../loaders'
import { ModIcon, modrinthPage, shortCount, useModInstall } from '../mods'
import { BookIcon, CheckIcon, SearchIcon } from '../shell/icons'

type Tab = 'guide' | 'mods'

// Se recuerdan mientras la app está abierta.
let lastTab: Tab = 'guide'
let lastTarget: string | null = null

/** Para abrir «Explorar» sobre una instancia (desde sus mods). */
export function exploreFor(id: string) {
  lastTab = 'mods'
  lastTarget = id
}

const GUIDE_STEPS = ['step1', 'step2', 'step3', 'step4'] as const

/** Explorar: «Guía» primero y la búsqueda de mods de Modrinth para una instancia. */
export function Explore({ onGo }: { onGo: (v: View) => void }) {
  const { t } = useTranslation()
  const [tab, setTabState] = useState<Tab>(lastTab)
  const setTab = (v: Tab) => { lastTab = v; setTabState(v) }
  return (
    <div className="view">
      <h1>{t('explore.title')}</h1>
      <Tabs<Tab> label={t('explore.tabsLabel')} value={tab} onChange={setTab}
        tabs={[{ value: 'guide', label: t('explore.tabGuide') }, { value: 'mods', label: t('explore.tabMods') }]} />
      <TabPanel value={tab}>
        {tab === 'guide' ? <ExploreGuide onStart={() => setTab('mods')} /> : <ModSearchView onGo={onGo} />}
      </TabPanel>
    </div>
  )
}

function ExploreGuide({ onStart }: { onStart: () => void }) {
  const { t, i18n } = useTranslation()
  const docs = `${brand.repo}/blob/main/docs/${i18n.language === 'en' ? 'app/mods.md' : 'es/app/mods.md'}`
  return (
    <div className="guide">
      <p className="guide-lead">{t('explore.guide.lead')}</p>
      <Card>
        <h2>{t('explore.guide.stepsTitle')}</h2>
        <ol className="guide-steps">{GUIDE_STEPS.map(s => <li key={s}>{t(`explore.guide.${s}`)}</li>)}</ol>
        <Button variant="soft" onClick={onStart}>{t('explore.guide.start')}</Button>
      </Card>
      <Card>
        <h2>{t('explore.guide.manageTitle')}</h2>
        <p className="muted small">{t('explore.guide.manageBody')}</p>
      </Card>
      <Notice title={t('explore.guide.safeTitle')}>{t('explore.guide.safeBody')}</Notice>
      <div className="setting-actions">
        <Button variant="ghost" onClick={() => openUrl(docs)}><BookIcon size={18} /> {t('explore.guide.docs')}</Button>
      </div>
    </div>
  )
}

const SORTS: ModSort[] = ['relevance', 'downloads', 'updated', 'newest']

function ModSearchView({ onGo }: { onGo: (v: View) => void }) {
  const { t } = useTranslation()
  const { instances, selected, setFocus } = useStore()
  const tasks = useTasks()
  const installer = useModInstall()
  const [targetId, setTargetId] = useState<string | null>(lastTarget)
  const [picking, setPicking] = useState(false)
  const [query, setQuery] = useState('')
  const [debounced, setDebounced] = useState('')
  const [sort, setSort] = useState<ModSort>('relevance')
  const [page, setPage] = useState<ModSearch | null>(null)
  const [loadingMore, setLoadingMore] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [retry, setRetry] = useState(0)
  const [installed, setInstalled] = useState<Set<string>>(new Set())
  const [detail, setDetail] = useState<ModHit | null>(null)

  const target: Instance | undefined = instances?.find(i => i.id === targetId) ?? selected ?? instances?.[0]
  const choose = (id: string) => { lastTarget = id; setTargetId(id); setPicking(false) }
  const installing = target ? tasks.byTarget('mod', target.id)?.state === 'running' : false
  const loaderKey = target?.loader ? `${target.loader.kind}:${target.loader.version}` : ''

  useEffect(() => { const h = setTimeout(() => setDebounced(query), 350); return () => clearTimeout(h) }, [query])

  // Mods ya instalados en la instancia (para marcarlos en los resultados).
  useEffect(() => {
    if (!target || !loaderKey) { setInstalled(new Set()); return }
    api.listMods(target.id).then(rows => setInstalled(new Set(rows.map(r => r.projectId).filter((x): x is string => !!x)))).catch(() => {})
  }, [target?.id, loaderKey, tasks.finished])

  useEffect(() => {
    setPage(null)
    setError(null)
    if (!target || !loaderKey) return
    let alive = true
    api.searchMods(target.id, debounced, sort, 0)
      .then(p => { if (alive) setPage(p) })
      .catch(e => { if (alive) setError(errorCode(e)) })
    return () => { alive = false }
  }, [target?.id, loaderKey, debounced, sort, retry])

  const more = () => {
    if (!target || !page) return
    setLoadingMore(true)
    api.searchMods(target.id, debounced, sort, page.hits.length)
      .then(p => setPage({ ...p, hits: [...page.hits, ...p.hits.filter(h => !page.hits.some(o => o.project_id === h.project_id))] }))
      .catch(e => setError(errorCode(e)))
      .finally(() => setLoadingMore(false))
  }

  if (!instances) return <Progress label={t('explore.loading')} />
  if (!target) {
    return (
      <EmptyState icon={<SearchIcon size={32} />} title={t('explore.noInstanceTitle')}
        action={<Button variant="soft" onClick={() => onGo('instances')}>{t('home.goInstances')}</Button>}>
        {t('explore.noInstanceBody')}
      </EmptyState>
    )
  }

  const openLoader = () => { setFocus(target.id); onGo('instances') }
  return (
    <div className="explore">
      <div className="explore-target">
        <span>
          <small className="muted">{t('explore.for')}</small>
          <b>{target.name}</b>
          <small className="muted">{t('instances.versionLine', { version: target.version })} · {loaderText(t, target.loader)}</small>
        </span>
        {instances.length > 1 && <Button size="sm" onClick={() => setPicking(true)}>{t('explore.change')}</Button>}
      </div>

      {!target.loader ? (
        <Notice tone="warn" title={t('explore.vanillaTitle')}>
          {t('explore.vanillaBody')}{' '}
          <Button size="sm" variant="soft" onClick={openLoader}>{t('explore.vanillaAction')}</Button>
        </Notice>
      ) : (
        <>
          <div className="explore-toolbar">
            <Field className="explore-search" label={t('explore.search')} icon={<SearchIcon size={18} />} value={query}
              placeholder={t('explore.search')} onChange={e => setQuery(e.target.value)} maxLength={100} />
            <Segmented<ModSort> label={t('explore.sort')} value={sort} onChange={setSort}
              options={SORTS.map(s => ({ value: s, label: t(`explore.sorts.${s}`) }))} />
          </div>
          {installing && <Notice title={t('explore.installingTitle')}>{t('explore.installingBody')}</Notice>}
          {error && (
            <Notice tone="warn" title={t('explore.failedTitle')}>
              {t(`errors.${error}`, { defaultValue: t('errors.internal') })}{' '}
              <Button size="sm" variant="ghost" onClick={() => setRetry(n => n + 1)}>{t('versions.retry')}</Button>
            </Notice>
          )}
          {!page && !error && <Progress label={t('explore.searching')} />}
          {page && page.hits.length === 0 && (
            <EmptyState icon={<SearchIcon size={32} />} title={t('explore.noResultsTitle')}>{t('explore.noResultsBody', { mc: target.version, loader: loaderText(t, target.loader) })}</EmptyState>
          )}
          {page && page.hits.length > 0 && (
            <>
              <p className="muted small">{t('explore.results', { count: page.total_hits })}</p>
              <ul className="mod-results">
                {page.hits.map(h => (
                  <ModCard key={h.project_id} hit={h} installed={installed.has(h.project_id)} busy={installing}
                    onOpen={() => setDetail(h)} onInstall={() => installer.open(target.id, h.project_id, h.title)} />
                ))}
              </ul>
              {page.hits.length < page.total_hits && (
                <div><Button variant="ghost" onClick={more} disabled={loadingMore}>{loadingMore ? t('explore.searching') : t('explore.more')}</Button></div>
              )}
            </>
          )}
        </>
      )}

      {picking && <InstancePicker instances={instances} current={target.id} onPick={choose} onClose={() => setPicking(false)} />}
      {detail && (
        <ModDetail hit={detail} instance={target} installed={installed.has(detail.project_id)} busy={installing} onClose={() => setDetail(null)}
          onInstall={() => { installer.open(target.id, detail.project_id, detail.title); setDetail(null) }} />
      )}
      {installer.modal}
    </div>
  )
}

function ModCard({ hit: h, installed, busy, onOpen, onInstall }: { hit: ModHit; installed: boolean; busy: boolean; onOpen: () => void; onInstall: () => void }) {
  const { t, i18n } = useTranslation()
  return (
    <li className="mod-card">
      <ModIcon url={h.icon_url} size={48} />
      <div className="mod-card-main">
        <button type="button" className="mod-card-title" onClick={onOpen}>{h.title}</button>
        <small className="muted">{t('explore.byAuthor', { author: h.author })} · {t('explore.downloads', { count: h.downloads, short: shortCount(h.downloads, i18n.language) })}</small>
        <p className="small">{h.description}</p>
        <span className="version-meta">
          {h.display_categories.slice(0, 3).map(c => <Badge key={c}>{c}</Badge>)}
          <Badge>{t('explore.fromModrinth')}</Badge>
        </span>
      </div>
      <div className="mod-card-actions">
        {installed
          ? <Badge tone="ok"><CheckIcon /> {t('explore.installed')}</Badge>
          : <Button size="sm" variant="soft" onClick={onInstall} disabled={busy}>{t('instances.install')}</Button>}
        <Button size="sm" variant="ghost" onClick={onOpen}>{t('explore.details')}</Button>
      </div>
    </li>
  )
}

/** Ficha del mod: resumen, versiones que sirven para la instancia y enlace a su página en Modrinth. */
function ModDetail({ hit: h, instance, installed, busy, onClose, onInstall }: {
  hit: ModHit; instance: Instance; installed: boolean; busy: boolean; onClose: () => void; onInstall: () => void
}) {
  const { t, i18n } = useTranslation()
  const [versions, setVersions] = useState<ModVersionRow[] | null>(null)
  const [error, setError] = useState<string | null>(null)
  const load = useCallback(() => {
    setError(null)
    api.modVersions(instance.id, h.project_id).then(setVersions).catch(e => setError(errorCode(e)))
  }, [instance.id, h.project_id])
  useEffect(load, [load])
  const date = useMemo(() => new Intl.DateTimeFormat(i18n.language, { dateStyle: 'medium' }), [i18n.language])
  return (
    <Modal size="wide" title={h.title} onClose={onClose}
      actions={<>
        <Button variant="ghost" onClick={() => openUrl(modrinthPage(h.slug))}>{t('explore.openModrinth')}</Button>
        {installed
          ? <Badge tone="ok"><CheckIcon /> {t('explore.installed')}</Badge>
          : <Button variant="primary" onClick={onInstall} disabled={busy}>{t('explore.installIn', { name: instance.name })}</Button>}
      </>}>
      <div className="mod-detail-head">
        <ModIcon url={h.icon_url} size={64} />
        <span>
          <small className="muted">{t('explore.byAuthor', { author: h.author })} · {t('explore.downloads', { count: h.downloads, short: shortCount(h.downloads, i18n.language) })}</small>
          <p>{h.description}</p>
          <span className="version-meta">{h.display_categories.map(c => <Badge key={c}>{c}</Badge>)}</span>
        </span>
      </div>
      <span className="ui-field-label">{t('explore.versionsFor', { mc: instance.version, loader: loaderText(t, instance.loader) })}</span>
      {!versions && !error && <Progress label={t('explore.loadingVersions')} />}
      {error && <Notice tone="warn" title={t('explore.failedTitle')}>{t(`errors.${error}`, { defaultValue: t('errors.internal') })}</Notice>}
      {versions && (
        <ul className="pick-list pick-list--short mod-versions">
          {versions.slice(0, 30).map((v, idx) => (
            <li key={v.id} className="pick-item">
              <b>{v.versionNumber}</b>
              {idx === versions.findIndex(x => x.versionType === 'release') && <Badge tone="accent">{t('loaders.recommended')}</Badge>}
              {v.versionType !== 'release' && <Badge tone="warn">{t('loaders.test')}</Badge>}
              <small className="muted">{v.date ? date.format(new Date(v.date)) : ''}</small>
            </li>
          ))}
        </ul>
      )}
      <p className="muted small">{t('explore.installHint')}</p>
    </Modal>
  )
}

function InstancePicker({ instances, current, onPick, onClose }: { instances: Instance[]; current: string; onPick: (id: string) => void; onClose: () => void }) {
  const { t } = useTranslation()
  return (
    <Modal title={t('explore.pickTitle')} onClose={onClose} actions={<Button variant="ghost" onClick={onClose}>{t('versions.cancel')}</Button>}>
      <div className="pick-list" role="radiogroup" aria-label={t('explore.pickTitle')}>
        {instances.map(i => (
          <button key={i.id} type="button" role="radio" aria-checked={i.id === current} className="pick-item" onClick={() => onPick(i.id)}>
            <b>{i.name}</b>
            <small className="muted">{t('instances.versionLine', { version: i.version })} · {loaderText(t, i.loader)}</small>
          </button>
        ))}
      </div>
    </Modal>
  )
}
