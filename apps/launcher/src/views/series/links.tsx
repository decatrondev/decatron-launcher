import { useTranslation } from 'react-i18next'
import type { ReactNode } from 'react'
import { Button } from '@launcher/ui/react'
import { openUrl, type SeriesLink, type SeriesLinkKind } from '../../api'

// Trazos propios, no los logos oficiales: el nombre va siempre al lado.
const PATHS: Record<SeriesLinkKind, ReactNode> = {
  twitch: <path d="M5 3h15v11l-4 4h-4l-3 3v-3H5zM11 8v4M16 8v4" />,
  kick: <path d="M5 4h5v5l4-5h5l-6 8 6 8h-5l-4-5v5H5z" />,
  youtube: <><rect x="2" y="5" width="20" height="14" rx="4" /><path d="M10 9l5 3-5 3z" fill="currentColor" /></>,
  discord: <><path d="M8 5C6 5.5 4.5 6 4 7c-1.5 3-2 6-2 10 2 1.5 3.5 2 5 2l1.5-2M16 5c2 .5 3.5 1 4 2 1.5 3 2 6 2 10-2 1.5-3.5 2-5 2l-1.5-2M7 16.5c3 1 7 1 10 0M8 5l1 1.5h6L16 5" /><path d="M9 11.5v1M15 11.5v1" /></>,
  tiktok: <path d="M13 3v12a4 4 0 11-4-4M13 3c.5 3 2.5 5 6 5" />,
  instagram: <><rect x="3" y="3" width="18" height="18" rx="5" /><circle cx="12" cy="12" r="4" /><path d="M17 7h.01" /></>,
  x: <path d="M4 4l16 16M20 4L4 20" />,
  web: <><circle cx="12" cy="12" r="9" /><path d="M3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18" /></>,
}
const NAMES: Record<Exclude<SeriesLinkKind, 'web'>, string> = { twitch: 'Twitch', kick: 'Kick', youtube: 'YouTube', discord: 'Discord', tiktok: 'TikTok', instagram: 'Instagram', x: 'X' }

/** Las redes de la serie; se abren en el navegador. Una que este launcher no conozca no se muestra. */
export function SeriesLinks({ links }: { links: SeriesLink[] }) {
  const { t } = useTranslation()
  const known = links.filter(l => l.kind in PATHS)
  if (known.length === 0) return null
  return (
    <ul className="series-links" aria-label={t('series.links')}>
      {known.map(l => (
        <li key={l.kind}>
          <Button size="sm" variant="soft" title={l.url} onClick={() => openUrl(l.url).catch(() => {})}>
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">{PATHS[l.kind]}</svg>
            {l.kind === 'web' ? t('series.web') : NAMES[l.kind]}
          </Button>
        </li>
      ))}
    </ul>
  )
}
