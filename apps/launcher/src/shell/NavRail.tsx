import type { ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import type { View } from '../App'
import { CubeIcon, GearIcon, HomeIcon, SearchIcon, SeriesIcon, UserIcon } from './icons'

const TOP: { view: View; icon: ReactNode }[] = [
  { view: 'home', icon: <HomeIcon /> },
  { view: 'instances', icon: <CubeIcon /> },
  { view: 'explore', icon: <SearchIcon /> },
  { view: 'series', icon: <SeriesIcon /> },
  { view: 'accounts', icon: <UserIcon /> },
]

/** Barra de iconos de la izquierda (diseño F). Ajustes va abajo, separado. */
export function NavRail({ view, onGo }: { view: View; onGo: (v: View) => void }) {
  const { t } = useTranslation()
  const item = (v: View, icon: ReactNode) => (
    <button key={v} type="button" className="rail-item" aria-current={view === v ? 'page' : undefined} onClick={() => onGo(v)}>
      {icon}
      <span>{t(`nav.${v}`)}</span>
    </button>
  )
  return (
    <nav className="rail" aria-label={t('nav.label')}>
      <div className="rail-logo" aria-hidden="true" data-tauri-drag-region />
      {TOP.map(i => item(i.view, i.icon))}
      <div className="rail-spacer" data-tauri-drag-region />
      {item('settings', <GearIcon />)}
    </nav>
  )
}
