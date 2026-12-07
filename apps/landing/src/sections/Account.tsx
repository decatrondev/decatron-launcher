import { useTranslation } from 'react-i18next'

const ITEMS = ['password', 'local', 'open'] as const

export function Account() {
  const { t } = useTranslation()
  return (
    <section id="cuenta" className="wrap section">
      <h2>{t('account.title')}</h2>
      <p className="sub">{t('account.lead')}</p>
      <div className="cards">
        {ITEMS.map(key => (
          <article key={key} className="card">
            <h3>{t(`account.items.${key}.title`)}</h3>
            <p>{t(`account.items.${key}.text`)}</p>
          </article>
        ))}
      </div>
    </section>
  )
}
