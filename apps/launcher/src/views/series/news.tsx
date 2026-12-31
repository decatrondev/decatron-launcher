import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Badge, Button, Card } from '@launcher/ui/react'
import { openUrl, type SeriesNews as News, type SeriesSponsor } from '../../api'
import { useDate } from './parts'

/** Cuántas se ven antes de pedir el resto. */
const FIRST = 3

/** Una imagen que no carga no deja hueco. */
function Picture({ url, className }: { url: string | null; className: string }) {
  const [broken, setBroken] = useState<string | null>(null)
  if (!url || broken === url) return null
  return <img className={className} src={url} alt="" loading="lazy" referrerPolicy="no-referrer" onError={() => setBroken(url)} />
}

/** Las noticias de la serie, en el orden del panel: la fijada y después las más nuevas. */
export function SeriesNews({ news }: { news: News[] }) {
  const { t } = useTranslation()
  const date = useDate()
  const [all, setAll] = useState(false)
  if (news.length === 0) return null
  return (
    <Card>
      <h2>{t('series.news')}</h2>
      <ul className="series-news">
        {news.slice(0, all ? undefined : FIRST).map(n => (
          <li key={n.id}>
            <Picture url={n.imageUrl} className="series-news-image" />
            <div>
              <h3>{n.title}</h3>
              <span className="version-meta"><span>{date(n.createdAt)}</span>{n.pinned && <Badge tone="accent">{t('series.pinned')}</Badge>}</span>
              {n.body && <p className="series-text">{n.body}</p>}
            </div>
          </li>
        ))}
      </ul>
      {news.length > FIRST && <span><Button size="sm" variant="ghost" aria-expanded={all} onClick={() => setAll(!all)}>{t(all ? 'series.lessNews' : 'series.moreNews', { count: news.length })}</Button></span>}
    </Card>
  )
}

/** Quienes apoyan la serie. Con página, se abre en el navegador. */
export function SeriesSponsors({ sponsors }: { sponsors: SeriesSponsor[] }) {
  const { t } = useTranslation()
  if (sponsors.length === 0) return null
  return (
    <Card>
      <h2>{t('series.sponsors')}</h2>
      <ul className="series-sponsors">
        {sponsors.map((s, i) => {
          const inside = <><Picture url={s.logo} className="series-sponsor-logo" /><b>{s.name}</b></>
          return (
            <li key={i}>
              {s.url ? <button type="button" title={s.url} onClick={() => openUrl(s.url).catch(() => {})}>{inside}</button> : <span>{inside}</span>}
            </li>
          )
        })}
      </ul>
    </Card>
  )
}
