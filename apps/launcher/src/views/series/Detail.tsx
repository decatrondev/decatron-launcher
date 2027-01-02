import { useCallback, useEffect, useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Button, Card, Checkbox, Modal, Notice, Progress } from '@launcher/ui/react'
import { api, errorCode, type Instance, type OwnPack, type SeriesDetail } from '../../api'
import { Face, useAccounts } from '../../accounts'
import { PlayButton, useGames } from '../../games'
import { LOADER_NAMES } from '../../loaders'
import { BackIcon } from '../../shell/icons'
import { isReady, useStore } from '../../store'
import { formatBytes, useTasks } from '../../tasks'
import { SeriesProblem } from '../Series'
import { useAccent } from '../../accent'
import { EventNotice, SeriesCalendar } from './calendar'
import { SeriesLinks } from './links'
import { rememberLook } from './look'
import { SeriesNews, SeriesSponsors } from './news'
import { SeriesBanner, SeriesLogo, StatusBadges, useDate, useSeriesError } from './parts'

/** Mientras se espera una respuesta, cada cuánto se vuelve a mirar. */
const WAIT_MS = 60_000
/** Con la ficha abierta, cada cuánto se ponen al día el calendario y las noticias. */
const REFRESH_MS = 5 * 60_000

/** Una serie: sus datos, la situación de la persona y pedir entrar o salir. */
export function SeriesDetailView({ code, onBack, onAccounts }: { code: string; onBack: () => void; onAccounts: () => void }) {
  const { t } = useTranslation()
  const date = useDate()
  const explain = useSeriesError()
  const { instances } = useStore()
  const [detail, setDetail] = useState<SeriesDetail | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [actionError, setActionError] = useState<string | null>(null)
  const [open, setOpen] = useState<'join' | 'leave' | null>(null)
  const [busy, setBusy] = useState(false)

  const style = useAccent(detail?.series.accent)

  const load = useCallback(() => {
    api.getSeries(code).then(d => { setDetail(d); setError(null); rememberLook(d) }).catch(e => setError(errorCode(e)))
  }, [code])
  useEffect(load, [load])
  // La lista pudo quedar a media página: la ficha se lee desde arriba.
  const top = useRef<HTMLSpanElement>(null)
  useEffect(() => { top.current?.closest('.view')?.scrollIntoView() }, [])
  const waiting = detail?.me.status === 'pending'
  useEffect(() => {
    const h = setInterval(load, waiting ? WAIT_MS : REFRESH_MS)
    return () => clearInterval(h)
  }, [waiting, load])
  // Al volver a la ventana, por si el streamer ya respondió.
  useEffect(() => { window.addEventListener('focus', load); return () => window.removeEventListener('focus', load) }, [load])

  const back = <span ref={top}><Button size="sm" variant="ghost" onClick={onBack}><BackIcon /> {t('series.back')}</Button></span>
  if (!detail) return <div className="series">{back}{error ? <SeriesProblem code={error} onRetry={load} /> : <Progress label={t('series.loading')} />}</div>

  const { series: s, me } = detail
  const local = instances?.find(i => i.series?.code === s.code)
  const full = s.accepted >= s.maxPlayers
  const leave = () => {
    setOpen(null)
    setBusy(true)
    setActionError(null)
    api.leaveSeries(s.code).then(load).catch(e => setActionError(errorCode(e))).finally(() => setBusy(false))
  }
  const r = s.requirement
  const need = t(`series.need.${r.mode}`, { tier: r.minSubTier })
    + (r.mode === 'followers' && r.minFollowDays > 0 ? ` ${t('series.needDays', { count: r.minFollowDays })}` : '')
  const situation = me.blocked ? 'blocked' : s.status === 'ended' ? 'ended' : me.status ?? (s.status !== 'open' ? 'closed' : full ? 'full' : 'can')

  return (
    <div className="series series--detail" style={style}>
      {back}
      {/* Lo que se ve es de antes: se avisa sin quitarlo. */}
      {error && <SeriesProblem code={error} onRetry={load} />}
      <SeriesBanner banner={s.bannerUrl} image={s.imageUrl} />
      <div className="series-title">
        <SeriesLogo url={s.logoUrl} size="md" />
        <div className="detail-title">
          <h2>{s.name}</h2>
          <span className="version-meta">
            <span>{t('series.by', { name: s.host.displayName })}</span>
            <StatusBadges status={s.status} me={me.blocked ? null : me.status} full={full} />
          </span>
        </div>
      </div>
      <SeriesLinks links={s.links} />
      <Card className="series-me">
        <h2>{t(`series.now.${situation}.title`)}</h2>
        <p className="muted small">{t(`series.now.${situation}.body`, { name: me.mcName ?? '', host: s.host.displayName })}</p>
        {situation === 'accepted' && <Ready detail={detail} onAccounts={onAccounts} />}
        {situation !== 'accepted' && local && <p className="muted small">{t('series.kept', { name: local.name })}</p>}
        {situation === 'accepted' && !me.hasAddress && <p className="muted small">{t('series.noAddress')}</p>}
        {actionError && <Notice tone="warn" title={explain(actionError).title}>{explain(actionError).body}</Notice>}
        <div className="setting-actions">
          {situation === 'can' && <Button variant="primary" onClick={() => setOpen('join')}>{t('series.join')}</Button>}
          {(situation === 'pending' || situation === 'accepted') && <Button variant="ghost" disabled={busy} onClick={() => setOpen('leave')}>{t(situation === 'pending' ? 'series.withdraw' : 'series.leave')}</Button>}
        </div>
      </Card>

      {me.isOwner && s.ownDraft && <Draft detail={detail} draft={s.ownDraft} onAccounts={onAccounts} />}

      <SeriesCalendar events={s.events} notice={situation === 'accepted' && s.noticeMinutes ? <EventNotice code={s.code} minutes={s.noticeMinutes} /> : null} />
      <SeriesNews news={s.news} />

      {s.description && <p className="series-text">{s.description}</p>}

      <Card>
        <h2>{t('series.dataTitle')}</h2>
        <dl className="series-facts">
          <dt>{t('series.factPlayers')}</dt><dd>{t('series.players', { n: s.accepted, max: s.maxPlayers })}</dd>
          <dt>{t('series.factNeed')}</dt><dd>{need} {t(`series.approval.${r.approval}`)}</dd>
          <dt>{t('series.factGame')}</dt>
          <dd>Minecraft {s.mcVersion}{s.loader !== 'vanilla' && ` · ${LOADER_NAMES[s.loader]}`}{s.packTitle && ` · ${s.packTitle}${s.packVersionName ? ` (${s.packVersionName})` : ''}`}</dd>
          {s.startsAt && <><dt>{t('series.factStarts')}</dt><dd>{date(s.startsAt)}</dd></>}
          {s.endsAt && <><dt>{t('series.factEnds')}</dt><dd>{date(s.endsAt)}</dd></>}
        </dl>
      </Card>
      {s.rules && <Card><h2>{t('series.rules')}</h2><p className="series-text">{s.rules}</p></Card>}
      <SeriesSponsors sponsors={s.sponsors} />

      {open === 'join' && <JoinModal detail={detail} onClose={() => setOpen(null)} onAccounts={onAccounts} onDone={d => { setDetail(d); setOpen(null) }} />}
      {open === 'leave' && (
        <Modal title={t(waiting ? 'series.withdrawTitle' : 'series.leaveTitle')} onClose={() => setOpen(null)}
          actions={<>
            <Button data-autofocus onClick={() => setOpen(null)}>{t('accounts.cancel')}</Button>
            <Button variant="primary" onClick={leave}>{t(waiting ? 'series.withdraw' : 'series.leave')}</Button>
          </>}>
          <p>{t(waiting ? 'series.withdrawBody' : 'series.leaveBody')}</p>
        </Modal>
      )}
    </div>
  )
}

