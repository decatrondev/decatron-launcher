import { useTranslation } from 'react-i18next'
import brand from '@brand'

export function Footer() {
  const { t } = useTranslation()
  return (
    <footer className="foot">
      <div className="wrap foot-in">
        <nav aria-label={t('footer.legal')}>
          <a href={t('footer.docsHref')}>{t('footer.docs')}</a>
          <a href={t('footer.privacyHref')}>{t('footer.privacy')}</a>
          <a href={t('footer.termsHref')}>{t('footer.terms')}</a>
          <a href={`mailto:${brand.contact}`}>{t('footer.contact')}: {brand.contact}</a>
          <a href={brand.repo}>{t('footer.source')}</a>
        </nav>
        <div className="foot-text">
          <p>{t('footer.disclaimer')}</p>
          <p>{t('footer.responsible', { org: brand.org })}</p>
        </div>
      </div>
    </footer>
  )
}
