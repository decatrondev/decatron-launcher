import { useTranslation } from 'react-i18next'
import { LANGS, type Lang } from '@launcher/i18n'
import { setLang } from '../i18n'
import type { Theme } from '../theme'

/** Idioma y tema: en la barra inferior del panel y debajo del login. */
export function Prefs({ theme, onToggleTheme }: { theme: Theme; onToggleTheme: () => void }) {
  const { i18n, t } = useTranslation()
  const other: Lang = i18n.resolvedLanguage === 'en' ? 'es' : 'en'
  return (
    <>
      <button className="adm-flat" type="button" lang={other} onClick={() => setLang(other)}>{LANGS[other]}</button>
      <button className="adm-flat" type="button" onClick={onToggleTheme}>
        {theme === 'dark' ? t('nav.themeLight') : t('nav.themeDark')}
      </button>
    </>
  )
}