/** ¿La instancia tiene lo que pide la serie? (El programa lo vuelve a comprobar al jugar.) */
function upToDate(i: Instance, s: SeriesDetail['series']): boolean {
  if (s.packProjectId) return i.pack?.projectId === s.packProjectId && i.pack.versionId === s.packVersionId
  const has = i.loader?.kind ?? 'vanilla'
  // Fabric solo no cambia el juego: lo usa el aspecto de la serie.
  return !i.pack && i.version === s.mcVersion && (has === s.loader || (s.loader === 'vanilla' && has === 'fabric'))
}

/** Cómo va lo que se está preparando: la serie que se juega o su borrador. */
function usePreparing(code: string, draft: boolean) {
  const { t, i18n } = useTranslation()
  const { preparing, installer } = useGames()
  const tasks = useTasks()
  const explain = useSeriesError()
  const p = preparing?.code === code && preparing.draft === draft ? preparing : null
  const task = tasks.list.find(x => x.id === p?.task)
  const known = task?.phase === 'files' && task.totalBytes > 0
  const notices = <>
    {p?.error && <Notice tone="warn" title={explain(p.error).title}>{explain(p.error).body}</Notice>}
    {p && installer.notice && <Notice tone="warn" title={installer.notice.title}>{installer.notice.body}</Notice>}
    {p && p.blocked.length > 0 && <Notice tone="warn" title={t('import.blockedTitle', { count: p.blocked.length })}>{t('series.blocked')} {p.blocked.join(', ')}</Notice>}
  </>
  const progress = p?.busy ? <>
    <Progress label={t('series.preparing')} value={known ? task.doneBytes / task.totalBytes : undefined} />
    <span className="muted small">
      {known ? t('tasks.bytes', { done: formatBytes(task.doneBytes, i18n.language), total: formatBytes(task.totalBytes, i18n.language) }) : t('series.preparing')} · {t('series.preparingHint')}
    </span>
  </> : null
  return { notices, progress }
}

