import { useCallback, useEffect, useState, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { Button, Card, EmptyState, Field, Notice, Progress, TabPanel, Tabs } from '@launcher/ui/react'
import brand from '@brand'
import type { View } from '../App'
import { api, errorCode, openUrl, type SeriesCard, type SeriesList } from '../api'
import { useAccounts } from '../accounts'
import { BookIcon, SeriesIcon } from '../shell/icons'
import { LoginDecatron } from './accounts/Decatron'
import { SeriesDetailView } from './series/Detail'
import { onOpenSeries, takeWanted } from './series/open'
import { SeriesImage, SeriesLogo, StatusBadges, useDate, useSeriesError } from './series/parts'

type Tab = 'guide' | 'series'
// Se recuerdan mientras la app está abierta.
let lastTab: Tab = 'series'
let lastOpen: string | null = null

/** Series de Decatron: verlas, abrir una con su código y pedir entrar. */
export function Series({ onGo }: { onGo: (v: View) => void }) {
  const { t } = useTranslation()
  const [wanted] = useState(takeWanted)
  const [tab, setTabState] = useState<Tab>(wanted ? 'series' : lastTab)
  const [open, setOpenState] = useState<string | null>(wanted ?? lastOpen)
  const setTab = (v: Tab) => { lastTab = v; setTabState(v) }
  const setOpen = (code: string | null) => { lastOpen = code; setOpenState(code) }
  useEffect(() => {
    onOpenSeries(code => { setTab('series'); setOpen(code) })
    return () => onOpenSeries(null)
  }, [])
  return (
    <div className="view">
      <h1>{t('series.title')}</h1>
      <Tabs<Tab> label={t('series.tabsLabel')} value={tab} onChange={setTab}
        tabs={[{ value: 'guide', label: t('series.tabGuide') }, { value: 'series', label: t('series.tabList') }]} />
      <TabPanel value={tab}>
        {tab === 'guide' && <Guide onGo={() => setTab('series')} />}
        {tab === 'series' && (
          <WithDecatron>
            {open ? <SeriesDetailView key={open} code={open} onBack={() => setOpen(null)} onAccounts={() => onGo('accounts')} /> : <List onOpen={setOpen} />}
          </WithDecatron>
        )}
      </TabPanel>
    </div>
  )
}

function Guide({ onGo }: { onGo: () => void }) {
  const { t, i18n } = useTranslation()
  const docs = `${brand.repo}/blob/main/docs/${i18n.language === 'en' ? 'app/series.md' : 'es/app/series.md'}`
  return (
    <div className="guide">
      <p className="guide-lead">{t('series.guide.lead')}</p>
      <Card>
        <h2>{t('series.guide.title')}</h2>
        <ol className="guide-steps">{(['s1', 's2', 's3', 's4'] as const).map(s => <li key={s}>{t(`series.guide.${s}`)}</li>)}</ol>
        <Button variant="soft" onClick={onGo}>{t('series.guide.go')}</Button>
      </Card>
      <Notice title={t('series.guide.waitTitle')}>{t('series.guide.waitBody')}</Notice>
      <Notice title={t('series.guide.eventsTitle')}>{t('series.guide.eventsBody')}</Notice>
      <Notice title={t('series.guide.modsTitle')}>{t('series.guide.modsBody')}</Notice>
      <Notice title={t('series.guide.roleTitle')}>{t('series.guide.roleBody')}</Notice>
      <Notice title={t('series.guide.dataTitle')}>{t('series.guide.dataBody')}</Notice>
      <div className="setting-actions"><Button variant="ghost" onClick={() => openUrl(docs)}><BookIcon size={18} /> {t('series.guide.docs')}</Button></div>
    </div>
  )
}

/** Las series piden la cuenta de Decatron. Si falta, se explica y se conecta desde aquí. */
function WithDecatron({ children }: { children: ReactNode }) {
  const { t } = useTranslation()
  const { view, setView } = useAccounts()
  const [login, setLogin] = useState(false)
  if (!view) return <Progress label={t('accounts.loading')} />
  const expired = view.decatron?.problem === 'sign_in_again'
  if (view.decatron && !expired) return children
  return (
    <>
      <EmptyState icon={<SeriesIcon size={32} />} title={t(expired ? 'series.expiredTitle' : 'series.connectTitle')}
        action={<Button variant="primary" onClick={() => setLogin(true)}>{t('decatron.login')}</Button>}>
        {t(expired ? 'series.expiredBody' : 'series.connectBody')}
      </EmptyState>
      {login && <LoginDecatron onClose={() => setLogin(false)} onDone={v => { setView(v); setLogin(false) }} />}
    </>
  )
}

function List({ onOpen }: { onOpen: (code: string) => void }) {
  const { t } = useTranslation()
  const [list, setList] = useState<SeriesList | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [code, setCode] = useState('')
  const [finding, setFinding] = useState(false)
  const [codeError, setCodeError] = useState<string | null>(null)
  const explain = useSeriesError()

  const load = useCallback(() => {
    setError(null)
    api.series().then(setList).catch(e => setError(errorCode(e)))
  }, [])
  useEffect(load, [load])

  const find = () => {
    setFinding(true)
    setCodeError(null)
    api.getSeries(code).then(d => onOpen(d.series.code)).catch(e => { setCodeError(errorCode(e)); setFinding(false) })
  }

  return (
    <div className="series series--list">
      <form className="series-code" onSubmit={e => { e.preventDefault(); if (code.trim() && !finding) find() }}>
        <Field label={t('series.code')} showLabel hint={codeError ? explain(codeError).body : t('series.codeHint')} invalid={!!codeError}
          value={code} maxLength={200} spellCheck={false} autoCapitalize="none" autoComplete="off" onChange={e => { setCode(e.target.value); setCodeError(null) }} />
        <Button type="submit" variant="primary" disabled={!code.trim() || finding}>{t(finding ? 'series.finding' : 'series.openCode')}</Button>
      </form>

      {error && <SeriesProblem code={error} onRetry={load} />}
      {!list && !error && <Progress label={t('series.loading')} />}
      {list && (
        <>
          <h2>{t('series.mine')}</h2>
          {list.mine.length === 0 ? <p className="muted small">{t('series.mineEmpty')}</p> : <Cards list={list.mine} onOpen={onOpen} />}
          <h2>{t('series.open')}</h2>
          {list.open.length === 0 ? <p className="muted small">{t('series.openEmpty')}</p> : <Cards list={list.open} onOpen={onOpen} />}
        </>
      )}
    </div>
  )
}

/** Un problema que no es de una serie en particular. Si falta el permiso nuevo, se vuelve a conectar desde aquí. */
export function SeriesProblem({ code, onRetry }: { code: string; onRetry: () => void }) {
  const { t } = useTranslation()
  const { setView } = useAccounts()
  const [login, setLogin] = useState(false)
  const explain = useSeriesError()
  const again = code === 'new_permission' || code === 'sign_in_again' || code === 'no_decatron'
  return (
    <>
      <Notice tone={code === 'new_permission' ? 'info' : 'warn'} title={explain(code).title}>
        {explain(code).body}{' '}
        <Button size="sm" variant="soft" onClick={() => (again ? setLogin(true) : onRetry())}>{t(again ? 'decatron.login' : 'accounts.retry')}</Button>
      </Notice>
      {login && <LoginDecatron onClose={() => setLogin(false)} onDone={v => { setView(v); setLogin(false); onRetry() }} />}
    </>
  )
}

function Cards({ list, onOpen }: { list: SeriesCard[]; onOpen: (code: string) => void }) {
  const { t } = useTranslation()
  const date = useDate()
  return (
    <ul className="series-grid">
      {list.map(s => (
        <li key={s.code}>
          <button type="button" className="series-card" onClick={() => onOpen(s.code)}>
            <SeriesImage url={s.imageUrl} />
            <span className="series-card-text">
              <span className="series-title">
                <SeriesLogo url={s.logoUrl} size="sm" />
                <span><b>{s.name}</b><span className="muted small">{t('series.by', { name: s.host.displayName })}</span></span>
              </span>
              <span className="version-meta"><StatusBadges status={s.status} me={s.me} full={s.accepted >= s.maxPlayers} /></span>
              <span className="muted small">
                {t('series.players', { n: s.accepted, max: s.maxPlayers })} · {s.packTitle ?? `Minecraft ${s.mcVersion}`}{s.startsAt && ` · ${date(s.startsAt)}`}
              </span>
            </span>
          </button>
        </li>
      ))}
    </ul>
  )
}

