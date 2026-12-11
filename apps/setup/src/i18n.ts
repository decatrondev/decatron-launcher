import i18n from 'i18next'
import { initReactI18next } from 'react-i18next'
import { LANGS, setup, type Lang } from '@launcher/i18n'
import brand from '@brand'

i18n.use(initReactI18next).init({
  resources: { es: { translation: setup.es }, en: { translation: setup.en } },
  lng: 'es',
  fallbackLng: 'es',
  interpolation: { escapeValue: false, defaultVariables: { brand: brand.name } },
})

i18n.on('languageChanged', l => { document.documentElement.lang = l })

/** El idioma del sistema; si no es uno de los nuestros, español (igual que la app). */
export function applySystemLang(known: string | null) {
  const l = (known ?? navigator.language).slice(0, 2)
  i18n.changeLanguage(l in LANGS ? (l as Lang) : 'es')
}
