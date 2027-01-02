// El aspecto de las series jugadas: se guarda en el equipo para que el Inicio se vea igual al abrir, y se pone al día con Decatron.
import { useEffect, useSyncExternalStore } from 'react'
import { api, errorCode, type SeriesDetail } from '../../api'
import { useAccounts } from '../../accounts'

export type SeriesLook = Pick<SeriesDetail['series'], 'name' | 'imageUrl' | 'logoUrl' | 'backgroundUrl' | 'accent' | 'links'> & { host: string; events?: SeriesDetail['series']['events'] }

const KEY = 'series-looks', MAX = 20, FRESH_MS = 5 * 60_000
let looks: Record<string, SeriesLook> = read()
const asked = new Map<string, number>()
const listeners = new Set<() => void>()

function read(): Record<string, SeriesLook> {
  try {
    const v: unknown = JSON.parse(localStorage.getItem(KEY) ?? '{}')
    return v && typeof v === 'object' ? v as Record<string, SeriesLook> : {}
  } catch { return {} }
}

function save(next: Record<string, SeriesLook>) {
  looks = next
  try { localStorage.setItem(KEY, JSON.stringify(next)) } catch { /* solo se pierde el recuerdo */ }
  listeners.forEach(f => f())
}

/** La última consultada queda al final; si hay demasiadas, se olvida la más vieja. */
export function rememberLook({ series: s }: SeriesDetail) {
  asked.set(s.code, Date.now())
  const { [s.code]: _, ...rest } = looks
  const entries = [...Object.entries(rest), [s.code, { name: s.name, imageUrl: s.imageUrl, logoUrl: s.logoUrl, backgroundUrl: s.backgroundUrl, accent: s.accent, links: s.links, events: s.events, host: s.host.displayName }] as const]
  save(Object.fromEntries(entries.slice(-MAX)))
}

/** El aspecto de esa serie, o null si no se conoce. Sin conexión o sin cuenta queda el último visto. */
export function useSeriesLook(code: string | undefined): SeriesLook | null {
  const all = useSyncExternalStore(f => { listeners.add(f); return () => { listeners.delete(f) } }, () => looks)
  const { view } = useAccounts()
  const connected = !!view?.decatron && !view.decatron.problem
  useEffect(() => {
    if (!code || !connected) return
    const refresh = () => {
      if (Date.now() - (asked.get(code) ?? 0) < FRESH_MS) return
      asked.set(code, Date.now())
      api.getSeries(code).then(rememberLook).catch(e => {
        if (errorCode(e) !== 'not_found') return
        const { [code]: _, ...rest } = looks
        save(rest)
      })
    }
    refresh()
    const h = setInterval(refresh, 60_000)
    return () => clearInterval(h)
  }, [code, connected])
  return code ? all[code] ?? null : null
}
