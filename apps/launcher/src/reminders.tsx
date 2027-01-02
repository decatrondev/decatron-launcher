// Avisos antes de los eventos de las series donde juega la persona. El programa decide cuándo (reminders.rs); aquí se escriben,
// se muestran arriba en cualquier pantalla y, si el launcher no está delante, también con el sistema.
import { useEffect, useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Button, Notice } from '@launcher/ui/react'
import { api, onReminder, onSeriesOpen, type Reminder } from './api'
import { demoReminders } from './mock'
import { openSeries } from './views/series/open'
import { inTauri } from './window'

/** El texto que eligió el streamer, con los minutos que faltan y la hora de este equipo. */
export function reminderText(r: Reminder, lang: string, now: number): string {
  const at = new Date(r.startsAt), text = lang.startsWith('en') ? r.text.en : r.text.es
  const minutes = Math.max(1, Math.ceil((at.getTime() - now) / 60_000))
  return text.replaceAll('{minutes}', String(minutes)).replaceAll('{time}', at.toLocaleTimeString(lang, { hour: 'numeric', minute: '2-digit' }))
}

export function Reminders({ onSeries }: { onSeries: () => void }) {
  const { t, i18n } = useTranslation()
  const [list, setList] = useState<Reminder[]>([])
  const [now, setNow] = useState(Date.now)
  const go = useRef((_: string) => {})
  go.current = code => { openSeries(code); onSeries() }

  useEffect(() => {
    const stop = [
      onReminder(r => {
        setNow(Date.now())
        setList(l => [...l.filter(x => x.id !== r.id), r])
        api.showReminder(r.id, r.code, `${r.series}: ${r.title}`, reminderText(r, i18n.language, Date.now())).catch(() => {})
      }),
      onSeriesOpen(code => go.current(code)),
    ]
    api.watchReminders().catch(() => {})
    if (!inTauri) setList(demoReminders())
    return () => stop.forEach(f => f())
  }, [i18n])
  // Los minutos bajan solos, y al empezar el evento el aviso se va.
  useEffect(() => {
    if (list.length === 0) return
    const h = setInterval(() => setNow(Date.now()), 15_000)
    return () => clearInterval(h)
  }, [list.length])

  const shown = list.filter(r => Date.parse(r.startsAt) > now)
  if (shown.length === 0) return null
  const close = (id: string) => setList(l => l.filter(r => r.id !== id))
  return (
    <div className="reminders">
      {shown.map(r => (
        <Notice key={r.id} title={`${r.series}: ${r.title}`}>
          {reminderText(r, i18n.language, now)}
          <span className="notice-actions">
            <Button size="sm" variant="soft" onClick={() => { close(r.id); go.current(r.code) }}>{t('series.see')}</Button>
            <Button size="sm" variant="ghost" onClick={() => close(r.id)}>{t('play.dismiss')}</Button>
          </span>
        </Notice>
      ))}
    </div>
  )
}
