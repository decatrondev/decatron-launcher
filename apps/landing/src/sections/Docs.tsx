import { useEffect } from 'react'
import { useTranslation } from 'react-i18next'
import { docs } from '@launcher/i18n'
import brand from '@brand'

type Section = { text?: string; note?: string; steps?: Record<string, string>; items?: Record<string, string> }

// Documentación pública (sin sesión). El contenido sale de packages/i18n/locales/*/docs.json;
// el orden de las secciones es el del archivo en español. Solo explica lo que la app ya hace.
export function Docs() {
  const { t, i18n } = useTranslation('docs')
  const sections = docs.es.sections as Record<string, Section>
  const vars = { email: brand.contact }
  const github = `${brand.repo}/blob/main/docs/${i18n.language === 'en' ? 'app/versions.md' : 'es/app/versiones.md'}`

  useEffect(() => {
    document.title = `${t('title')} · ${brand.name}`
    if (!window.location.hash) window.scrollTo(0, 0)
  }, [t])

  return (
    <article className="wrap legal docs">
      <a className="more" href="/">← {t('back')}</a>
      <h1>{t('title')}</h1>
      <p className="sub">{t('intro')}</p>
      <nav className="docs-toc" aria-label={t('contents')}>
        <b>{t('contents')}</b>
        <ul>
          {Object.keys(sections).map(key => <li key={key}><a href={`#${key}`}>{t(`sections.${key}.title`)}</a></li>)}
        </ul>
      </nav>
      {Object.entries(sections).map(([key, sec]) => (
        <section key={key} id={key}>
          <h2>{t(`sections.${key}.title`)}</h2>
          {sec.note && <p className="callout">{t(`sections.${key}.note`)}</p>}
          {sec.text && <p>{t(`sections.${key}.text`, vars)}</p>}
          {sec.steps && (
            <ol>
              {Object.keys(sec.steps).map(s => <li key={s}>{t(`sections.${key}.steps.${s}`)}</li>)}
            </ol>
          )}
          {sec.items && (
            <ul>
              {Object.keys(sec.items).map(item => <li key={item}>{t(`sections.${key}.items.${item}`, vars)}</li>)}
            </ul>
          )}
          {key === 'more' && <p><a className="more" href={github}>GitHub →</a></p>}
        </section>
      ))}
    </article>
  )
}
