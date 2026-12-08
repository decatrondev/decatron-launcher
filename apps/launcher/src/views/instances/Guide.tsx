import { useTranslation } from 'react-i18next'
import { Button, Card, Notice } from '@launcher/ui/react'
import brand from '@brand'
import { openUrl } from '../../api'
import { BookIcon } from '../../shell/icons'

const STEPS = ['step1', 'step2', 'step3', 'step4'] as const

/** Guía de la pestaña: pasos para dejar una versión lista, avisos y enlace a la documentación. */
export function Guide({ onGo }: { onGo: (tab: 'versions') => void }) {
  const { t, i18n } = useTranslation()
  const docs = `${brand.repo}/blob/main/docs/${i18n.language === 'en' ? 'app/versions.md' : 'es/app/versiones.md'}`
  return (
    <div className="guide">
      <p className="guide-lead">{t('guide.lead')}</p>
      <Card>
        <h2>{t('guide.stepsTitle')}</h2>
        <ol className="guide-steps">
          {STEPS.map(s => <li key={s}>{t(`guide.${s}`)}</li>)}
        </ol>
        <Button variant="soft" onClick={() => onGo('versions')}>{t('guide.goVersions')}</Button>
      </Card>
      <Card>
        <h2>{t('guide.repairTitle')}</h2>
        <p className="muted small">{t('guide.repairBody')}</p>
      </Card>
      <Notice title={t('guide.safeTitle')}>{t('guide.safeBody')}</Notice>
      <Notice title={t('guide.offlineTitle')}>{t('guide.offlineBody')}</Notice>
      <Notice title={t('guide.playTitle')}>{t('guide.playBody')}</Notice>
      <div>
        <Button variant="ghost" onClick={() => openUrl(docs)}><BookIcon size={18} /> {t('guide.docs')}</Button>
      </div>
    </div>
  )
}
