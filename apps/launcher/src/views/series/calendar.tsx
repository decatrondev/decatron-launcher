import { useEffect, useState, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { Badge, Button, Card, Checkbox } from '@launcher/ui/react'
import { api, type SeriesEvent, type SettingsView } from '../../api'

/** Cuántas de las siguientes se ven antes de pedir el resto. */
const FIRST = 4
/** Lo que se sigue mostrando un evento que no dice cuánto dura, igual que en Decatron. */
const NO_LENGTH_MS = 2 * 3600_000

const start = (e: SeriesEvent) => Date.parse(e.startsAt)
const isNow = (e: SeriesEvent, now: number) => !e.canceled && start(e) <= now

/** Las que no han terminado, según el reloj del equipo: pasa a «En curso» y se va sola aunque nadie recargue. */
function useUpcoming(events: SeriesEvent[] | undefined) {
  const [now, setNow] = useState(Date.now)
  useEffect(() => { const h = setInterval(() => setNow(Date.now()), 20_000); return () => clearInterval(h) }, [])
  const left = (events ?? []).filter(e => (e.endsAt ? Date.parse(e.endsAt) : start(e) + NO_LENGTH_MS) > now)
  return { now, left, next: left.find(e => !e.canceled) }
}

function useEventTexts() {
  const { t, i18n } = useTranslation()
  const lang = i18n.language
  return {
    when: (e: SeriesEvent) => new Date(e.startsAt).toLocaleString(lang, { weekday: 'long', day: 'numeric', month: 'long', hour: 'numeric', minute: '2-digit' }),
    /** «en 25 minutos», «en 3 horas», «mañana», «en 4 días». */
    left: (e: SeriesEvent, now: number) => {
      if (isNow(e, now)) return t('series.calendar.now')
      const f = new Intl.RelativeTimeFormat(lang, { numeric: 'auto' }), minutes = Math.max(1, Math.round((start(e) - now) / 60_000))
      if (minutes < 60) return f.format(minutes, 'minute')
      if (minutes < 24 * 60) return f.format(Math.round(minutes / 60), 'hour')
      const day = (ms: number) => new Date(ms).setHours(12, 0, 0, 0)
      return f.format(Math.round((day(start(e)) - day(now)) / 86_400_000), 'day')
    },
  }
}

/** El calendario en la ficha: el próximo en grande y los que siguen, en la hora de este equipo. */
export function SeriesCalendar({ events, notice }: { events: SeriesEvent[]; notice: ReactNode }) {
  const { t } = useTranslation()
  const { now, left, next } = useUpcoming(events)
  const text = useEventTexts()
  const [all, setAll] = useState(false)
  if (left.length === 0) return null
  const rest = left.filter(e => e !== next)
  return (
    <Card>
      <h2>{t(next ? 'series.calendar.next' : 'series.calendar.title')}</h2>
      {next && (
        <div className="series-next">
          <h3>{next.title}</h3>
          <span className="version-meta">
            <span>{text.when(next)}</span>
            <Badge tone={isNow(next, now) ? 'ok' : 'accent'}>{text.left(next, now)}</Badge>
            {next.moved && <Badge tone="warn">{t('series.calendar.moved')}</Badge>}
          </span>
          {next.note && <p className="series-text">{next.note}</p>}
        </div>
      )}
      {rest.length > 0 && (
        <ul className="series-events">
          {rest.slice(0, all ? undefined : FIRST).map(e => (
            <li key={`${e.eventId}-${e.date}`}>
              <b className={e.canceled ? 'is-canceled' : undefined}>{e.title}</b>
              <span className="version-meta">
                <span>{text.when(e)}</span>
                {e.canceled ? <Badge>{t('series.calendar.canceled')}</Badge> : e.moved && <Badge tone="warn">{t('series.calendar.moved')}</Badge>}
              </span>
            </li>
          ))}
        </ul>
      )}
      <div className="setting-actions">
        <span className="muted small">{t('series.calendar.yourTime')}</span>
        {rest.length > FIRST && <Button size="sm" variant="ghost" aria-expanded={all} onClick={() => setAll(!all)}>{t(all ? 'series.lessNews' : 'series.calendar.more')}</Button>}
      </div>
      {notice}
    </Card>
  )
}

/** Que el launcher avise, o no, antes de los eventos de esta serie. */
export function EventNotice({ code, minutes }: { code: string; minutes: number }) {
  const { t } = useTranslation()
  const [s, setS] = useState<SettingsView | null>(null)
  useEffect(() => { api.settings().then(setS).catch(() => {}) }, [])
  if (!s) return null
  return (
    <div className="series-notice">
      {s.seriesNotices ? (
        <>
          <Checkbox label={t('series.calendar.notify', { count: minutes })} checked={!s.mutedSeries.includes(code)} onChange={on => api.muteSeries(code, !on).then(setS).catch(() => {})} />
          <span className="muted small">{t('series.calendar.notifyHint')}</span>
        </>
      ) : <span className="muted small">{t('series.calendar.notifyOff')}</span>}
    </div>
  )
}

/** En el Inicio: el próximo y, si antes había uno cancelado, también se dice. */
export function NextEvent({ events }: { events: SeriesEvent[] | undefined }) {
  const { t } = useTranslation()
  const { now, left, next } = useUpcoming(events)
  const text = useEventTexts()
  const off = left[0]?.canceled ? left[0] : null
  if (!next && !off) return null
  return (
    <div className="home-event">
      {off && <span><span className="ui-label">{t('series.calendar.canceled')}</span><span className="small"><span className="is-canceled">{off.title}</span> · {text.when(off)}</span></span>}
      {next && <span><span className="ui-label">{t('series.calendar.next')}</span><b>{next.title}</b><span className="small">{text.when(next)} · {text.left(next, now)}</span></span>}
    </div>
  )
}