/** El modpack sin publicar, que solo ve el dueño: se instala aparte y se abre sin entrar al servidor. */
function Draft({ detail: { series: s }, draft: d, onAccounts }: { detail: SeriesDetail; draft: OwnPack; onAccounts: () => void }) {
  const { t, i18n } = useTranslation()
  const date = useDate()
  const { instances } = useStore()
  const { preparing, prepare } = useGames()
  const { notices, progress } = usePreparing(s.code, true)
  const i = instances?.find(x => x.pack?.projectId === `draft-${s.code}`)
  const ready = i?.pack?.versionId === String(d.id)
  return (
    <Card className="series-me">
      <h2>{t('series.draft.title')}</h2>
      <p className="muted small">{d.name} · v{d.number} · Minecraft {d.mcVersion} · {formatBytes(d.size, i18n.language)}</p>
      <p>{t(ready ? 'series.draft.play' : 'series.draft.body')}</p>
      {d.blocking > 0 && <Notice tone="warn" title={t('series.draft.problemTitle')}>{t('series.draft.problemBody')}</Notice>}
      {d.testedAt && <Notice title={t('series.draft.testedTitle')}>{t('series.draft.testedBody', { date: date(d.testedAt) })}</Notice>}
      {notices}
      {progress ?? (i && ready
        ? <span><PlayButton instance={i} onNeedAccount={onAccounts} /></span>
        : <span><Button variant="soft" disabled={!instances || preparing?.busy} onClick={() => prepare(s.code, true)}>{t('series.draft.test')}</Button></span>)}
    </Card>
  )
}

