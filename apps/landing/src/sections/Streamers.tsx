import { useTranslation } from 'react-i18next'
import brand from '@brand'

const STEPS = ['link', 'choose', 'join'] as const

export function Streamers() {
  const { t } = useTranslation()
  return (
    <section id="streamers" className="band">
      <div className="wrap section split">
        <div className="split-text">
          <span className="badge">{t('streamers.badge')}</span>
          <h2>{t('streamers.title')}</h2>
          <p className="sub">{t('streamers.lead')}</p>
          <a className="more" href={brand.orgUrl}>{t('streamers.link')} →</a>
        </div>
        <ol className="steps">
          {STEPS.map((key, i) => (
            <li key={key}><strong>{i + 1}.</strong> {t(`streamers.steps.${key}`)}</li>
          ))}
        </ol>
      </div>
    </section>
  )
}
