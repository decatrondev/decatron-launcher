import { useTranslation } from 'react-i18next'
import { Button, Card, Notice } from '@launcher/ui/react'
import brand from '@brand'
import { openUrl } from '../../api'
import { BookIcon } from '../../shell/icons'

const INSTANCE_STEPS = ['step1', 'step2', 'step3', 'step4'] as const
const VERSION_STEPS = ['vstep1', 'vstep2', 'vstep3'] as const
const LOADER_STEPS = ['lstep1', 'lstep2', 'lstep3', 'lstep4'] as const

/** Guía de la pestaña: pasos para dejar una instancia lista, avisos y enlace a la documentación. */
export function Guide({ onGo }: { onGo: (tab: 'instances' | 'versions') => void }) {
  const { t, i18n } = useTranslation()
  const en = i18n.language === 'en'
  const docs = (en_: string, es: string) => `${brand.repo}/blob/main/docs/${en ? `app/${en_}` : `es/app/${es}`}`
  return (
    <div className="guide">
      <p className="guide-lead">{t('guide.lead')}</p>
      <Card>
        <h2>{t('guide.stepsTitle')}</h2>
        <ol className="guide-steps">
          {INSTANCE_STEPS.map(s => <li key={s}>{t(`guide.${s}`)}</li>)}
        </ol>
        <Button variant="soft" onClick={() => onGo('instances')}>{t('guide.goInstances')}</Button>
      </Card>
      <Card>
        <h2>{t('guide.loadersTitle')}</h2>
        <p className="muted small">{t('guide.loadersBody')}</p>
        <ol className="guide-steps">
          {LOADER_STEPS.map(s => <li key={s}>{t(`guide.${s}`)}</li>)}
        </ol>
      </Card>
      <Card>
        <h2>{t('guide.importTitle')}</h2>
        <p className="muted small">{t('guide.importBody')}</p>
      </Card>
      <Card>
        <h2>{t('guide.packupTitle')}</h2>
        <p className="muted small">{t('guide.packupBody')}</p>
      </Card>
      <Card>
        <h2>{t('guide.optionsTitle')}</h2>
        <p className="muted small">{t('guide.optionsBody')}</p>
      </Card>
      <Card>
        <h2>{t('guide.versionsTitle')}</h2>
        <ol className="guide-steps">
          {VERSION_STEPS.map(s => <li key={s}>{t(`guide.${s}`)}</li>)}
        </ol>
        <p className="muted small">{t('guide.repairBody')}</p>
        <Button variant="ghost" onClick={() => onGo('versions')}>{t('guide.goVersions')}</Button>
      </Card>
      <Notice title={t('guide.deleteTitle')}>{t('guide.deleteBody')}</Notice>
      <Notice title={t('guide.safeTitle')}>{t('guide.safeBody')}</Notice>
      <Notice title={t('guide.offlineTitle')}>{t('guide.offlineBody')}</Notice>
      <Notice title={t('guide.playTitle')}>{t('guide.playBody')}</Notice>
      <div className="setting-actions">
        <Button variant="ghost" onClick={() => openUrl(docs('instances.md', 'instancias.md'))}><BookIcon size={18} /> {t('guide.docsInstances')}</Button>
        <Button variant="ghost" onClick={() => openUrl(docs('playing.md', 'jugar.md'))}><BookIcon size={18} /> {t('guide.docsPlay')}</Button>
        <Button variant="ghost" onClick={() => openUrl(docs('accounts.md', 'cuentas.md'))}><BookIcon size={18} /> {t('guide.docsAccounts')}</Button>
        <Button variant="ghost" onClick={() => openUrl(docs('versions.md', 'versiones.md'))}><BookIcon size={18} /> {t('guide.docsVersions')}</Button>
        <Button variant="ghost" onClick={() => openUrl(docs('loaders.md', 'loaders.md'))}><BookIcon size={18} /> {t('guide.docsLoaders')}</Button>
        <Button variant="ghost" onClick={() => openUrl(docs('import.md', 'importar.md'))}><BookIcon size={18} /> {t('guide.docsImport')}</Button>
      </div>
    </div>
  )
}
