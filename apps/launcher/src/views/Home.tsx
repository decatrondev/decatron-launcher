import { useTranslation } from 'react-i18next'
import { Button, EmptyState } from '@launcher/ui/react'
import type { View } from '../App'
import { CubeIcon } from '../shell/icons'

/** Inicio: portada grande con la instancia elegida. Sin instancias, explica qué son. */
export function Home({ onGo }: { onGo: (v: View) => void }) {
  const { t } = useTranslation()
  return (
    <div className="view home">
      <section className="cover">
        <EmptyState icon={<CubeIcon size={32} />} title={t('home.emptyTitle')}
          action={<Button variant="soft" onClick={() => onGo('instances')}>{t('home.goInstances')}</Button>}>
          {t('home.emptyBody')}
        </EmptyState>
      </section>
    </div>
  )
}
