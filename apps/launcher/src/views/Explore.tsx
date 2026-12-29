import { useCallback, useEffect, useMemo, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Badge, Button, Card, EmptyState, Field, Modal, Notice, Progress, Segmented, TabPanel, Tabs } from '@launcher/ui/react'
import brand from '@brand'
import type { View } from '../App'
import { api, errorCode, openUrl, type ContentKind, type Instance, type ModHit, type ModSearch, type ModSort, type ModVersionRow, type PackVersionRow, type PacksInfo } from '../api'
import { useStore } from '../store'
import { useTasks } from '../tasks'
import { LOADER_NAMES, loaderText } from '../loaders'
import { ModIcon, modrinthPage, ShaderModNotice, shortCount, useKindText, useModInstall } from '../mods'
import { BookIcon, CheckIcon, SearchIcon } from '../shell/icons'

type Tab = 'guide' | ContentKind | 'modpacks'
const KINDS: ContentKind[] = ['mod', 'resourcepack', 'shader']

// Se recuerdan mientras la app está abierta.
let lastTab: Tab = 'guide'
let lastTarget: string | null = null

/** Para abrir «Explorar» sobre una instancia (desde sus mods, recursos o shaders). */
export function exploreFor(id: string, kind: ContentKind) {
  lastTab = kind
  lastTarget = id
}

const GUIDE_STEPS = ['step1', 'step2', 'step3', 'step4'] as const
const PACK_STEPS = ['pstep1', 'pstep2', 'pstep3', 'pstep4'] as const

/** Explorar: «Guía» primero, la búsqueda en Modrinth por tipo para una instancia, y los modpacks. */
export function Explore({ onGo }: { onGo: (v: View) => void }) {
  const { t } = useTranslation()
  const [tab, setTabState] = useState<Tab>(lastTab)
  const setTab = (v: Tab) => { lastTab = v; setTabState(v) }
  return (
    <div className="view">
      <h1>{t('explore.title')}</h1>
      <Tabs<Tab> label={t('explore.tabsLabel')} value={tab} onChange={setTab}
        tabs={[{ value: 'guide', label: t('explore.tabGuide') }, ...KINDS.map(k => ({ value: k, label: t(`content.tab.${k}`) })), { value: 'modpacks', label: t('explore.tabPacks') }]} />
      <TabPanel value={tab}>
        {tab === 'guide' && <ExploreGuide onStart={setTab} onPacks={() => setTab('modpacks')} />}
        {tab !== 'guide' && tab !== 'modpacks' && <ContentSearchView key={tab} kind={tab} onGo={onGo} />}
        {tab === 'modpacks' && <PackSearchView />}
      </TabPanel>
    </div>
  )
}

const PACKS_STEPS = ['rstep1', 'rstep2', 'rstep3', 'rstep4'] as const

function ExploreGuide({ onStart, onPacks }: { onStart: (k: ContentKind) => void; onPacks: () => void }) {
  const { t, i18n } = useTranslation()
  const docs = `${brand.repo}/blob/main/docs/${i18n.language === 'en' ? 'app/mods.md' : 'es/app/mods.md'}`
  const packsDocs = `${brand.repo}/blob/main/docs/${i18n.language === 'en' ? 'app/packs.md' : 'es/app/paquetes.md'}`
  const importDocs = `${brand.repo}/blob/main/docs/${i18n.language === 'en' ? 'app/import.md' : 'es/app/importar.md'}`
  return (
    <div className="guide">
      <p className="guide-lead">{t('explore.guide.lead')}</p>
      <Card>
        <h2>{t('explore.guide.stepsTitle')}</h2>
        <ol className="guide-steps">{GUIDE_STEPS.map(s => <li key={s}>{t(`explore.guide.${s}`)}</li>)}</ol>
        <Button variant="soft" onClick={() => onStart('mod')}>{t('explore.guide.start')}</Button>
      </Card>
      <Card>
        <h2>{t('explore.guide.lookTitle')}</h2>
        <ol className="guide-steps">{PACKS_STEPS.map(s => <li key={s}>{t(`explore.guide.${s}`)}</li>)}</ol>
        <div className="setting-actions">
          <Button variant="soft" onClick={() => onStart('resourcepack')}>{t('explore.guide.lookStart')}</Button>
          <Button variant="soft" onClick={() => onStart('shader')}>{t('explore.guide.shaderStart')}</Button>
        </div>
      </Card>
      <Card>
        <h2>{t('explore.guide.packsTitle')}</h2>
        <ol className="guide-steps">{PACK_STEPS.map(s => <li key={s}>{t(`explore.guide.${s}`)}</li>)}</ol>
        <Button variant="soft" onClick={onPacks}>{t('explore.guide.packsStart')}</Button>
      </Card>
      <Card>
        <h2>{t('explore.guide.manageTitle')}</h2>
        <p className="muted small">{t('explore.guide.manageBody')}</p>
      </Card>
      <Notice title={t('explore.guide.safeTitle')}>{t('explore.guide.safeBody')}</Notice>
      <div className="setting-actions">
        <Button variant="ghost" onClick={() => openUrl(docs)}><BookIcon size={18} /> {t('explore.guide.docs')}</Button>
        <Button variant="ghost" onClick={() => openUrl(packsDocs)}><BookIcon size={18} /> {t('explore.guide.docsPacks')}</Button>
        <Button variant="ghost" onClick={() => openUrl(importDocs)}><BookIcon size={18} /> {t('explore.guide.docsImport')}</Button>
      </div>
    </div>
  )
}

