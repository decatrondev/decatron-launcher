import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Badge } from '@launcher/ui/react'
import type { SeriesMine, SeriesStatus } from '../../api'
import brand from '@brand'
import { SeriesIcon } from '../../shell/icons'

/** Qué pasó y qué hacer, por el código del error. */
export function useSeriesError() {
  const { t } = useTranslation()
  return (code: string) => ({
    title: t([`seriesErrors.${code}.title`, `accountErrors.${code}.title`, 'seriesErrors.other.title']),
    body: t([`seriesErrors.${code}.body`, `accountErrors.${code}.body`, `errors.${code}`, 'seriesErrors.other.body'], { contact: brand.contact }),
  })
}

export function useDate() {
  const { i18n } = useTranslation()
  return (iso: string) => new Date(iso).toLocaleString(i18n.language, { dateStyle: 'medium', timeStyle: 'short' })
}

/** Lo de arriba de la ficha: el banner de la serie y, si no tiene o no carga, su imagen. */
export function SeriesBanner({ banner, image }: { banner: string | null; image: string | null }) {
  const [broken, setBroken] = useState<string | null>(null)
  if (!banner || broken === banner) return <SeriesImage url={image} large />
  return (
    <span className="series-banner" aria-hidden="true">
      <img src={banner} alt="" referrerPolicy="no-referrer" onError={() => setBroken(banner)} />
    </span>
  )
}

/** El logo de la serie; sin él, o si no carga, no ocupa sitio. */
export function SeriesLogo({ url, size }: { url: string | null; size: 'sm' | 'md' | 'lg' }) {
  const [broken, setBroken] = useState<string | null>(null)
  if (!url || broken === url) return null
  return <img className={`series-logo series-logo--${size}`} src={url} alt="" referrerPolicy="no-referrer" onError={() => setBroken(url)} />
}

/** En grande se ve entera, sobre ella misma difuminada: es una franja ancha y si no se cortaría. */
export function SeriesImage({ url, large }: { url: string | null; large?: boolean }) {
  const [broken, setBroken] = useState(false)
  return (
    <span className={large ? 'series-image series-image--lg' : 'series-image'} aria-hidden="true">
      {large && url && !broken && <img className="series-image-back" src={url} alt="" referrerPolicy="no-referrer" />}
      {url && !broken ? <img src={url} alt="" referrerPolicy="no-referrer" onError={() => setBroken(true)} /> : <SeriesIcon size={large ? 40 : 28} />}
    </span>
  )
}

/** Primero la situación de la persona; después, el estado de la serie si dice algo más. */
export function StatusBadges({ status, me, full }: { status: SeriesStatus; me: SeriesMine | null; full: boolean }) {
  const { t } = useTranslation()
  return (
    <>
      {me && <Badge tone={me === 'accepted' ? 'ok' : me === 'pending' ? 'warn' : 'neutral'}>{t(`series.me.${me}`)}</Badge>}
      {status !== 'open' && <Badge>{t(`series.status.${status}`)}</Badge>}
      {status === 'open' && !me && (full ? <Badge>{t('series.full')}</Badge> : <Badge tone="accent">{t('series.status.open')}</Badge>)}
    </>
  )
}
