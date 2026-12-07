import { useTranslation } from 'react-i18next'

export function Hero() {
  const { t } = useTranslation()
  return (
    <section className="hero">
      <div className="wrap hero-in">
        <span className="badge">{t('hero.badge')}</span>
        <h1>{t('hero.title')}</h1>
        <p className="lead">{t('hero.lead')}</p>
        <div className="actions">
          {/* Sin versión publicada: el botón queda desactivado y la nota explica por qué. */}
          <button type="button" className="btn primary" disabled aria-describedby="download-note">{t('hero.download')}</button>
          <a className="btn ghost" href="#funciones">{t('hero.more')}</a>
        </div>
        <p id="download-note" className="note">{t('hero.downloadNote')}</p>
        <p className="note">{t('hero.platforms')}</p>
        {/* Las reglas de uso de Minecraft piden el aviso de forma destacada: también aquí, no solo en el pie. */}
        <p className="note disclaimer">{t('footer.disclaimer')}</p>
      </div>
    </section>
  )
}
