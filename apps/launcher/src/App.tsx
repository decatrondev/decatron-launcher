import { useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { api, onFileDrop } from './api'
import { demoImport } from './mock'
import { inTauri } from './window'
import { TasksProvider } from './tasks'
import { StoreProvider, useStore } from './store'
import { AccountsProvider } from './accounts'
import { loaderText } from './loaders'
import { ImportModal } from './import'
import { TitleBar } from './shell/TitleBar'
import { NavRail } from './shell/NavRail'
import { SidePanel } from './shell/SidePanel'
import { Home } from './views/Home'
import { Instances } from './views/Instances'
import { Explore } from './views/Explore'
import { Accounts } from './views/Accounts'
import { Settings } from './views/Settings'

export type View = 'home' | 'instances' | 'explore' | 'accounts' | 'settings'

/** Diseño F: barra de iconos, barra de título propia, vista al centro y panel fijo a la derecha. */
export function App() {
  const [view, setView] = useState<View>('home')

  return (
    <TasksProvider>
    <StoreProvider>
    <AccountsProvider>
    <Presence />
    <Importer onGo={setView} />
    <div className="app">
      <NavRail view={view} onGo={setView} />
      <div className="app-body">
        <TitleBar />
        <div className="app-content">
          <main className="main">
            {view === 'home' && <Home onGo={setView} />}
            {view === 'instances' && <Instances onGo={setView} />}
            {view === 'explore' && <Explore onGo={setView} />}
            {view === 'accounts' && <Accounts />}
            {view === 'settings' && <Settings />}
          </main>
          <SidePanel onGo={setView} />
        </div>
      </div>
    </div>
    </AccountsProvider>
    </StoreProvider>
    </TasksProvider>
  )
}

/** Ventana de importar (una sola para toda la app) y archivos soltados sobre la ventana. */
function Importer({ onGo }: { onGo: (v: View) => void }) {
  const { importing, setImporting, setFocus } = useStore()
  useEffect(() => onFileDrop(paths => { if (paths[0]) setImporting({ path: paths[0] }) }), [setImporting])
  // Solo en la muestra del navegador (capturas).
  useEffect(() => { const d = inTauri ? null : demoImport(); if (d) setImporting(d) }, [setImporting])
  if (!importing) return null
  // Cada pedido nuevo (otro archivo soltado) arma la ventana de cero.
  return <ImportModal key={JSON.stringify(importing)} request={importing} onClose={() => setImporting(null)}
    onShow={id => { setImporting(null); setFocus(id); onGo('instances') }} />
}

/** Presencia en Discord, en el idioma elegido: «En el launcher» y la instancia elegida (nombre, versión y
 *  loader). Al jugar (fase L7) sumará el tiempo de juego. */
function Presence() {
  const { t, i18n } = useTranslation()
  const { selected } = useStore()
  const state = selected
    ? t('discord.instance', { name: selected.name, version: selected.version, loader: loaderText(t, selected.loader) })
    : undefined
  useEffect(() => {
    api.setActivity({ details: t('discord.inLauncher'), state, buttonLabel: t('discord.button') }).catch(() => {})
  }, [t, i18n.language, state])
  return null
}