/** Preparar o actualizar la instancia de la serie y jugar. */
function Ready({ detail: { series: s, me }, onAccounts }: { detail: SeriesDetail; onAccounts: () => void }) {
  const { t } = useTranslation()
  const { instances } = useStore()
  const { active } = useAccounts()
  const { preparing, prepare } = useGames()
  const { notices, progress } = usePreparing(s.code, false)
  const i = instances?.find(x => x.series?.code === s.code)
  const old = i && !upToDate(i, s)
  const game = s.packTitle ? `${s.packTitle}${s.packVersionName ? ` (${s.packVersionName})` : ''}` : `Minecraft ${s.mcVersion}`
  const other = active && me.mcUuid && active.id.replaceAll('-', '').toLowerCase() !== me.mcUuid.replaceAll('-', '').toLowerCase()
  return (
    <>
      {other && <Notice tone="warn" title={t('playErrors.series_account.title')}>
        {t('series.otherAccount', { name: me.mcName, current: active.name })} <Button size="sm" variant="soft" onClick={onAccounts}>{t('panel.changeAccount')}</Button>
      </Notice>}
      {notices}
      {progress ? progress : !i ? (
        <>
          <p className="muted small">{t('series.prepareBody', { game })}</p>
          <span><Button variant="primary" disabled={!instances || preparing?.busy} onClick={() => prepare(s.code)}>{t('series.prepare')}</Button></span>
        </>
      ) : old ? (
        <Notice title={t('series.oldTitle')}>
          {t('series.oldBody', { game })}
          {s.ownPack?.note && <span className="series-note"><b>{t('series.changes')}</b> {s.ownPack.note}</span>}
          {' '}<Button size="sm" variant="primary" disabled={preparing?.busy} onClick={() => prepare(s.code)}>{t('mods.update')}</Button>
        </Notice>
      ) : (me.hasAddress || !isReady(i)) && (
        <>
          <p className="muted small">{t(isReady(i) ? 'series.playBody' : 'series.installBody')}</p>
          <span><PlayButton instance={i} onNeedAccount={onAccounts} /></span>
        </>
      )}
    </>
  )
}

/** Pedir entrar: con qué cuenta de Minecraft, las reglas, la pregunta y qué datos se envían. */
function JoinModal({ detail, onClose, onAccounts, onDone }: { detail: SeriesDetail; onClose: () => void; onAccounts: () => void; onDone: (d: SeriesDetail) => void }) {
  const { t } = useTranslation()
  const { active } = useAccounts()
  const explain = useSeriesError()
  const { series: s } = detail
  const [answer, setAnswer] = useState('')
  const [accepted, setAccepted] = useState(false)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const send = () => {
    setBusy(true)
    setError(null)
    api.joinSeries(s.code, answer, accepted).then(onDone).catch(e => { setError(errorCode(e)); setBusy(false) })
  }
  return (
    <Modal title={t('series.joinTitle', { name: s.name })} onClose={onClose}
      actions={<>
        <Button variant="ghost" onClick={onClose}>{t('accounts.cancel')}</Button>
        <Button variant="primary" disabled={busy || !active || (s.rules !== '' && !accepted)} onClick={send}>{t(busy ? 'series.sending' : 'series.send')}</Button>
      </>}>
      {error && <Notice tone="warn" title={explain(error).title}>{explain(error).body}</Notice>}
      {active ? (
        <div className="series-player">
          <Face account={active} />
          <span><b>{active.name}</b><small className="muted">{t('series.joinAs')}</small></span>
          <Button size="sm" variant="ghost" disabled={busy} onClick={onAccounts}>{t('panel.changeAccount')}</Button>
        </div>
      ) : (
        <Notice tone="warn" title={t('series.needMinecraft')}>{t('series.needMinecraftBody')} <Button size="sm" variant="soft" onClick={onAccounts}>{t('panel.goAccounts')}</Button></Notice>
      )}
      {s.question && (
        <label className="ui-field-wrap">
          <span className="ui-field-label">{s.question}</span>
          <textarea className="series-answer" rows={3} maxLength={300} value={answer} disabled={busy} onChange={e => setAnswer(e.target.value)} />
        </label>
      )}
      {s.rules && (
        <>
          <p className="series-rules" tabIndex={0}>{s.rules}</p>
          <Checkbox label={t('series.acceptRules')} checked={accepted} onChange={setAccepted} />
        </>
      )}
      <p className="muted small">{t('series.privacy', { host: s.host.displayName })}</p>
    </Modal>
  )
}
