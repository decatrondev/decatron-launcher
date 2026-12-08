import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { EmptyState, TabPanel, Tabs } from '@launcher/ui/react'
import { CubeIcon } from '../shell/icons'
import { Guide } from './instances/Guide'
import { Versions } from './instances/Versions'

type Tab = 'guide' | 'instances' | 'versions'

// Se recuerda la pestaña mientras la app está abierta.
let lastTab: Tab = 'guide'

/** Instancias: «Guía» primero (regla de todo panel), las instancias (llegan en L2) y las versiones del juego. */
export function Instances() {
  const { t } = useTranslation()
  const [tab, setTabState] = useState<Tab>(lastTab)
  const setTab = (v: Tab) => { lastTab = v; setTabState(v) }
  return (
    <div className="view">
      <h1>{t('instances.title')}</h1>
      <Tabs<Tab> label={t('instances.tabsLabel')} value={tab} onChange={setTab}
        tabs={[
          { value: 'guide', label: t('instances.tabGuide') },
          { value: 'instances', label: t('instances.tabInstances') },
          { value: 'versions', label: t('instances.tabVersions') },
        ]} />
      <TabPanel value={tab}>
        {tab === 'guide' && <Guide onGo={setTab} />}
        {tab === 'instances' && (
          <EmptyState icon={<CubeIcon size={32} />} title={t('instances.emptyTitle')}>{t('instances.emptyBody')}</EmptyState>
        )}
        {tab === 'versions' && <Versions />}
      </TabPanel>
    </div>
  )
}