const SORTS: ModSort[] = ['relevance', 'downloads', 'updated', 'newest']

function ContentSearchView({ kind, onGo }: { kind: ContentKind; onGo: (v: View) => void }) {
  const { t } = useTranslation()
  const k = useKindText(kind)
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
  const needsLoader = kind !== 'resourcepack'
  // Vacío: aquí no se puede buscar (falta el loader).
  const loaderKey = target?.loader ? `${target.loader.kind}:${target.loader.version}` : needsLoader ? '' : 'vanilla'
  const [info, setInfo] = useState<PacksInfo | null>(null)

  useEffect(() => { const h = setTimeout(() => setDebounced(query), 350); return () => clearTimeout(h) }, [query])

  useEffect(() => {
    setInfo(null)
    if (!target || !loaderKey || kind === 'mod') return
    let alive = true
    api.packsInfo(target.id, kind).then(i => { if (alive) setInfo(i) }).catch(() => {})
    return () => { alive = false }
  }, [target?.id, loaderKey, kind, tasks.finished])

  // Lo ya instalado en la instancia (para marcarlo en los resultados).
  useEffect(() => {
    if (!target || !loaderKey) { setInstalled(new Set()); return }
    api.listMods(target.id, kind).then(rows => setInstalled(new Set(rows.map(r => r.projectId).filter((x): x is string => !!x)))).catch(() => {})
  }, [target?.id, loaderKey, tasks.finished])

  useEffect(() => {
    setPage(null)
    setError(null)
    if (!target || !loaderKey) return
    let alive = true
    api.searchMods(target.id, kind, debounced, sort, 0)
      .then(p => { if (alive) setPage(p) })
      .catch(e => { if (alive) setError(errorCode(e)) })
    return () => { alive = false }
  }, [target?.id, loaderKey, debounced, sort, retry])

  const more = () => {
    if (!target || !page) return
    setLoadingMore(true)
    api.searchMods(target.id, kind, debounced, sort, page.hits.length)
      .then(p => setPage({ ...p, hits: [...page.hits, ...p.hits.filter(h => !page.hits.some(o => o.project_id === h.project_id))] }))
      .catch(e => setError(errorCode(e)))
      .finally(() => setLoadingMore(false))
  }

  if (!instances) return <Progress label={t('explore.loading')} />
  if (!target) {
    return (
      <EmptyState icon={<SearchIcon size={32} />} title={t('explore.noInstanceTitle')}
        action={<Button variant="soft" onClick={() => onGo('instances')}>{t('home.goInstances')}</Button>}>
        {k('explore.noInstanceBody')}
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

      {target.series && kind === 'mod' ? <Notice title={t('series.modsTitle')}>{t('series.modsBody')}</Notice>
        : target.series && kind === 'shader' && (!loaderKey || info?.shaderMod?.state === 'missing') ? <Notice title={t('series.shadersTitle')}>{t('series.shadersBody')}</Notice>
        : !loaderKey ? (
        <Notice tone="warn" title={t('explore.vanillaTitle')}>
          {k('explore.vanillaBody')}{' '}
          <Button size="sm" variant="soft" onClick={openLoader}>{t('explore.vanillaAction')}</Button>
        </Notice>
      ) : (
        <>
          {info?.shaderMod && info.shaderMod.state !== 'missing' && <ShaderModNotice need={info.shaderMod} />}
          {info && !info.canEnable && <Notice title={t('content.manualTitle')}>{t('content.manualBody')}</Notice>}
          <div className="explore-toolbar">
            <Field className="explore-search" label={k('explore.search')} icon={<SearchIcon size={18} />} value={query}
              placeholder={k('explore.search')} onChange={e => setQuery(e.target.value)} maxLength={100} />
            <Segmented<ModSort> label={t('explore.sort')} value={sort} onChange={setSort}
              options={SORTS.map(s => ({ value: s, label: t(`explore.sorts.${s}`) }))} />
          </div>
          {installing && <Notice title={k('explore.installingTitle')}>{t('explore.installingBody')}</Notice>}
          {error && (
            <Notice tone="warn" title={t('explore.failedTitle')}>
              {t(`errors.${error}`, { defaultValue: t('errors.internal') })}{' '}
              <Button size="sm" variant="ghost" onClick={() => setRetry(n => n + 1)}>{t('versions.retry')}</Button>
            </Notice>
          )}
          {!page && !error && <Progress label={t('explore.searching')} />}
          {page && page.hits.length === 0 && (
            <EmptyState icon={<SearchIcon size={32} />} title={k('explore.noResultsTitle')}>{k('explore.noResultsBody', { mc: target.version, loader: loaderText(t, target.loader) })}</EmptyState>
          )}
          {page && page.hits.length > 0 && (
            <>
              <p className="muted small">{k('explore.results', { count: page.total_hits })}</p>
              <ul className="mod-results">
                {page.hits.map(h => (
                  <ModCard key={h.project_id} hit={h} installed={installed.has(h.project_id)} busy={installing}
                    onOpen={() => setDetail(h)} onInstall={() => installer.open(target.id, kind, h.project_id, h.title)} />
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
        <ModDetail kind={kind} hit={detail} instance={target} installed={installed.has(detail.project_id)} busy={installing} onClose={() => setDetail(null)}
          onInstall={() => { installer.open(target.id, kind, detail.project_id, detail.title); setDetail(null) }} />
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

/** Ficha: resumen, versiones que sirven para la instancia y enlace a su página en Modrinth. */
function ModDetail({ kind, hit: h, instance, installed, busy, onClose, onInstall }: {
  kind: ContentKind; hit: ModHit; instance: Instance; installed: boolean; busy: boolean; onClose: () => void; onInstall: () => void
}) {
  const { t, i18n } = useTranslation()
  const k = useKindText(kind)
  const [versions, setVersions] = useState<ModVersionRow[] | null>(null)
  const [error, setError] = useState<string | null>(null)
  const load = useCallback(() => {
    setError(null)
    api.modVersions(instance.id, kind, h.project_id).then(setVersions).catch(e => setError(errorCode(e)))
  }, [instance.id, kind, h.project_id])
  useEffect(load, [load])
  const date = useMemo(() => new Intl.DateTimeFormat(i18n.language, { dateStyle: 'medium' }), [i18n.language])
  return (
    <Modal size="wide" title={h.title} onClose={onClose}
      actions={<>
        <Button variant="ghost" onClick={() => openUrl(modrinthPage(kind, h.slug))}>{t('explore.openModrinth')}</Button>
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
      <span className="ui-field-label">{k('explore.versionsFor', { mc: instance.version, loader: loaderText(t, instance.loader) })}</span>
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
      <p className="muted small">{k('explore.installHint')}</p>
    </Modal>
  )
}

function InstancePicker({ instances, current, onPick, onClose }: { instances: Instance[]; current: string; onPick: (id: string) => void; onClose: () => void }) {
  const { t } = useTranslation()
  return (
    <Modal title={t('content.pickTitle')} onClose={onClose} actions={<Button variant="ghost" onClick={onClose}>{t('versions.cancel')}</Button>}>
      <div className="pick-list" role="radiogroup" aria-label={t('content.pickTitle')}>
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

const packPage = (slug: string) => `https://modrinth.com/modpack/${encodeURIComponent(slug)}`

/** Modpacks de Modrinth: cada uno trae su versión de Minecraft y su loader, así que no se elige instancia:
 *  instalar uno crea una instancia nueva (pasa por la ventana de importar). */
function PackSearchView() {
  const { t } = useTranslation()
  const { setImporting } = useStore()
  const [query, setQuery] = useState('')
  const [debounced, setDebounced] = useState('')
  const [sort, setSort] = useState<ModSort>('relevance')
  const [page, setPage] = useState<ModSearch | null>(null)
  const [loadingMore, setLoadingMore] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [retry, setRetry] = useState(0)
  const [detail, setDetail] = useState<ModHit | null>(null)
  const [fetching, setFetching] = useState<string | null>(null)

  useEffect(() => { const h = setTimeout(() => setDebounced(query), 350); return () => clearTimeout(h) }, [query])
  useEffect(() => {
    setPage(null)
    setError(null)
    let alive = true
    api.searchPacks(debounced, sort, 0)
      .then(p => { if (alive) setPage(p) })
      .catch(e => { if (alive) setError(errorCode(e)) })
    return () => { alive = false }
  }, [debounced, sort, retry])

  const more = () => {
    if (!page) return
    setLoadingMore(true)
    api.searchPacks(debounced, sort, page.hits.length)
      .then(p => setPage({ ...p, hits: [...page.hits, ...p.hits.filter(h => !page.hits.some(o => o.project_id === h.project_id))] }))
      .catch(e => setError(errorCode(e)))
      .finally(() => setLoadingMore(false))
  }

  /** Baja el .mrpack (la versión elegida o la mejor) y abre la ventana de importar con lo que trae. */
  const install = (h: ModHit, versionId: string | null) => {
    setFetching(h.project_id)
    setError(null)
    api.fetchPack(h.project_id, versionId)
      .then(preview => { setDetail(null); setImporting({ preview }) })
      .catch(e => setError(errorCode(e)))
      .finally(() => setFetching(null))
  }

  return (
    <div className="explore">
      <p className="muted small">{t('explore.packsLead')}</p>
      <div className="explore-toolbar">
        <Field className="explore-search" label={t('explore.searchPacks')} icon={<SearchIcon size={18} />} value={query}
          placeholder={t('explore.searchPacks')} onChange={e => setQuery(e.target.value)} maxLength={100} />
        <Segmented<ModSort> label={t('explore.sort')} value={sort} onChange={setSort}
          options={SORTS.map(s => ({ value: s, label: t(`explore.sorts.${s}`) }))} />
      </div>
      {error && (
        <Notice tone="warn" title={t('explore.failedTitle')}>
          {t(`errors.${error}`, { defaultValue: t('errors.internal') })}{' '}
          <Button size="sm" variant="ghost" onClick={() => setRetry(n => n + 1)}>{t('versions.retry')}</Button>
        </Notice>
      )}
      {!page && !error && <Progress label={t('explore.searching')} />}
      {page && page.hits.length === 0 && <EmptyState icon={<SearchIcon size={32} />} title={t('explore.noResultsTitle')}>{t('explore.noPacksBody')}</EmptyState>}
      {page && page.hits.length > 0 && (
        <>
          <p className="muted small">{t('explore.packResults', { count: page.total_hits })}</p>
          <ul className="mod-results">
            {page.hits.map(h => (
              <li key={h.project_id} className="mod-card">
                <ModIcon url={h.icon_url} size={48} />
                <div className="mod-card-main">
                  <button type="button" className="mod-card-title" onClick={() => setDetail(h)}>{h.title}</button>
                  <PackMeta hit={h} />
                  <p className="small">{h.description}</p>
                  <span className="version-meta">
                    {h.display_categories.slice(0, 3).map(c => <Badge key={c}>{c}</Badge>)}
                    <Badge>{t('explore.fromModrinth')}</Badge>
                  </span>
                </div>
                <div className="mod-card-actions">
                  <Button size="sm" variant="soft" onClick={() => install(h, null)} disabled={fetching !== null}>
                    {fetching === h.project_id ? t('explore.fetchingPack') : t('instances.install')}
                  </Button>
                  <Button size="sm" variant="ghost" onClick={() => setDetail(h)}>{t('explore.details')}</Button>
                </div>
              </li>
            ))}
          </ul>
          {page.hits.length < page.total_hits && (
            <div><Button variant="ghost" onClick={more} disabled={loadingMore}>{loadingMore ? t('explore.searching') : t('explore.more')}</Button></div>
          )}
        </>
      )}
      {detail && <PackDetail hit={detail} fetching={fetching === detail.project_id} error={fetching === null ? error : null}
        onClose={() => setDetail(null)} onInstall={v => install(detail, v)} />}
    </div>
  )
}

function PackMeta({ hit: h }: { hit: ModHit }) {
  const { t, i18n } = useTranslation()
  return <small className="muted">{t('explore.byAuthor', { author: h.author })} · {t('explore.downloads', { count: h.downloads, short: shortCount(h.downloads, i18n.language) })}</small>
}


/** Ficha del modpack: resumen, sus versiones (cada una con su Minecraft y loader) y «Ver en Modrinth». */
function PackDetail({ hit: h, fetching, error, onClose, onInstall }: {
  hit: ModHit; fetching: boolean; error: string | null; onClose: () => void; onInstall: (versionId: string | null) => void
}) {
  const { t, i18n } = useTranslation()
  const [versions, setVersions] = useState<PackVersionRow[] | null>(null)
  const [loadError, setLoadError] = useState<string | null>(null)
  const [chosen, setChosen] = useState<string | null>(null)
  useEffect(() => {
    api.packVersions(h.project_id).then(list => {
      setVersions(list)
      setChosen((list.find(v => v.versionType === 'release') ?? list[0])?.id ?? null)
    }).catch(e => setLoadError(errorCode(e)))
  }, [h.project_id])
  const date = useMemo(() => new Intl.DateTimeFormat(i18n.language, { dateStyle: 'medium' }), [i18n.language])
  const recommended = versions?.find(v => v.versionType === 'release')?.id
  return (
    <Modal size="wide" title={h.title} onClose={onClose}
      actions={<>
        <Button variant="ghost" onClick={() => openUrl(packPage(h.slug))}>{t('explore.openModrinth')}</Button>
        <Button variant="primary" onClick={() => onInstall(chosen)} disabled={!chosen || fetching}>{fetching ? t('explore.fetchingPack') : t('explore.installPack')}</Button>
      </>}>
      <div className="mod-detail-head">
        <ModIcon url={h.icon_url} size={64} />
        <span>
          <PackMeta hit={h} />
          <p>{h.description}</p>
          <span className="version-meta">{h.display_categories.map(c => <Badge key={c}>{c}</Badge>)}</span>
        </span>
      </div>
      <span className="ui-field-label">{t('explore.packVersions')}</span>
      {!versions && !loadError && <Progress label={t('explore.loadingVersions')} />}
      {(loadError || error) && <Notice tone="warn" title={t('explore.failedTitle')}>{t(`errors.${loadError ?? error}`, { defaultValue: t('errors.internal') })}</Notice>}
      {versions && versions.length === 0 && <p className="muted small">{t('explore.noPackVersions')}</p>}
      {versions && versions.length > 0 && (
        <div className="pick-list pick-list--short" role="radiogroup" aria-label={t('explore.packVersions')}>
          {versions.slice(0, 30).map(v => (
            <button key={v.id} type="button" role="radio" aria-checked={v.id === chosen} className="pick-item" onClick={() => setChosen(v.id)}>
              <b>{v.versionNumber}</b>
              {v.id === recommended && <Badge tone="accent">{t('loaders.recommended')}</Badge>}
              {v.versionType !== 'release' && <Badge tone="warn">{t('loaders.test')}</Badge>}
              <small className="muted">
                {[v.gameVersions.join(', '), v.loaders.map(l => LOADER_NAMES[l] ?? l).join(', ')].filter(Boolean).join(' · ')}
                {v.date ? ` · ${date.format(new Date(v.date))}` : ''}
              </small>
            </button>
          ))}
        </div>
      )}
      <p className="muted small">{t('explore.packHint')}</p>
    </Modal>
  )
}
