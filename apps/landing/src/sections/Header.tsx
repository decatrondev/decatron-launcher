import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { LANGS, type Lang } from '@launcher/i18n'
import brand from '@brand'
import { setLang } from '../i18n'

type Theme = 'dark' | 'light'

function currentTheme(): Theme {
  return document.documentElement.dataset.theme === 'light' ? 'light' : 'dark'
}

export function Header() {
  const { t, i18n } = useTranslation()
  const [theme, setTheme] = useState<Theme>(currentTheme)

  const toggleTheme = () => {
    const next: Theme = theme === 'dark' ? 'light' : 'dark'
    if (next === 'light') document.documentElement.dataset.theme = 'light'
    else delete document.documentElement.dataset.theme
    try { localStorage.setItem('theme', next) } catch { /* ignorar */ }
    setTheme(next)
  }

  return (
    <header className="wrap bar">
      <a className="logo" href="/">
        <span className="mark" aria-hidden="true" />
        {brand.name}
      </a>
      <nav className="nav" aria-label={t('nav.main')}>
        <a href="/#funciones">{t('nav.features')}</a>
        <a href="/#streamers">{t('nav.streamers')}</a>
        <a href="/#cuenta">{t('nav.account')}</a>
      </nav>
      <div className="tools">
        <label className="sr-only" htmlFor="lang">{t('nav.lang')}</label>
        <select id="lang" className="control" value={i18n.language} onChange={e => setLang(e.target.value as Lang)}>
          {Object.entries(LANGS).map(([code, label]) => <option key={code} value={code}>{label}</option>)}
        </select>
        <button type="button" className="control" onClick={toggleTheme} aria-label={t('nav.theme')}>
          {theme === 'dark' ? t('nav.themeLight') : t('nav.themeDark')}
        </button>
      </div>
    </header>
  )
}
