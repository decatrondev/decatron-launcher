import { useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { TabPanel, Tabs } from '@launcher/ui/react'
import { useStore } from '../store'
import { Guide } from './instances/Guide'
import { InstanceList } from './instances/List'
import { InstanceDetail } from './instances/Detail'
import { Versions } from './instances/Versions'
import { exploreFor } from './Explore'
import type { View } from '../App'

type Tab = 'guide' | 'instances' | 'versions'

// Se recuerda la pestaña y la instancia abierta mientras la app está abierta.
let lastTab: Tab = 'guide'
let lastOpen: string | null = null

/** Para abrir «Instancias» directo en la lista (desde Inicio). */
export function showInstanceList() {
  lastTab = 'instances'
  lastOpen = null
}

/** Instancias: «Guía» primero (regla de todo panel), las instancias y las versiones del juego. */
export function Instances({ onGo }: { onGo: (v: View) => void }) {
  const { t } = useTranslation()
  const { instances, focus, setFocus } = useStore()
  const [tab, setTabState] = useState<Tab>(focus ? 'instances' : lastTab)
  const [open, setOpenState] = useState<string | null>(focus ?? lastOpen)
  const setTab = (v: Tab) => { lastTab = v; setTabState(v) }
  const setOpen = (id: string | null) => { lastOpen = id; setOpenState(id) }

  // Al venir desde Inicio o el panel derecho con una instancia pedida.
  useEffect(() => {
    if (!focus) return
    lastTab = 'instances'
    lastOpen = focus
    setTabState('instances')
    setOpenState(focus)
    setFocus(null)
  }, [focus, setFocus])

  const current = open ? instances?.find(i => i.id === open) : undefined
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
        {tab === 'instances' && (current
          ? <InstanceDetail instance={current} onBack={() => setOpen(null)} onAccounts={() => onGo('accounts')} onSeries={() => onGo('series')} onExplore={kind => { exploreFor(current.id, kind); onGo('explore') }} />
          : <InstanceList onOpen={setOpen} />)}
        {tab === 'versions' && <Versions />}
      </TabPanel>
    </div>
  )
}
