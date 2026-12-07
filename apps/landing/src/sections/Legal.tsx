import { useEffect } from 'react'
import { useTranslation } from 'react-i18next'
import { legal } from '@launcher/i18n'
import brand from '@brand'

export type LegalKind = 'privacy' | 'terms'

// Página de privacidad o términos. El contenido sale de packages/i18n/locales/*/legal.json;
// el orden de las secciones es el del archivo en español.
export function Legal({ kind }: { kind: LegalKind }) {
  const { t } = useTranslation('legal')
  const sections = legal.es[kind].sections as Record<string, { items?: Record<string, string>; text?: string; note?: string }>
  const vars = { email: brand.contact, org: brand.org }

  useEffect(() => {
    document.title = `${t(`${kind}.title`)} · ${brand.name}`
    window.scrollTo(0, 0)
  }, [kind, t])

  return (
    <article className="wrap legal">
      <a className="more" href="/">← {t('back')}</a>
      <h1>{t(`${kind}.title`)}</h1>
      <p className="note">{t('updated')}</p>
      <p className="sub">{t(`${kind}.intro`)}</p>
      {Object.entries(sections).map(([key, sec]) => (
        <section key={key}>
          <h2>{t(`${kind}.sections.${key}.title`)}</h2>
          {sec.note && <p className="callout">{t(`${kind}.sections.${key}.note`)}</p>}
          {sec.text && <p>{t(`${kind}.sections.${key}.text`, vars)}</p>}
          {sec.items && (
            <ul>
              {Object.keys(sec.items).map(item => (
                <li key={item}>{t(`${kind}.sections.${key}.items.${item}`, vars)}</li>
              ))}
            </ul>
          )}
        </section>
      ))}
    </article>
  )
}
