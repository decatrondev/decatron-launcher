import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Segmented } from '@launcher/ui/react'
import { LANGS, type Lang } from '@launcher/i18n'
import { setLang } from '../i18n'
import { setThemePref, themePref, type ThemePref } from '../theme'

/** Ajustes: por ahora solo idioma y tema, que ya funcionan. El resto entra con la fase que lo hace funcionar. */
export function Settings() {
  const { t, i18n } = useTranslation()
  const [theme, setTheme] = useState<ThemePref>(themePref)

  const changeTheme = (v: ThemePref) => { setTheme(v); setThemePref(v) }

  return (
    <div className="view narrow">
      <h1>{t('settings.title')}</h1>
      <div className="setting">
        <span><b>{t('settings.language')}</b><small>{t('settings.languageDesc')}</small></span>
        <Segmented<Lang> label={t('settings.language')} value={i18n.language as Lang} onChange={setLang}
          options={Object.entries(LANGS).map(([value, label]) => ({ value: value as Lang, label }))} />
      </div>
      <div className="setting">
        <span><b>{t('settings.theme')}</b><small>{t('settings.themeDesc')}</small></span>
        <Segmented<ThemePref> label={t('settings.theme')} value={theme} onChange={changeTheme}
          options={[
            { value: 'system', label: t('settings.themeSystem') },
            { value: 'light', label: t('settings.themeLight') },
            { value: 'dark', label: t('settings.themeDark') },
          ]} />
      </div>
      <p className="muted small">{t('settings.saved')}</p>
    </div>
  )
}
