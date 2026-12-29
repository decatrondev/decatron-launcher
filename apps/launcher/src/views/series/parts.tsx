import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Badge } from '@launcher/ui/react'
import type { SeriesMine, SeriesStatus } from '../../api'
import { SeriesIcon } from '../../shell/icons'

/** Qué pasó y qué hacer, por el código del error. */
export function useSeriesError() {
  const { t } = useTranslation()
  return (code: string) => ({
    title: t(`seriesErrors.${code}.title`, { defaultValue: t(`accountErrors.${code}.title`, { defaultValue: t('seriesErrors.other.title') }) }),
    body: t(`seriesErrors.${code}.body`, { defaultValue: t(`accountErrors.${code}.body`, { defaultValue: t('seriesErrors.other.body') }) }),
  })
}

export function useDate() {
  const { i18n } = useTranslation()
  return (iso: string) => new Date(iso).toLocaleString(i18n.language, { dateStyle: 'medium', timeStyle: 'short' })
}

export function SeriesImage({ url, large }: { url: string | null; large?: boolean }) {
  const [broken, setBroken] = useState(false)
  return (
    <span className={large ? 'series-image series-image--lg' : 'series-image'} aria-hidden="true">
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
