import { useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { api } from './api'
import { TasksProvider } from './tasks'
import { StoreProvider, useStore } from './store'
import { loaderText } from './loaders'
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
    <Presence />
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
    </StoreProvider>
    </TasksProvider>
  )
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
