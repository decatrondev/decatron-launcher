import { useTranslation } from 'react-i18next'
import { EmptyState } from '@launcher/ui/react'
import { CubeIcon } from '../shell/icons'

export function Instances() {
  const { t } = useTranslation()
  return (
    <div className="view">
      <h1>{t('instances.title')}</h1>
      <EmptyState icon={<CubeIcon size={32} />} title={t('instances.emptyTitle')}>{t('instances.emptyBody')}</EmptyState>
    </div>
  )
}
