import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { LANGS, type Lang } from '@launcher/i18n'
import brand from '@brand'
import { setLang } from './i18n'

type Theme = 'dark' | 'light'

function currentTheme(): Theme {
  return document.documentElement.dataset.theme === 'light' ? 'light' : 'dark'
}

// Página provisional de la fase W0: la portada real (propuesta D) llega en W1.
export function App() {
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
    <div className="page">
      <header className="bar">
        <a className="logo" href="/">
          <span className="mark" aria-hidden="true" />
          {brand.name}
        </a>
        <div className="tools">
          <label className="sr-only" htmlFor="lang">{t('nav.lang')}</label>
          <select id="lang" value={i18n.language} onChange={e => setLang(e.target.value as Lang)}>
            {Object.entries(LANGS).map(([code, label]) => <option key={code} value={code}>{label}</option>)}
          </select>
          <button type="button" onClick={toggleTheme} aria-label={t('nav.theme')}>
            {theme === 'dark' ? t('nav.themeLight') : t('nav.themeDark')}
          </button>
        </div>
      </header>

      <main className="hero">
        <span className="badge">{t('soon.badge')}</span>
        <h1>{t('soon.title')}</h1>
        <p className="lead">{t('soon.lead')}</p>
        <p className="small">{t('soon.platforms')}</p>
      </main>

      <footer className="foot">
        <nav aria-label="Legal">
          <a href={`mailto:${brand.contact}`}>{t('footer.contact')}</a>
          <a href={brand.repo}>{t('footer.source')}</a>
        </nav>
        <p>{t('footer.disclaimer')}</p>
      </footer>
    </div>
  )
}
