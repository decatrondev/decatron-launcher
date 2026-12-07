import { useTranslation } from 'react-i18next'

const ITEMS = ['instances', 'loaders', 'sources', 'accounts', 'series', 'updates'] as const

export function Features() {
  const { t } = useTranslation()
  return (
    <section id="funciones" className="wrap section">
      <h2>{t('features.title')}</h2>
      <p className="sub">{t('features.lead')}</p>
      <div className="cards">
        {ITEMS.map((key, i) => (
          <article key={key} className="card">
            <span className="num" aria-hidden="true">{String(i + 1).padStart(2, '0')}</span>
            <h3>{t(`features.items.${key}.title`)}</h3>
            <p>{t(`features.items.${key}.text`)}</p>
          </article>
        ))}
      </div>
    </section>
  )
}
