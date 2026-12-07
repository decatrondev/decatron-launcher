import { useTranslation } from 'react-i18next'
import { EmptyState } from '@launcher/ui/react'
import { SearchIcon } from '../shell/icons'

export function Explore() {
  const { t } = useTranslation()
  return (
    <div className="view">
      <h1>{t('explore.title')}</h1>
      <EmptyState icon={<SearchIcon size={32} />} title={t('explore.emptyTitle')}>{t('explore.emptyBody')}</EmptyState>
    </div>
  )
}
