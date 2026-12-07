import { useTranslation } from 'react-i18next'
import brand from '@brand'

// Privacidad y términos se suman en la fase W2, cuando existan sus páginas.
export function Footer() {
  const { t } = useTranslation()
  return (
    <footer className="foot">
      <div className="wrap foot-in">
        <nav aria-label={t('footer.legal')}>
          <a href={`mailto:${brand.contact}`}>{t('footer.contact')}: {brand.contact}</a>
          <a href={brand.repo}>{t('footer.source')}</a>
        </nav>
        <p>{t('footer.disclaimer')}</p>
      </div>
    </footer>
  )
}
